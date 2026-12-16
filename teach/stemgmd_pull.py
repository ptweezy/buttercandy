"""StemGMD for the drum net: the Groove MIDI Dataset's drumming played through
ten acoustic kits (A. I. Mezza, R. Giampiccolo, A. Bernardini and A. Sarti,
doi:10.5281/zenodo.7860223, CC BY 4.0; THIRD-PARTY.md), as the net would
hear it.

The set keeps only each take's nine stems (kick, snare, hi-hats, toms,
cymbals), 814 GB of them, in a split zip of 212 GB on Zenodo, which
throttles each connection. So the archive is read once, in order, by many
ranged requests at a time, and never kept: each take's stems through each
kit are summed into one stereo mixture as they arrive (a drummer's session
through one kit lies together in it), and the MIDI that is their truth is
kept beside them, with GMD's info.csv, which holds its splits.

  python teach/stemgmd_pull.py --to ~/buttercandy-teach/stemgmd

Writes mix/<drummer>/<session>/<kit>/<take>.wav (16-bit, 44.1 kHz, stereo;
brought down only where the sum would clip, the gain kept in gains.tsv),
midi/<drummer>/<session>/<take>.mid and info.csv. The archive's own index
is read first, from the end of its last part, into index.tsv, and every
stem is checked against its CRC there. Run again, it begins at the first
kit whose mixtures are not all written (a mixture since made FLAC counts).
"""

import argparse
import collections
import concurrent.futures
import csv
import io
import os
import struct
import sys
import threading
import time
import urllib.request
import wave
import zlib

import numpy as np

PARTS = [f"https://zenodo.org/records/7860223/files/StemGMD.z{i:02d}?download=1" for i in range(1, 7)]
PARTS.append("https://zenodo.org/records/7882857/files/StemGMD.zip?download=1")
CHUNK = 64 << 20


def fetch(url: str, start: int, end: int, tries: int = 12) -> bytes:
    last = None
    for t in range(tries):
        try:
            req = urllib.request.Request(url, headers={"Range": f"bytes={start}-{end}"})
            with urllib.request.urlopen(req, timeout=600) as r:
                if r.status != 206:
                    raise IOError(f"status {r.status}")
                data = r.read()
            if len(data) == end - start + 1:
                return data
            raise IOError(f"{len(data)} bytes of {end - start + 1}")
        except Exception as e:  # noqa: BLE001 (tried again, more slowly each time)
            last = e
            time.sleep(min(300, 10 * 2 ** t))
    raise IOError(f"{url} {start}-{end}: {last}")


def size_of(url: str) -> int:
    req = urllib.request.Request(url, headers={"Range": "bytes=0-0"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return int(r.headers["Content-Range"].split("/")[1])


def read_index(sizes: list[int]) -> list[dict]:
    """The archive's central directory, read by byte ranges from the end of its last part (and its ZIP64 records)."""
    last = sizes[-1]
    tail = fetch(PARTS[-1], max(0, last - (1 << 20)), last - 1)
    e = tail.rfind(b"PK\x05\x06")
    if e < 0:
        raise IOError("the last part has no end of the archive's directory")
    (_, _, cd_disk, _, _, cd_size, cd_off, _) = struct.unpack("<IHHHHIIH", tail[e : e + 22])
    loc = tail.rfind(b"PK\x06\x07")
    if loc >= 0:
        _, z64_disk, z64_off, _ = struct.unpack("<IIQI", tail[loc : loc + 20])
        rec = fetch(PARTS[z64_disk], z64_off, z64_off + 55)
        (_, _, _, _, _, cd_disk, _, _, cd_size, cd_off) = struct.unpack("<IQHHIIQQQQ", rec[:56])
    cd = b""
    d, off, want = cd_disk, cd_off, cd_size
    while want > 0:
        take = min(want, sizes[d] - off)
        cd += fetch(PARTS[d], off, off + take - 1)
        want -= take
        d, off = d + 1, 0
    rows, i = [], 0
    while i + 46 <= len(cd) and cd[i : i + 4] == b"PK\x01\x02":
        (method, crc, packed, size, nlen, xlen, clen, disk, _, _, offset) = struct.unpack("<10xH4xIIIHHHHHII", cd[i : i + 46])
        name = cd[i + 46 : i + 46 + nlen].decode("utf-8", "replace")
        extra = cd[i + 46 + nlen : i + 46 + nlen + xlen]
        j = 0
        while j + 4 <= len(extra):
            tag, length = struct.unpack("<HH", extra[j : j + 4])
            if tag == 1:  # ZIP64: the fields too large for their places, in this order
                values, k = extra[j + 4 : j + 4 + length], 0
                if size == 0xFFFFFFFF:
                    size = struct.unpack("<Q", values[k : k + 8])[0]
                    k += 8
                if packed == 0xFFFFFFFF:
                    packed = struct.unpack("<Q", values[k : k + 8])[0]
                    k += 8
                if offset == 0xFFFFFFFF:
                    offset = struct.unpack("<Q", values[k : k + 8])[0]
                    k += 8
                if disk == 0xFFFF:
                    disk = struct.unpack("<I", values[k : k + 4])[0]
            j += 4 + length
        rows.append({"name": name, "method": str(method), "crc": str(crc), "packed": str(packed),
                     "size": str(size), "disk": str(disk), "offset": str(offset)})
        i += 46 + nlen + xlen + clen
    return rows


def write_index(path: str, rows: list[dict]) -> None:
    with open(path + ".part", "w") as f:
        f.write("name\tmethod\tcrc\tpacked\tsize\tdisk\toffset\n")
        for r in rows:
            f.write("\t".join(r[k] for k in ("name", "method", "crc", "packed", "size", "disk", "offset")) + "\n")
    os.replace(path + ".part", path)


class Stream:
    """The archive's parts end to end, read forward from `start`, with many pieces fetched ahead at once."""

    def __init__(self, sizes: list[int], start: int, connections: int):
        self.pieces = []  # (global start, part, local start, local end)
        g = 0
        for d, size in enumerate(sizes):
            for s in range(0, size, CHUNK):
                self.pieces.append((g + s, d, s, min(size, s + CHUNK) - 1))
            g += size
        self.next = max(i for i, p in enumerate(self.pieces) if p[0] <= start)
        self.pool = concurrent.futures.ThreadPoolExecutor(connections)
        self.ahead = connections + 4
        self.wanted: collections.OrderedDict[int, concurrent.futures.Future] = collections.OrderedDict()
        self.have: dict[int, bytes] = {}
        self.got = 0
        self._top_up()

    def _top_up(self) -> None:
        i = max(self.wanted.keys() | self.have.keys() | {self.next - 1}) + 1
        while len(self.wanted) + len(self.have) < self.ahead and i < len(self.pieces):
            _, d, s, e = self.pieces[i]
            self.wanted[i] = self.pool.submit(fetch, PARTS[d], s, e)
            i += 1

    def _piece(self, i: int) -> bytes:
        if i not in self.have:
            self.have[i] = self.wanted.pop(i).result()
            self.got += len(self.have[i])
        return self.have[i]

    def read(self, at: int, n: int) -> bytes:
        out = bytearray()
        while n > 0:
            i = self.next
            while self.pieces[i][0] + (self.pieces[i][3] - self.pieces[i][2] + 1) <= at:
                self.have.pop(i, None)
                if i in self.wanted:
                    self.wanted.pop(i).cancel()
                i += 1
            self.next = i
            data = self._piece(i)
            off = at - self.pieces[i][0]
            take = min(n, len(data) - off)
            out += data[off:off + take]
            at += take
            n -= take
            self._top_up()
        return bytes(out)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--to", required=True)
    ap.add_argument("--index", help="the archive's index (index.tsv under --to unless given; read from the archive if missing)")
    ap.add_argument("--connections", type=int, default=16)
    args = ap.parse_args()
    to = os.path.expanduser(args.to)
    os.makedirs(to, exist_ok=True)
    index = os.path.expanduser(args.index) if args.index else os.path.join(to, "index.tsv")
    sizes = [size_of(u) for u in PARTS]
    if not os.path.exists(index):
        write_index(index, read_index(sizes))
    with open(index) as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    rows = [r for r in rows if not r["name"].endswith("/") and r["name"].startswith("StemGMD/")]
    base = [sum(sizes[:d]) for d in range(len(sizes))]

    def place(r) -> int:
        return base[int(r["disk"])] + int(r["offset"])

    rows.sort(key=place)

    def group_of(name: str):
        p = name.split("/")
        return tuple(p[2:5]) if p[1] == "audio" and len(p) == 7 else None

    # Where to begin: the first kit of a drummer's session whose mixtures are not all written (the MIDI and
    # info.csv, at the archive's start, only if they are missing).
    tracks = collections.defaultdict(set)
    for r in rows:
        g = group_of(r["name"])
        if g:
            tracks[g].add(r["name"].rsplit("/", 1)[-1])

    def mix_path(g, track):
        return os.path.join(to, "mix", *g, track)

    # (A mixture since made FLAC, to save room, is written all the same.)
    done = {g for g, ts in tracks.items() if all(os.path.exists(mix_path(g, t)) or os.path.exists(mix_path(g, t)[:-4] + ".flac") for t in ts)}
    small_missing = any(not os.path.exists(os.path.join(to, r["name"].split("/", 1)[1]))
                        for r in rows if group_of(r["name"]) is None)
    todo = [r for r in rows if (group_of(r["name"]) is None and small_missing) or
            (group_of(r["name"]) is not None and group_of(r["name"]) not in done)]
    if not todo:
        print("all there already")
        return
    print(f"{len(rows)} files in the archive, {len(tracks)} kits of a drummer's session, {len(done)} written already;"
          f" {sum(int(r['packed']) for r in todo) / 1e9:.0f} GB still to read, from {len(PARTS)} parts", flush=True)
    stream = Stream(sizes, place(todo[0]), args.connections)
    began, read_packed = time.time(), 0
    gains = open(os.path.join(to, "gains.tsv"), "a")
    group, mixes, stems_in = None, {}, collections.Counter()

    def flush():
        if group is None:
            return
        for track, m in mixes.items():
            if stems_in[track] != 9:
                print(f"{'/'.join(group)}/{track}: {stems_in[track]} stems of 9", flush=True)
            peak = float(np.abs(m).max()) if m.size else 0.0
            gain = 1.0 if peak <= 32000 else 32000 / peak
            out = np.clip(np.round(m * gain), -32768, 32767).astype("<i2")
            path = mix_path(group, track)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with wave.open(path + ".part", "wb") as w:
                w.setnchannels(2)
                w.setsampwidth(2)
                w.setframerate(44100)
                w.writeframes(out.tobytes())
            os.replace(path + ".part", path)
            gains.write(f"{'/'.join(group)}/{track}\t{gain:.4f}\n")
        gains.flush()

    for n, r in enumerate(todo):
        at = place(r)
        head = stream.read(at, 30)
        sig, *_, nlen, xlen = struct.unpack("<IHHHHHIIIHH", head)
        if sig != 0x04034B50:
            raise IOError(f"{r['name']}: no local header at {at}")
        packed = stream.read(at + 30 + nlen + xlen, int(r["packed"]))
        read_packed += len(packed)
        body = zlib.decompressobj(-15).decompress(packed) if r["method"] == "8" else packed
        if len(body) != int(r["size"]) or zlib.crc32(body) != int(r["crc"]):
            raise IOError(f"{r['name']}: CRC or length does not match the index")
        g = group_of(r["name"])
        if g is None:
            path = os.path.join(to, r["name"].split("/", 1)[1])
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(body)
            continue
        if g != group:
            flush()
            group, mixes, stems_in = g, {}, collections.Counter()
            rate = read_packed / max(time.time() - began, 1e-9)
            left = sum(int(x["packed"]) for x in todo[n:]) / max(rate, 1)
            print(f"{'/'.join(g)}: {read_packed / 1e9:.1f} GB read at {rate / 1e6:.1f} MB/s, about {left / 3600:.1f} h left",
                  flush=True)
        track = r["name"].rsplit("/", 1)[-1]
        with wave.open(io.BytesIO(body)) as w:
            if (w.getnchannels(), w.getsampwidth(), w.getframerate()) != (2, 2, 44100):
                raise IOError(f"{r['name']}: {w.getnchannels()} channels, {8 * w.getsampwidth()} bits, {w.getframerate()} Hz")
            pcm = np.frombuffer(w.readframes(w.getnframes()), "<i2").reshape(-1, 2).astype(np.float32)
        m = mixes.get(track)
        if m is None or len(m) < len(pcm):
            grown = np.zeros((len(pcm), 2), np.float32)
            if m is not None:
                grown[: len(m)] = m
            m = grown
        m[: len(pcm)] += pcm
        mixes[track] = m
        stems_in[track] += 1
    flush()
    print(f"done: {len(tracks)} kits of a drummer's session, {read_packed / 1e9:.0f} GB read in "
          f"{(time.time() - began) / 3600:.1f} h", flush=True)
    stream.pool.shutdown(cancel_futures=True)


if __name__ == "__main__":
    main()
