"""Slakh2100: whole pieces of music rendered from MIDI, with every part's
notes known. What is taken from it here is who is playing when: for each
piece, twenty times a second, which kinds of instrument have a note
sounding. Written beside the piece's looks (as `mix.flac.who`), it is what
the mind is taught to hear in the mix.

  python teach/slakh.py ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/looks/slakh

(Slakh2100 is by Ethan Manilow, Gordon Wichern, Prem Seetharaman and
Jonathan Le Roux, under CC BY 4.0: see THIRD-PARTY.md.)
"""

from __future__ import annotations

import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

import midi
from looks import A_SECOND

# The kinds told apart, and which of Slakh's classes of instrument each is.
# (What is none of them, the odd sitar or steel drum, is no one's.)
WHO = ("drums", "bass", "guitar", "keys", "strings", "winds", "synth")
CLASSES = {
    "Drums": 0,
    "Bass": 1,
    "Guitar": 2,
    "Piano": 3,
    "Organ": 3,
    "Chromatic Percussion": 3,
    "Strings": 4,
    "Strings (continued)": 4,
    "Brass": 5,
    "Reed": 5,
    "Pipe": 5,
    "Synth Lead": 6,
    "Synth Pad": 6,
    "Sound Effects": 6,
}
# A part this much quieter than the mix is as good as not there (decibels);
# a drum is heard for this long after it is struck, and a note this long
# after it is let go (seconds).
FAINT = -45.0
RINGS = 0.25
TAIL = 0.1


def stems(track: str) -> dict[str, dict[str, str]]:
    """What a Slakh track's metadata says of each of its parts."""
    out: dict[str, dict[str, str]] = {}
    now = None
    with open(os.path.join(track, "metadata.yaml")) as f:
        for line in f:
            if line.startswith("  S") and line.rstrip().endswith(":"):
                now = out.setdefault(line.strip()[:-1], {})
            elif now is not None and line.startswith("    ") and ":" in line:
                key, value = line.strip().split(":", 1)
                now[key] = value.strip()
            elif not line.startswith(" "):
                now = None
    return out


def beats(track: str) -> list[tuple[float, int, int]]:
    """A piece's beats, as midi.beats gives them, by the tempos its parts
    were played at: from the file of the part that goes on longest. (Those
    of `all_src.mid`, the piece as it was found, are not always the same.)"""
    best: list[tuple[float, int, int]] = []
    for stem, of in stems(track).items():
        if of.get("audio_rendered") != "true":
            continue
        try:
            of_part = midi.beats(os.path.join(track, "MIDI", stem + ".mid"))
        except (OSError, ValueError, IndexError):
            continue
        best = max(best, of_part, key=len)
    return best


def who(track: str, looks: int) -> np.ndarray:
    """Which kinds of instrument have a note sounding in each of `looks`
    looks of the track's mix, [looks, len(WHO)]: 1 where one has."""
    out = np.zeros((looks, len(WHO)), np.uint8)
    for stem, of in stems(track).items():
        kind = CLASSES.get(of.get("inst_class", ""))
        if kind is None or of.get("audio_rendered") != "true":
            continue
        try:
            if float(of.get("integrated_loudness", "0")) < FAINT:
                continue
            notes = midi.notes(os.path.join(track, "MIDI", stem + ".mid"))
        except (OSError, ValueError, IndexError):
            continue
        for note in notes:
            off = note.on + RINGS if kind == 0 else max(note.off, note.on + 0.05) + TAIL
            a, b = int(note.on * A_SECOND), int(np.ceil(off * A_SECOND))
            out[max(a, 0) : max(b, a + 1), kind] = 1
    return out


def write(job: tuple[str, str]) -> bool:
    track, looks_path = job
    with open(looks_path, "rb") as f:
        count = int(np.frombuffer(f.read(16)[12:16], "<u4")[0])
    try:
        found = who(track, count)
    except OSError:
        return False
    with open(looks_path[: -len(".looks")] + ".who", "wb") as f:
        f.write(found.tobytes())
    return True


def main() -> None:
    data, looks_root = (os.path.expanduser(p) for p in sys.argv[1:3])
    jobs = []
    for split in ("train", "validation", "test"):
        folder = os.path.join(looks_root, split)
        if not os.path.isdir(folder):
            continue
        for track in sorted(os.listdir(folder)):
            path = os.path.join(folder, track, "mix.flac.looks")
            if os.path.exists(path):
                jobs.append((os.path.join(data, split, track), path))
    with ProcessPoolExecutor(8) as pool:
        done = sum(pool.map(write, jobs, chunksize=16))
    print(f"{done} of {len(jobs)} pieces written")


if __name__ == "__main__":
    main()
