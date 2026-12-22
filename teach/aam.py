"""AAM, the Artificial Audio Multitracks (Ostermann and Vatolkin, TU
Dortmund; Zenodo record 5794629, v1.1.0, CC BY 4.0): 3,000 songs of two
to three minutes that a program wrote and played, each beat of which is
known exactly, with its place in the bar and its chord, and each part
with its key. All are in four, from 60 to 180 beats a minute, and more
than half change tempo from one part to the next. Beside the looks of
each song's mix (as the app's `write_looks` writes them, the mix named
`<number>_mix.<ext>`) this writes

  .pulse  where in the beat and in the bar the music is, how many beats
          a minute and how many to the bar (`truth.pulse_of`), from the
          song's `<number>_beatinfo.arff`
  .notes  the chord at each look (each beat's lasts until the next) and
          the key of the part it is in (`<number>_segments.arff`), as
          truth.py's notes; which notes sound, and the bass, are not
          known

  python teach/aam.py ~/buttercandy-teach/aam/annotations ~/buttercandy-teach/looks/aam

The annotations folder is searched through, so the three zips may each be
unpacked into a folder of its own under it.
"""

from __future__ import annotations

import csv
import os
import re
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

import numpy as np

from looks import A_SECOND
from truth import KNOWN_CHORD, KNOWN_KEY, NO_CHORD, NONE_OF_12, NOTES, pulse_of

ROOTS = {name: i for i, name in enumerate("C C# D D# E F F# G G# A A# B".split())}
# (What a chord or a key is not: none, or one that cannot be told.)
UNTOLD = -1


def rows_of(path: str) -> list[list[str]]:
    """The data of an ARFF file, each row's fields with their quotes
    taken off."""
    with open(path, encoding="utf-8", errors="replace") as f:
        lines = [line.strip() for line in f]
    lines = [line for line in lines if line and line[0] not in "@%"]
    return [row for row in csv.reader(lines, quotechar="'", skipinitialspace=True) if row]


def chord_of(name: str) -> int:
    """A chord or key as truth.py counts them (its root, 12 more for
    minor), `NO_CHORD` for none, or `UNTOLD`."""
    if name == "N.C.":
        return NO_CHORD
    m = re.fullmatch(r"([A-G]#?)(maj|min)", name)
    if not m:
        return UNTOLD
    return ROOTS[m.group(1)] + (12 if m.group(2) == "min" else 0)


def beats_of(rows: list[list[str]]) -> list[tuple[float, int, int]]:
    """Each beat of a song: when (seconds), which of its bar (0 the first),
    and how many its bar has. A bar is the run of beats from one first
    beat to the next; a first or last bar cut short has as many as most
    bars."""
    beats = [(float(r[0]), int(r[1]), int(r[2])) for r in rows]
    runs: list[list[int]] = []
    for i, (_, bar, quarter) in enumerate(beats):
        if not runs or quarter == 1 or bar != beats[i - 1][1]:
            runs.append([])
        runs[-1].append(i)
    usual = Counter(len(r) for r in runs[1:-1] or runs).most_common(1)[0][0] if runs else 4
    out = []
    for k, run in enumerate(runs):
        per = usual if k in (0, len(runs) - 1) and len(run) < usual else len(run)
        for i in run:
            out.append((beats[i][0], beats[i][2] - 1, per))
    return out


def notes_of(beat_rows: list[list[str]], part_rows: list[list[str]], looks: int) -> np.ndarray:
    out = np.zeros((looks, NOTES), np.uint8)
    out[:, 12], out[:, 13], out[:, 14] = NONE_OF_12, NO_CHORD, NO_CHORD
    # (A look is heard when it ends.)
    t = (np.arange(looks) + 1.0) / A_SECOND
    if len(beat_rows) >= 2:
        when = np.array([float(r[0]) for r in beat_rows])
        chords = np.array([chord_of(r[3]) if len(r) > 3 else UNTOLD for r in beat_rows])
        i = np.searchsorted(when, t, side="right") - 1
        # (The last beat lasts as long as the one before it.)
        known = (i >= 0) & (t < when[-1] + (when[-1] - when[-2]))
        i = np.clip(i, 0, len(when) - 1)
        known &= chords[i] != UNTOLD
        out[known, 13] = chords[i[known]]
        out[known, 15] |= KNOWN_CHORD
    parts = [(float(r[0]), chord_of(r[3]) if len(r) > 3 else UNTOLD) for r in part_rows]
    if len(parts) >= 2:
        # (The last row is where the song ends.)
        starts = np.array([p[0] for p in parts[:-1]])
        keys = np.array([p[1] for p in parts[:-1]])
        j = np.searchsorted(starts, t, side="right") - 1
        known = (j >= 0) & (t < parts[-1][0])
        j = np.clip(j, 0, len(starts) - 1)
        known &= (keys[j] != UNTOLD) & (keys[j] != NO_CHORD)
        out[known, 14] = keys[j[known]]
        out[known, 15] |= KNOWN_KEY
    return out


def put(path: str, data: np.ndarray) -> None:
    """Writes whole or not at all."""
    with open(path + ".part", "wb") as f:
        f.write(data.tobytes())
    os.replace(path + ".part", path)


def write(job: tuple[str, str, str]) -> bool:
    beat_arff, part_arff, looks_path = job
    with open(looks_path, "rb") as f:
        count = int(np.frombuffer(f.read(16)[12:16], "<u4")[0])
    base = looks_path[: -len(".looks")]
    try:
        beat_rows = rows_of(beat_arff)
        put(base + ".pulse", pulse_of(beats_of(beat_rows), count))
        put(base + ".notes", notes_of(beat_rows, rows_of(part_arff), count))
    except (OSError, ValueError, IndexError):
        return False
    return True


def main() -> None:
    notes, looks_root = (os.path.expanduser(p) for p in sys.argv[1:3])
    found: dict[str, dict[str, str]] = {}
    for folder, _, files in os.walk(notes):
        for name in files:
            m = re.fullmatch(r"(\d{4})_(beatinfo|segments)\.arff", name)
            if m:
                found.setdefault(m.group(1), {})[m.group(2)] = os.path.join(folder, name)
    jobs = []
    for folder, _, files in os.walk(looks_root):
        for name in sorted(files):
            m = re.fullmatch(r"(\d{4})_mix\.\w+\.looks", name)
            if m and len(found.get(m.group(1), {})) == 2:
                of = found[m.group(1)]
                jobs.append((of["beatinfo"], of["segments"], os.path.join(folder, name)))
    with ProcessPoolExecutor(8) as pool:
        done = sum(pool.map(write, jobs, chunksize=16))
    print(f"{done} of {len(jobs)} songs written ({len(found)} with beats and parts known)")


if __name__ == "__main__":
    main()
