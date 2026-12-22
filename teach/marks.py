"""What other nets marked of each recording, written beside its looks as
truth.py writes what is known of Slakh's pieces, so that the same scripts
teach on both.

  python teach/marks.py --looks ~/buttercandy-teach/looks/music \\
      --beats ~/buttercandy-teach/marks/beats --chords ~/buttercandy-teach/marks/chords \\
      --stems ~/buttercandy-teach/marks/stems --parts ~/buttercandy-teach/marks/parts

For a song `<song>.looks` under `--looks`, from the marks of the same name
under the other folders:

  <song>.pulse  from <song>.beats (mark_beats.py): where in the beat and
                the bar each look is, as truth.py's
  <song>.notes  from <song>.npy (BTC's chords, twenty-five numbers a
                frame of 10/108 seconds): the chord at each look and the
                key that best fits the song's chords; the notes sounding
                and the bass note are not known
  <song>.parts  from <song>.stems.npy (mark_stems.py): the level of the
                drums, the bass, the rest, the singing and the whole song
                at each look (decibels)
  <song>.form   from <song>.parts (mark_parts.py): which kind of part of
                the song each look is in (1 intro, 2 verse, 3 chorus, 4
                bridge, 5 instrumental or solo, 6 break, 7 outro; 0 where
                nothing is known, as before the music and after it), and
                how many seconds it is since the song last went over to
                another part and until it next does (`FAR` where it has
                not yet, or will not again)

The marks are another net's, not the truth: a net taught on them learns
from recordings, which Slakh's rendered pieces are not, at the price of
the marking net's mistakes.
"""

from __future__ import annotations

import argparse
import bisect
import os

import numpy as np

from looks import A_SECOND
from truth import KNOWN_CHORD, KNOWN_KEY, MAJOR, MINOR, NO_CHORD, NONE_OF_12, NOTES, pulse_of

# Beats further apart than this are not one after another: the marking
# net lost the beat between them, or there was none.
LONGEST = 1.5
# A bar of fewer beats or more than these is no bar: the marking net
# missed a first beat or told one too many.
BARS = (2, 7)
# How long one of BTC's frames is.
FRAME = 10.0 / 108.0
PARTS = 5
# The kinds of part a song has, as All-In-One names them, by number; and
# what stands for a change of part that is not there.
KINDS = {"intro": 1, "verse": 2, "chorus": 3, "bridge": 4, "inst": 5, "solo": 5, "break": 6, "outro": 7}
FAR = 999.0
FORM = 3


def beats_of(path: str) -> list[tuple[float, int, int]]:
    """A `.beats` file as truth.py's beats: when, which of its bar, how
    many its bar has (0: not known)."""
    rows = []
    with open(path) as f:
        for line in f:
            words = line.split()
            if len(words) == 2:
                rows.append((float(words[0]), int(words[1])))
    firsts = [j for j, (_, n) in enumerate(rows) if n == 1]
    if not firsts:
        return [(t, 0, 0) for t, _ in rows]
    spans = [b - a for a, b in zip(firsts, firsts[1:])] or [len(rows) - firsts[0]]
    out = []
    for j, (t, _) in enumerate(rows):
        k = bisect.bisect_right(firsts, j) - 1
        per = spans[min(max(k, 0), len(spans) - 1)]
        if not BARS[0] <= per <= BARS[1]:
            out.append((t, 0, 0))
        elif k < 0:
            out.append((t, (per - (firsts[0] - j) % per) % per, per))
        else:
            out.append((t, (j - firsts[k]) % per, per))
    return out


def notes_of(likely: np.ndarray, looks: int) -> np.ndarray:
    """BTC's frames as truth.py's notes: the chord of each look, and the
    key of the song."""
    out = np.zeros((looks, NOTES), np.uint8)
    out[:, 12], out[:, 13], out[:, 14] = NONE_OF_12, NO_CHORD, NO_CHORD
    if len(likely) == 0:
        return out
    # (BTC counts C, C minor, C#, C# minor, ...; here majors come first.)
    theirs = likely.argmax(1)
    chords = np.where(theirs == 24, NO_CHORD, theirs // 2 + 12 * (theirs % 2))
    frame = np.minimum(((np.arange(looks) + 0.5) / A_SECOND / FRAME).astype(np.int64), len(chords) - 1)
    out[:, 13] = chords[frame]
    out[:, 15] = KNOWN_CHORD
    # The key: the one whose scale best fits the notes of the song's
    # chords, each for as long as it lasts.
    whole = np.zeros(12)
    for chord, frames in zip(*np.unique(chords, return_counts=True)):
        if chord < NO_CHORD:
            for step in (0, 3 if chord >= 12 else 4, 7):
                whole[(chord % 12 + step) % 12] += frames
    if whole.sum() >= 30.0 / FRAME:
        fits = [np.corrcoef(np.roll(shape, root), whole)[0, 1] for shape in (MAJOR, MINOR) for root in range(12)]
        out[:, 14] = int(np.argmax(fits))
        out[:, 15] |= KNOWN_KEY
    return out


def parts_of(levels: np.ndarray, looks: int) -> np.ndarray:
    out = np.full((looks, PARTS), -100.0, np.float32)
    n = min(looks, len(levels))
    out[:n] = levels[:n]
    return out


def form_of(path: str, looks: int) -> np.ndarray:
    """A `.parts` file as the form at each look: the kind of part, and
    how long since and until a change of part. The music beginning and
    ending are no changes of part."""
    rows = []
    with open(path) as f:
        for line in f:
            words = line.split()
            if len(words) == 3:
                rows.append((float(words[0]), float(words[1]), words[2]))
    out = np.zeros((looks, FORM), np.float32)
    out[:, 1:] = FAR
    # (A look is heard when it ends.)
    t = (np.arange(looks) + 1.0) / A_SECOND
    for a, b, kind in rows:
        if kind in KINDS:
            out[(t >= a) & (t < b), 0] = KINDS[kind]
    changes = np.array([a for (a, _, kind), (_, _, before) in zip(rows[1:], rows) if kind in KINDS and before in KINDS])
    if len(changes):
        i = np.searchsorted(changes, t, side="right")
        out[:, 1] = np.where(i > 0, t - changes[np.maximum(i - 1, 0)], FAR)
        out[:, 2] = np.where(i < len(changes), changes[np.minimum(i, len(changes) - 1)] - t, FAR)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", required=True)
    ap.add_argument("--beats")
    ap.add_argument("--chords")
    ap.add_argument("--stems")
    ap.add_argument("--parts")
    args = ap.parse_args()
    root = os.path.expanduser(args.looks)
    written = {"pulse": 0, "notes": 0, "parts": 0, "form": 0}
    songs = 0
    for dir, _, files in os.walk(root):
        for file in sorted(files):
            if not file.endswith(".looks"):
                continue
            songs += 1
            path = os.path.join(dir, file)
            song = os.path.relpath(path, root)[: -len(".looks")]
            # (A copy of a song decoded for the other nets is named for it,
            # with its own ending after: the marks of `<song>.wav` or
            # `<song>.flac` are those of `<song>`.)
            names = [song] + [song[: -len(end)] for end in (".wav", ".flac") if song.endswith(end)]
            with open(path, "rb") as f:
                looks = int(np.frombuffer(f.read(16)[12:16], "<u4")[0])
            for kind, folder, ending in (
                ("pulse", args.beats, ".beats"),
                ("notes", args.chords, ".npy"),
                ("parts", args.stems, ".stems.npy"),
                ("form", args.parts, ".parts"),
            ):
                found = [os.path.join(os.path.expanduser(folder), name + ending) for name in names] if folder else []
                marks = next((m for m in found if os.path.exists(m)), "")
                if not marks:
                    continue
                if kind == "pulse":
                    known = pulse_of(beats_of(marks), looks, LONGEST)
                elif kind == "notes":
                    known = notes_of(np.load(marks).astype(np.float32), looks)
                elif kind == "form":
                    known = form_of(marks, looks)
                else:
                    known = parts_of(np.load(marks).astype(np.float32), looks)
                with open(path[: -len(".looks")] + "." + kind, "wb") as f:
                    f.write(known.tobytes())
                written[kind] += 1
    print(f"{songs} songs: " + ", ".join(f"{n} with {kind}" for kind, n in written.items()))


if __name__ == "__main__":
    main()
