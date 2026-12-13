"""Slakh2100, again: what is known of each piece from the MIDI it was made
from, beyond who is playing (slakh.py). For every look of a piece's mix:

  mix.flac.pulse  where in the beat and in the bar the music is (each 0..1,
                  or -1 where the piece has no beat yet or no more), how
                  many beats a minute, and how many to the bar
  mix.flac.notes  which of the twelve notes are sounding, the bass note,
                  the chord and the key (see `NOTES`)

  python teach/truth.py ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/looks/slakh

The beats are where the MIDI's own tempos and time signatures put them.
The chord is the triad that best fits the notes of each beat (the bass
note counting for more), kept from beat to beat while it still fits; the
key is the one whose scale best fits the notes of the whole piece.
"""

from __future__ import annotations

import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

import midi
from looks import A_SECOND
from slakh import FAINT, stems

# What a look's sixteen numbers of notes are: twelve of whether each note
# of the scale sounds (C first), the bass note (0..11, `NONE_OF_12` for
# none), the chord (its root, and 12 more for minor; `NO_CHORD` for none),
# the key (the same), and which of those are known: one bit each
# (`KNOWN_SOUNDING` and so on). Of a piece made from MIDI all are; of a
# recording that another net marked (marks.py), only what that net told.
NOTES = 16
NONE_OF_12 = 12
NO_CHORD = 24
KNOWN_SOUNDING, KNOWN_BASS, KNOWN_CHORD, KNOWN_KEY = 1, 2, 4, 8
PULSE = 4

# How well each note of the scale fits a major and a minor key (Krumhansl
# and Kessler's listeners).
MAJOR = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
MINOR = np.array([6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])
# A triad's notes above its root, and what each counts for; what a note
# outside it costs, what the bass note adds to its own chord, and how much
# better another chord must fit before the last one is let go (all against
# everything sounding in the beat).
TRIADS = ((0, 4, 7), (0, 3, 7))
OUTSIDE = 0.5
BASS = 0.5
BETTER = 0.08
# A bass note is one this low (MIDI), or any of a bass's.
LOW = 52


def pulse(track: str, looks: int) -> np.ndarray:
    try:
        beats = midi.beats(os.path.join(track, "all_src.mid"))
    except (OSError, ValueError, IndexError):
        beats = []
    return pulse_of(beats, looks)


def pulse_of(beats: list[tuple[float, int, int]], looks: int, longest: float = 0.0) -> np.ndarray:
    """`beats`: when each is (seconds), which of its bar (0 the first), and
    how many its bar has (0 where the bars are not known: the place in
    the bar is then -1). Beats more than `longest` seconds apart, if that
    is given, have nothing known between them."""
    out = np.full((looks, PULSE), -1.0, np.float32)
    if len(beats) < 4:
        return out
    when = np.array([b[0] for b in beats])
    # (A look is heard when it ends.)
    t = (np.arange(looks) + 1.0) / A_SECOND
    i = np.searchsorted(when, t, side="right") - 1
    known = (i >= 0) & (i + 1 < len(when))
    i = np.clip(i, 0, len(when) - 2)
    long = when[i + 1] - when[i]
    known &= long > 0
    if longest:
        known &= long <= longest
    i, long = i[known], long[known]
    part = (t[known] - when[i]) / long
    per = np.array([b[2] for b in beats])[i]
    out[known, 0] = part
    out[known, 1] = np.where(per > 0, (np.array([b[1] for b in beats])[i] + part) / np.maximum(per, 1), -1.0)
    out[known, 2] = 60.0 / long
    out[known, 3] = per
    return out


def notes(track: str, looks: int, beats: np.ndarray) -> np.ndarray:
    """`beats`: when each beat is, in seconds."""
    out = np.zeros((looks, NOTES), np.uint8)
    out[:, 12], out[:, 13], out[:, 14] = NONE_OF_12, NO_CHORD, NO_CHORD
    out[:, 15] = KNOWN_SOUNDING | KNOWN_BASS | KNOWN_CHORD | KNOWN_KEY
    played: list[tuple[midi.Note, bool]] = []
    for stem, of in stems(track).items():
        if of.get("is_drum") == "true" or of.get("audio_rendered") != "true":
            continue
        try:
            if float(of.get("integrated_loudness", "0")) < FAINT:
                continue
            for note in midi.notes(os.path.join(track, "MIDI", stem + ".mid")):
                played.append((note, of.get("inst_class") == "Bass"))
        except (OSError, ValueError, IndexError):
            continue
    if not played:
        return out
    lowest = np.full(looks, 128)
    for note, _ in played:
        a, b = int(note.on * A_SECOND), max(int(np.ceil(note.off * A_SECOND)), int(note.on * A_SECOND) + 1)
        out[a:b, note.pitch % 12] = 1
        lowest[a:b] = np.minimum(lowest[a:b], note.pitch)
    out[:, 12] = np.where(lowest < 128, lowest % 12, NONE_OF_12)
    # The key: of all the piece's notes, each for as long as it sounds.
    whole = np.zeros(12)
    for note, _ in played:
        whole[note.pitch % 12] += max(note.off - note.on, 0.05)
    fits = [np.corrcoef(np.roll(shape, root), whole)[0, 1] for shape in (MAJOR, MINOR) for root in range(12)]
    out[:, 14] = int(np.argmax(fits))
    # The chord of each beat.
    if len(beats) < 2:
        return out
    weight = np.zeros((len(beats) - 1, 12))
    low = np.zeros((len(beats) - 1, 12))
    for note, bass in played:
        first = max(int(np.searchsorted(beats, note.on, side="right")) - 1, 0)
        for j in range(first, len(beats) - 1):
            if beats[j] >= note.off:
                break
            share = (min(note.off, beats[j + 1]) - max(note.on, beats[j])) * (0.5 + 0.5 * note.hard)
            if share > 0:
                weight[j, note.pitch % 12] += share
                if bass or note.pitch < LOW:
                    low[j, note.pitch % 12] += share
    last = NO_CHORD
    for j in range(len(weight)):
        all_of = weight[j].sum()
        chord = NO_CHORD
        if all_of > 0.05 * (beats[j + 1] - beats[j]) and (weight[j] > 0.1 * all_of).sum() >= 2:
            fit = np.empty(24)
            for kind, triad in enumerate(TRIADS):
                for root in range(12):
                    inside = sum(weight[j, (root + step) % 12] for step in triad)
                    fit[12 * kind + root] = inside - OUTSIDE * (all_of - inside) + BASS * low[j, root]
            chord = int(np.argmax(fit))
            if last != NO_CHORD and fit[last] > fit[chord] - BETTER * all_of:
                chord = last
        last = chord
        a, b = int(np.ceil(beats[j] * A_SECOND)), int(np.ceil(beats[j + 1] * A_SECOND))
        out[a:b, 13] = chord
    return out


def write(job: tuple[str, str]) -> bool:
    track, looks_path = job
    with open(looks_path, "rb") as f:
        count = int(np.frombuffer(f.read(16)[12:16], "<u4")[0])
    try:
        beats = np.array([b[0] for b in midi.beats(os.path.join(track, "all_src.mid"))])
    except (OSError, ValueError, IndexError):
        beats = np.zeros(0)
    try:
        with open(looks_path[: -len(".looks")] + ".pulse", "wb") as f:
            f.write(pulse(track, count).tobytes())
        with open(looks_path[: -len(".looks")] + ".notes", "wb") as f:
            f.write(notes(track, count, beats).tobytes())
    except OSError:
        return False
    return True


def beside(looks_path: str, kind: str, wide: int, dtype) -> np.ndarray | None:
    """What was written beside a piece's looks (`kind` is "pulse" or
    "notes"), or nothing."""
    path = looks_path[: -len(".looks")] + "." + kind
    if not os.path.exists(path):
        return None
    return np.fromfile(path, dtype).reshape(-1, wide)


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
