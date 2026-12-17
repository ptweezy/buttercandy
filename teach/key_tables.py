"""Counts what the key is followed by (src/audio/key.rs): how much of the time
each chord sounds in a key, by its root above the key's tonic and whether it is
minor, in major keys and in minor keys apart. Writes src/audio/key_tables.rs:

- BORROWS: in songs as they are, which now and then take a chord from outside
  their key.
- KEEPS: in songs that keep to the scale. Its six triads sound as often as they
  do in the songs as they are and in songs composed chord by chord from a scale,
  halfway between the two (the geometric mean); every other chord, next to never.

And where the keys of songs as they are go, each key by its tonic above the
song's and whether it is minor, from major keys and from minor ones apart:

- LEANS: which key a part of a song leans to by its own chords alone, while the
  song stands in its key: the one its chords' notes fit best. More than one part
  in four leans to another, mostly to a neighbor, and the song's key stands.
- TURNS: which key the song goes to when its own key changes.

  python teach/key_tables.py --teach ~/buttercandy-teach --hold-out hold-out.tsv

The songs as they are, and their chords, are pull_tables.py's, less the tenths it
keeps back. Their keys are the path through the 24 that best fits their chords:
each second of a chord counts as far as its three notes correlate with the
profile of the key standing, and each change of key costs as much as five seconds
of a perfect fit. Their parts are All-In-One's (mark_parts.py), those of eight
seconds and more. The composed ones are the Artificial Audio Multitracks
dataset's (AAM, CC BY 4.0), whose marks give every beat its chord and every part
its key; those whose number ends in 0 are kept back, for measuring.
"""

from __future__ import annotations

import argparse
import csv
import glob
import os
import re
from concurrent.futures import ProcessPoolExecutor

import numpy as np

from marks import FRAME
from pull_tables import NONE, chords_of, jobs_of, nested
from truth import MAJOR, MINOR

# A chord counts for at least this much of the time, where it is hardly ever heard.
LEAST = 1e-3
# How much of the time a song that keeps to the scale has each chord outside it.
OUTSIDE = 5e-4
# The scale's triads, major chords first: of a major key, and of a minor one.
SCALE = ((0, 5, 7, 12 + 2, 12 + 4, 12 + 9), (12, 12 + 5, 12 + 7, 3, 8, 10))
# What a change of key costs, in seconds of a perfect fit.
CHANGE = 5.0
# A part that is counted lasts this long and has this much of it in chords, and a
# key that is stands this long (seconds).
PART, SOUNDS, STANDS = 8.0, 5.0, 12.0
# A key changes at a change of part if it does so close to it (seconds).
CLOSE = 1.5
ROOTS = {name: i for i, name in enumerate("C C# D D# E F F# G G# A A# B".split())}


def fits() -> np.ndarray:
    """How well each of the 24 chords' notes fit each key (Pearson's r): [chord, key]."""
    notes = np.array([[(pc - c % 12) % 12 in (0, 3 if c >= 12 else 4, 7) for pc in range(12)] for c in range(24)], float)
    shapes = np.array([np.roll(shape, root) for shape in (MAJOR, MINOR) for root in range(12)])
    return np.corrcoef(notes, shapes)[:24, 24:]


FITS = fits()


def keys_of(runs: list[tuple[int, float]]) -> list[int]:
    """The key standing at each of a song's chords, (chord, seconds) each."""
    best, back = np.zeros(24), []
    for chord, seconds in runs:
        top = int(best.argmax())
        came = np.where(best >= best[top] - CHANGE, np.arange(24), top)
        best = np.maximum(best, best[top] - CHANGE) + seconds * FITS[chord]
        back.append(came)
    path = [int(best.argmax())]
    for came in reversed(back[1:]):
        path.append(int(came[path[-1]]))
    return path[::-1]


def seen(of: int, key: int) -> tuple[int, int]:
    """A chord or a key as it stands to `key`: the key's mode, and its root above the tonic (12 more if minor)."""
    return key // 12, (of % 12 - key) % 12 + 12 * (of >= 12)


def as_they_are(job: tuple[str, str, str]) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Of a song: how long each chord sounds in the key standing, by the key's
    mode (seconds); how many of its parts lean to each key; how many times its
    key goes to each; and how many changes of part there are, and at how many of
    them the key changes."""
    out, leans, turns, changes = np.zeros((2, 24)), np.zeros((2, 24)), np.zeros((2, 24)), np.zeros(2)
    nothing = (out, leans, turns, changes)
    try:
        chords = chords_of(job[1])
    except (OSError, ValueError):
        return nothing
    edges = np.concatenate([[0], np.flatnonzero(np.diff(chords)) + 1, [len(chords)]])
    runs = [(int(chords[a]), a * FRAME, b * FRAME) for a, b in zip(edges, edges[1:]) if b > a and chords[a] < NONE]
    if sum(to - at for _, at, to in runs) < 10.0:
        return nothing
    stretches: list[list[float]] = []
    for (chord, at, to), key in zip(runs, keys_of([(chord, to - at) for chord, at, to in runs])):
        out[seen(chord, key)] += to - at
        if not stretches or stretches[-1][2] != key:
            stretches.append([at if stretches else 0.0, 0.0, key])
        stretches[-1][1] = to
    for one, after in zip(stretches, stretches[1:]):
        one[1] = after[0]
        if min(one[1] - one[0], after[1] - after[0]) >= STANDS:
            turns[seen(int(after[2]), int(one[2]))] += 1
    parts = parts_of(job[1])
    for (at, to), after in zip(parts, parts[1:] + [None]):
        if after is not None:
            changes += 1, any(abs(stretch[0] - to) <= CLOSE for stretch in stretches[1:])
        standing = next((s for s in stretches if s[0] <= (at + to) / 2 < s[1] and s[1] - s[0] >= STANDS), None)
        spoken = np.zeros(24)
        for chord, a, b in runs:
            spoken[chord] += max(min(b, to) - max(a, at), 0.0)
        if to - at >= PART and standing is not None and spoken.sum() >= SOUNDS:
            leans[seen(int((spoken @ FITS).argmax()), int(standing[2]))] += 1
    return out, leans, turns, changes


def parts_of(chords_path: str) -> list[tuple[float, float]]:
    """A song's parts, (from, to) each, less the silence before and after it."""
    chords, parts = (f"{os.sep}marks{os.sep}{of}{os.sep}" for of in ("chords", "parts"))
    name = chords_path.replace(chords, parts).removesuffix(".npy") + ".parts"
    try:
        rows = [line.split() for line in open(name)]
    except OSError:
        return []
    return [(float(r[0]), float(r[1])) for r in rows if len(r) == 3 and r[2] not in ("start", "end")]


def composed(path: str) -> np.ndarray:
    """The same of one of AAM's songs, from its marks: each beat's chord, each part's key."""

    def rows(name: str) -> list[list[str]]:
        lines = [line.strip() for line in open(name, encoding="utf-8", errors="replace")]
        kept = [line for line in lines if line and line[0] not in "@%"]
        return [r for r in csv.reader(kept, quotechar="'", skipinitialspace=True) if r]

    def chord(name: str) -> int:
        m = re.fullmatch(r"([A-G]#?)(maj|min)", name)
        return -1 if m is None else ROOTS[m.group(1)] + 12 * (m.group(2) == "min")

    out = np.zeros((2, 24))
    parts = [(float(r[0]), chord(r[3])) for r in rows(path)]
    beats = [(float(r[0]), chord(r[3]) if len(r) > 3 else -1) for r in rows(path.replace("_segments", "_beatinfo"))]
    starts = np.array([at for at, _ in parts])
    for (at, c), (then, _) in zip(beats, beats[1:]):
        key = parts[max(int(np.searchsorted(starts, at + 0.01)) - 1, 0)][1]
        if c >= 0 and key >= 0:
            out[key // 12, (c % 12 - key) % 12 + 12 * (c >= 12)] += then - at
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--teach", default="~/buttercandy-teach")
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--out", default=os.path.join(here, "..", "src", "audio", "key_tables.rs"))
    ap.add_argument("--hold-out", action="append", required=True, help="a list of songs that must not teach")
    ap.add_argument("--workers", type=int, default=4)
    args = ap.parse_args()
    teach = os.path.expanduser(args.teach)
    jobs, _, _ = jobs_of(os.path.join(teach, "marks"), teach, args.hold_out)
    marked = sorted(glob.glob(os.path.join(teach, "aam", "annotations", "*", "*_segments.arff")))
    marked = [m for m in marked if int(os.path.basename(m)[:4]) % 10]
    if not marked:
        raise SystemExit("AAM's marks are not there")
    with ProcessPoolExecutor(args.workers) as pool:
        are = list(pool.map(as_they_are, jobs, chunksize=64))
        made = list(pool.map(composed, marked, chunksize=64))
    are, leaning, turning, changes = ([song[i] for song in are] for i in range(4))
    minutes = [sum(s.sum() for s in of) / 60.0 for of in (are, made)]
    songs = sum(s.sum() > 0.0 for s in are)
    print(f"{songs} songs as they are, {minutes[0]:.0f} minutes; {len(made)} composed, {minutes[1]:.0f} minutes")
    parts, gone = int(np.sum(leaning)), int(np.sum(turning))
    new, with_key = np.sum(changes, 0)
    print(f"{parts} parts that may lean; {gone} changes of key")
    print(f"{new:.0f} changes of part, the key changing at {100 * with_key / new:.1f}%")

    def share(of: list[np.ndarray]) -> np.ndarray:
        total = np.sum(of, 0)
        table = np.maximum(total / total.sum(1, keepdims=True), LEAST)
        return table / table.sum(1, keepdims=True)

    def often(of: list[np.ndarray], stays: bool) -> np.ndarray:
        # (Once more than it was counted, each.)
        total = np.sum(of, 0) + 1.0
        if not stays:
            total[[0, 1], [0, 12]] = 0.0
        return total / total.sum(1, keepdims=True)

    leans, turns = often(leaning, True), often(turning, False)
    borrows, both = share(are), np.sqrt(share(are) * share(made))
    inside = np.zeros((2, 24), bool)
    for mode, of in enumerate(SCALE):
        inside[mode, list(of)] = True
    keeps = np.where(inside, both, 0.0)
    keeps = np.where(inside, keeps / keeps.sum(1, keepdims=True) * (1.0 - OUTSIDE * 18), OUTSIDE)
    names = "I bII II bIII III IV #IV V bVI VI bVII VII i bii ii biii iii iv #iv v bvi vi bvii vii".split()
    for name, table in (("borrows", borrows), ("keeps", keeps), ("leans", leans), ("turns", turns)):
        for mode, row in zip(("major", "minor"), table):
            best = np.argsort(-row)[:8]
            print(f"{name}, {mode}:", ", ".join(f"{names[i]} {100 * row[i]:.1f}%" for i in best))
    text = f"""//! What the key is followed by (key.rs): counted by teach/key_tables.py, which
//! says how. Do not change by hand.
//!
//! From the chords BTC heard in {songs} songs of the Free Music Archive and of a
//! private collection (as pull_tables.rs), {minutes[0]:.0f} minutes, and from the marks
//! of {len(made)} songs of the Artificial Audio Multitracks dataset (AAM, CC BY 4.0:
//! THIRD-PARTY.md), {minutes[1]:.0f} minutes.

/// How much of the time each chord sounds, in a major key and in a minor one,
/// by its root above the tonic, the major chords first and then the minor: in
/// songs as they are, which now and then take a chord from outside their key.
#[rustfmt::skip]
pub const BORROWS: [[f32; 24]; 2] = {nested(borrows, 0)};

/// The same in songs that keep to the scale: any other chord next to never.
#[rustfmt::skip]
pub const KEEPS: [[f32; 24]; 2] = {nested(keeps, 0)};

/// Which key a part of a song as it is leans to by its own chords alone, while
/// the song stands in a major key and in a minor one, by its tonic above the
/// song's, the major keys first and then the minor: of {parts} parts (as
/// All-In-One parts the songs).
#[rustfmt::skip]
pub const LEANS: [[f32; 24]; 2] = {nested(leans, 0)};

/// Which key such a song goes to when its own key changes, from a major key and
/// from a minor one: of {gone} changes. At {100 * with_key / new:.1f}% of the changes of part it does.
#[rustfmt::skip]
pub const TURNS: [[f32; 24]; 2] = {nested(turns, 0)};
"""
    with open(args.out, "w") as f:
        f.write(text)
    print("wrote", os.path.normpath(args.out))


if __name__ == "__main__":
    main()
