"""StemGMD's drumming under the rest of a band, for the drum net: each chosen
StemGMD mixture (a take through one kit, as stemgmd_pull.py writes it) with
a stretch of the parts of a Slakh2100 piece other than its drums, from the
same split (train with train, validation with validation; StemGMD's test
takes are left out), the drums against the rest drawn evenly between --low
and --high dB of K-weighted loudness (Slakh's own drums sit 8 to 22 dB under
the rest, real mixes nearer 6). Written as 16-bit FLAC under --to, laid out
as mix/ is, through `.part`; band.tsv there says which piece, from where and
how loud.

  python teach/stemgmd_band.py --stemgmd ~/buttercandy-teach/stemgmd \\
      --slakh ~/buttercandy-teach/slakh/slakh2100_flac_redux --to ~/buttercandy-teach/stemgmd-band

The mixtures taken are those whose place in mix/'s sorted list is --offset
past a multiple of --every: with every 6 from 1, none of those that
teach_drums.py's `--stemgmd-every 3` takes as they are. Needs soundfile and
scipy besides numpy.
"""
import argparse
import csv
import math
import os
import time
from multiprocessing import Pool

import numpy as np
import soundfile as sf
from scipy.signal import lfilter

RATE = 44100


def biquad(kind: str, gain: float, q: float, fc: float, rate: int):
    a_ = 10 ** (gain / 40)
    w0 = 2 * math.pi * fc / rate
    alpha = math.sin(w0) / (2 * q)
    c = math.cos(w0)
    if kind == "shelf":
        b = [a_ * ((a_ + 1) + (a_ - 1) * c + 2 * math.sqrt(a_) * alpha), -2 * a_ * ((a_ - 1) + (a_ + 1) * c),
             a_ * ((a_ + 1) + (a_ - 1) * c - 2 * math.sqrt(a_) * alpha)]
        a = [(a_ + 1) - (a_ - 1) * c + 2 * math.sqrt(a_) * alpha, 2 * ((a_ - 1) - (a_ + 1) * c),
             (a_ + 1) - (a_ - 1) * c - 2 * math.sqrt(a_) * alpha]
    else:
        b = [(1 + c) / 2, -(1 + c), (1 + c) / 2]
        a = [1 + alpha, -2 * c, 1 - alpha]
    return np.array(b) / a[0], np.array(a) / a[0]


# ITU-R BS.1770's K-weighting, as pyloudnorm builds it.
K = [biquad("shelf", 4.0, 1 / math.sqrt(2), 1500.0, RATE), biquad("pass", 0.0, 0.5, 38.0, RATE)]


def power(x: np.ndarray) -> float:
    """Mean square of the K-weighted sound, summed over its channels (ungated loudness, before the log)."""
    for b, a in K:
        x = lfilter(b, a, x, axis=0)
    return float((x.astype(np.float64) ** 2).mean(axis=0).sum())


def slakh_parts(track: str) -> list[str]:
    stems, now = {}, None
    with open(os.path.join(track, "metadata.yaml")) as f:
        for line in f:
            if line.startswith("  S") and line.rstrip().endswith(":"):
                now = stems.setdefault(line.strip()[:-1], {})
            elif now is not None and line.startswith("    ") and ":" in line:
                k, v = line.strip().split(":", 1)
                now[k] = v.strip()
            elif not line.startswith(" "):
                now = None
    return [os.path.join(track, "stems", s + ".flac") for s, of in sorted(stems.items())
            if of.get("audio_rendered") == "true" and of.get("is_drum") != "true"
            and os.path.exists(os.path.join(track, "stems", s + ".flac"))]


TRACKS: dict = {}
ARGS = None


def mix_one(job):
    i, rel, split = job
    a = ARGS
    to = os.path.join(a.to, "mix", os.path.splitext(rel)[0] + ".flac")
    if os.path.exists(to):
        return None
    rng = np.random.default_rng([a.seed, i])
    drums, rate = sf.read(os.path.join(a.stemgmd, "mix", rel), dtype="float32", always_2d=True)
    assert rate == RATE
    n = len(drums)
    tracks = TRACKS[split]
    long_enough = [t for t in tracks if t[1] >= n]
    for _ in range(12):
        track, length, parts = long_enough[rng.integers(len(long_enough))] if long_enough else max(tracks, key=lambda t: t[1])
        at = int(rng.integers(0, max(length - n, 0) + 1))
        rest = np.zeros(n, np.float32)
        for p in parts:
            x, _ = sf.read(p, start=at, stop=at + n, dtype="float32")
            if x.ndim > 1:
                x = x.mean(axis=1)
            if len(x) < n and not long_enough:
                x = np.resize(x, n) if len(x) else x
            rest[: len(x)] += x[:n]
        rest2 = np.repeat(rest[:, None], drums.shape[1], axis=1)
        p_rest = power(rest2)
        if p_rest > 1e-7:
            break
    else:
        return (rel, split, "-", 0, 0.0, 0.0, 0.0, "no sounding stretch")
    p_drums = power(drums)
    want = float(rng.uniform(a.low, a.high))
    gain = math.sqrt(p_drums / (p_rest * 10 ** (want / 10))) if p_drums > 0 else 1.0
    out = drums + gain * rest2
    peak = float(np.abs(out).max())
    scale = min(1.0, 0.97 / peak) if peak > 0 else 1.0
    out *= scale
    os.makedirs(os.path.dirname(to), exist_ok=True)
    sf.write(to + ".part", out, RATE, subtype="PCM_16", format="FLAC")
    os.replace(to + ".part", to)
    return (rel, split, os.path.relpath(track, a.slakh), round(at / RATE, 2), round(want, 2), round(gain, 4), round(scale, 4), "")


def init(args, tracks):
    global ARGS, TRACKS
    ARGS, TRACKS = args, tracks


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--stemgmd", required=True)
    ap.add_argument("--slakh", required=True)
    ap.add_argument("--to", required=True)
    ap.add_argument("--every", type=int, default=6)
    ap.add_argument("--offset", type=int, default=1)
    ap.add_argument("--low", type=float, default=-12.0)
    ap.add_argument("--high", type=float, default=-2.0)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=6)
    ap.add_argument("--limit", type=int, default=None, help="mix only so many (to try it)")
    a = ap.parse_args()
    for k in ("stemgmd", "slakh", "to"):
        setattr(a, k, os.path.expanduser(getattr(a, k)))
    with open(os.path.join(a.stemgmd, "info.csv")) as f:
        split = {row["midi_filename"].removesuffix(".mid"): row["split"] for row in csv.DictReader(f)}
    root = os.path.join(a.stemgmd, "mix")
    found = sorted(os.path.relpath(os.path.join(r, n), root) for r, _, names in os.walk(root) for n in names if n.endswith((".wav", ".flac")))
    jobs = []
    for i, rel in enumerate(found):
        if i % a.every != a.offset:
            continue
        drummer, session, _kit, take = rel.split(os.sep)
        s = split.get(f"{drummer}/{session}/{os.path.splitext(take)[0]}", "")
        if s in ("train", "validation"):
            jobs.append((i, rel, s))
    jobs = jobs[: a.limit]
    tracks = {}
    for s in ("train", "validation"):
        folder = os.path.join(a.slakh, s)
        tracks[s] = []
        for t in sorted(os.listdir(folder)):
            parts = slakh_parts(os.path.join(folder, t))
            if parts:
                tracks[s].append((os.path.join(folder, t), sf.info(os.path.join(folder, t, "mix.flac")).frames, parts))
    print(f"{len(found)} mixtures; {len(jobs)} to put under a band "
          f"({sum(j[2] == 'train' for j in jobs)} taught, {sum(j[2] == 'validation' for j in jobs)} kept back); "
          f"Slakh pieces: {len(tracks['train'])} train, {len(tracks['validation'])} validation", flush=True)
    os.makedirs(a.to, exist_ok=True)
    began, done = time.time(), 0
    with open(os.path.join(a.to, "band.tsv"), "a") as log, Pool(a.workers, init, (a, tracks)) as pool:
        for row in pool.imap_unordered(mix_one, jobs, chunksize=4):
            done += 1
            if row is not None:
                log.write("\t".join(map(str, row)) + "\n")
                log.flush()
            if done % 200 == 0:
                print(f"{done} of {len(jobs)}, {time.time() - began:.0f} s", flush=True)
    print(f"done: {done} of {len(jobs)} ({time.time() - began:.0f} s)", flush=True)


if __name__ == "__main__":
    main()
