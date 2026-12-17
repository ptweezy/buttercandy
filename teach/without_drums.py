"""Music without drums, and people talking, to teach the drum net what is no
drum. Every other set it is taught on has drums in it, and a net that has
only heard those takes a plucked string or a spoken word for a snare.

  python teach/without_drums.py --teach ~/buttercandy-teach --to ~/buttercandy-teach/without-drums

Some 800 pieces, 14 hours, go to <to>/<kind>/NNN.flac, mono, with a list of
what is in each beside them:

- band: 90 seconds each of 200 Slakh2100 pieces of the train split, without
  their drums;
- guitar: guitarists 00, 02 and 04 of GuitarSet (the other three are left to
  measure on);
- voice: the singers of VocalSet with an odd number (the even are left);
- strings: string quartets and piano of the Musopen DVD;
- talk: people reading, from LibriSpeech's dev-clean (test-clean is left);
- babble: 3 to 14 of those at once, nearer and farther;
- pauses: pieces of the above that stop every few seconds, where a
  microphone is left with its room.

What is already there is written over. Needs soundfile besides numpy.
"""
import argparse
import os
import random
import re

import numpy as np
import soundfile as sf

SEED = 20261216


class Pieces:
    """Where the pieces go, and what is in them."""

    def __init__(self, to: str, kind: str):
        self.to, self.kind, self.count, self.hours, self.lines = to, kind, 0, 0.0, []
        os.makedirs(f"{to}/{kind}", exist_ok=True)

    def add(self, x: np.ndarray, rate: int, what: str, level: bool = True) -> None:
        if level:
            x = np.clip(x / max(1.0, np.abs(x).max() * 1.05), -1, 1)
        name = f"{self.kind}/{self.count:03d}.flac"
        sf.write(f"{self.to}/{name}", x, rate, subtype="PCM_16")
        self.lines.append(f"{name}\t{what}\n")
        self.count, self.hours = self.count + 1, self.hours + len(x) / rate / 3600

    def close(self) -> None:
        with open(f"{self.to}/{self.kind}.tsv", "w") as f:
            f.writelines(self.lines)
        print(f"{self.kind}: {self.count} pieces, {self.hours:.1f} hours", flush=True)


def cut(path: str, start: float, long: float) -> tuple[np.ndarray, int]:
    """So many seconds of a recording, as one channel."""
    with sf.SoundFile(path) as f:
        n = int(long * f.samplerate)
        f.seek(max(min(int(start * f.samplerate), len(f) - n), 0))
        x = f.read(n, dtype="float32")
        return (x.mean(1) if x.ndim > 1 else x), f.samplerate


def under(folder: str, ending: str) -> list[str]:
    return [os.path.join(at, n) for at, _, names in os.walk(folder) for n in names if n.endswith(ending)]


def joined(out: Pieces, who: str, paths: list[str], long: float = 60.0) -> None:
    """Short recordings of one person end to end, to pieces of `long` seconds."""
    x, of = [], []
    for p in paths:
        y, rate = cut(p, 0, 60)
        x, of = x + [y], of + [os.path.basename(p)]
        if sum(map(len, x)) / rate >= long:
            out.add(np.concatenate(x), rate, f"{who}: {' '.join(of)}")
            x, of = [], []


def stems(track: str) -> dict[str, dict[str, str]]:
    """What Slakh2100 says of each part of a piece."""
    out, now = {}, None
    for line in open(f"{track}/metadata.yaml"):
        if line.startswith("  S") and line.rstrip().endswith(":"):
            now = out.setdefault(line.strip()[:-1], {})
        elif now is not None and line.startswith("    ") and ":" in line:
            k, v = line.strip().split(":", 1)
            now[k] = v.strip()
        elif not line.startswith(" "):
            now = None
    return out


def bands(teach: str, to: str) -> None:
    out, rng = Pieces(to, "band"), random.Random(SEED)
    slakh, heard = f"{teach}/slakh/slakh2100_flac_redux/train", f"{teach}/frames/slakh/train"
    tracks = [t for t in sorted(os.listdir(slakh)) if os.path.isdir(f"{heard}/{t}")]
    rng.shuffle(tracks)
    for t in tracks[:200]:
        total, rate, n = None, 44100, 0
        for stem, of in stems(f"{slakh}/{t}").items():
            path = f"{slakh}/{t}/stems/{stem}.flac"
            if of.get("is_drum") == "true" or of.get("audio_rendered") != "true" or not os.path.exists(path):
                continue
            x, rate = cut(path, 30, 90)
            total, n = x.copy() if total is None else total[: len(x)] + x[: len(total)], n + 1
        if total is not None:
            out.add(total, rate, f"{t}, {n} stems")
    out.close()


def guitars(teach: str, to: str) -> None:
    out, folder = Pieces(to, "guitar"), f"{teach}/guitarset/audio_mono-mic"
    for n in sorted(n for n in os.listdir(folder) if n[:2] in ("00", "02", "04")):
        out.add(*cut(f"{folder}/{n}", 0, 60), n)
    out.close()


def voices_and_talk(teach: str, to: str) -> None:
    out, rng, folder = Pieces(to, "voice"), random.Random(SEED), f"{teach}/vocalset/audio/FULL"
    for who in sorted(os.listdir(folder)):
        if int(re.sub(r"\D", "", who)) % 2:
            paths = sorted(under(f"{folder}/{who}", ".wav"))
            rng.shuffle(paths)
            joined(out, who, paths[: max(len(paths) * 2 // 5, 1)])
    out.close()
    out, by = Pieces(to, "talk"), {}
    for path in under(f"{teach}/speech/librispeech-dev-clean", ".flac"):
        by.setdefault(os.path.basename(path).split("-")[0], []).append(path)
    for who in sorted(by):
        paths = sorted(by[who])
        rng.shuffle(paths)
        joined(out, who, paths[:24])
    out.close()


def strings(teach: str, to: str) -> None:
    out, rng, folder = Pieces(to, "strings"), random.Random(SEED), f"{teach}/sound/musopen-dvd"
    found = sorted(p for ending in (".flac", ".m4a", ".wav") for p in under(folder, ending))
    found = [p for p in found if re.search(r"quartet|goldberg|sonata|variation", p, re.I)]
    rng.shuffle(found)
    for path in found[:40]:
        out.add(*cut(path, 10, 90), os.path.relpath(path, folder))
    out.close()


def babble(to: str) -> None:
    """(The simulator's own babble, through which the nets are measured, is
    made by code and is not among it.)"""
    out, rng, talk = Pieces(to, "babble"), random.Random(77), []
    for name in sorted(n for n in os.listdir(f"{to}/talk") if n.endswith(".flac")):
        x, rate = sf.read(f"{to}/talk/{name}", dtype="float32")
        talk.append((name, x / max(np.sqrt((x**2).mean()), 1e-6)))
    for n in range(70):
        y, of = np.zeros(60 * rate, np.float32), rng.sample(talk, rng.randint(3, 14))
        for _, x in of:
            v = np.resize(np.roll(x, -rng.randrange(len(x))), len(y)) * 10 ** (rng.uniform(-14, 0) / 20)
            at = 0 if n % 2 else len(y)
            while at < len(y):  # (in every other piece each falls silent now and then)
                at += int(rng.uniform(4, 15) * rate)
                end = at + int(rng.uniform(2, 8) * rate)
                v[at:end], at = 0, end
            y += v
        y *= rng.uniform(0.05, 0.4) / np.abs(y).max()
        out.add(y, rate, f"{len(of)} at once: {' '.join(a for a, _ in of)}", level=False)
    out.close()


def pauses(to: str) -> None:
    out, rng = Pieces(to, "pauses"), random.Random(1216)
    for kind, many in (("band", 45), ("guitar", 30), ("strings", 15), ("voice", 15), ("talk", 15)):
        for name in rng.sample(sorted(n for n in os.listdir(f"{to}/{kind}") if n.endswith(".flac")), many):
            x, rate = sf.read(f"{to}/{kind}/{name}", dtype="float32")
            parts, long, at = [], 0.0, 0
            while long < 60:
                a, b = rng.uniform(5, 14), rng.uniform(6, 16)
                n = int(a * rate)
                y, at = np.resize(np.roll(x, -at), n).copy(), at + n
                fade = int(rng.choice((0.003, 0.02, 0.2)) * rate)
                y[-fade:] *= np.linspace(1, 0, fade)
                parts, long = parts + [y, np.zeros(int(b * rate), np.float32)], long + a + b
            out.add(np.concatenate(parts)[: 60 * rate], rate, f"{kind}/{name}, with pauses", level=False)
    out.close()


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--teach", required=True, help="where the teaching sets are")
    ap.add_argument("--to", required=True)
    args = ap.parse_args()
    teach, to = os.path.expanduser(args.teach), os.path.expanduser(args.to)
    bands(teach, to)
    guitars(teach, to)
    voices_and_talk(teach, to)
    strings(teach, to)
    babble(to)
    pauses(to)
