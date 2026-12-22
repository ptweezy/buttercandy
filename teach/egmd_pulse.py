"""E-GMD for the pulse: drums as people played them, to a click, with where
their beats and bars fall known from the MIDI each was played as. Songs
are seldom fast and seldom in three, and a net that has heard no fast
music says it is slow (README, "What was learned"): so every performance
of 150 beats a minute or more, and every one in three, is taken through
ten of the set's kits; the others through one, so that drums alone are
not taken for fast ones.

  python teach/egmd_pulse.py links --set ~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 --to ~/buttercandy-teach/e-gmd-pulse
  BUTTERCANDY_FROM=~/buttercandy-teach/e-gmd-pulse BUTTERCANDY_TO=~/buttercandy-teach/looks/e-gmd \\
    cargo test --release --locked write_looks -- --ignored --nocapture
  python teach/egmd_pulse.py truth --set ~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 --looks ~/buttercandy-teach/looks/e-gmd

`links` lays links to the recordings chosen, for the looks to be written
from; `truth` writes a `.pulse` beside each look file (truth.py). The
beats are known from a little before the first note to a beat after the
last, and nowhere else. A recording kept as FLAC to save room (the same
samples) is taken where the set's list names its WAV.
"""

from __future__ import annotations

import argparse
import csv
import os

import numpy as np

import looks as looks_of
import midi
from truth import pulse_of

FAST = 150.0
KITS = 10


def chosen(root: str, seed: int = 1) -> list[dict]:
    """The rows of the set's list taken: grooves in four or three (not
    fills, which are a bar or two, nor fives), each through one kit, or
    through `KITS` if it is fast or in three."""
    with open(os.path.join(root, "e-gmd-v1.0.0.csv")) as f:
        rows = [r for r in csv.DictReader(f) if r["beat_type"] == "beat" and r["time_signature"] in ("4-4", "3-4")]
    rng = np.random.default_rng(seed)
    by: dict[str, list[dict]] = {}
    for r in rows:
        by.setdefault(r["id"], []).append(r)
    out = []
    for key in sorted(by):
        kits = by[key]
        rare = float(kits[0]["bpm"]) >= FAST or kits[0]["time_signature"] == "3-4"
        take = min(KITS if rare else 1, len(kits))
        out += [kits[i] for i in sorted(rng.choice(len(kits), take, replace=False))]
    return out


def kept(root: str, name: str) -> str:
    """A recording as the set's list names it, or its FLAC where only that
    is kept."""
    flac = os.path.splitext(name)[0] + ".flac"
    gone = not os.path.exists(os.path.join(root, name))
    return flac if gone and os.path.exists(os.path.join(root, flac)) else name


def links(root: str, to: str) -> None:
    rows = chosen(root)
    for r in rows:
        name = kept(root, r["audio_filename"])
        at = os.path.join(to, name)
        os.makedirs(os.path.dirname(at), exist_ok=True)
        # (A link to a WAV since kept as FLAC leads nowhere: it goes.)
        listed = os.path.join(to, r["audio_filename"])
        if listed != at and os.path.islink(listed) and not os.path.exists(listed):
            os.remove(listed)
        if not os.path.lexists(at):
            os.symlink(os.path.join(root, name), at)
    fast = sum(float(r["bpm"]) >= FAST for r in rows)
    three = sum(r["time_signature"] == "3-4" for r in rows)
    seconds = sum(float(r["duration"]) for r in rows)
    print(f"{len(rows)} recordings ({seconds / 3600:.1f} hours): {fast} fast, {three} in three")


def truth(root: str, looks_root: str) -> None:
    written = 0
    for r in chosen(root):
        names = (r["audio_filename"], os.path.splitext(r["audio_filename"])[0] + ".flac")
        path = next((p for p in (os.path.join(looks_root, n + ".looks") for n in names) if os.path.exists(p)), "")
        if not path:
            continue
        count = len(looks_of.read(path))
        beats = midi.beats(os.path.join(root, r["midi_filename"]))
        notes = midi.notes(os.path.join(root, r["midi_filename"]))
        if len(beats) < 8 or not notes:
            continue
        beat = 60.0 / float(r["bpm"])
        first, last = notes[0].on, max(n.on for n in notes)
        beats = [b for b in beats if first - 0.5 * beat <= b[0] <= last + beat]
        with open(path[: -len(".looks")] + ".pulse", "wb") as f:
            f.write(pulse_of(beats, count).tobytes())
        written += 1
    print(f"{written} truths written")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=("links", "truth"))
    ap.add_argument("--set", required=True, help="the E-GMD folder (with e-gmd-v1.0.0.csv)")
    ap.add_argument("--to", help="where to lay the links (links)")
    ap.add_argument("--looks", help="where the looks were written (truth)")
    args = ap.parse_args()
    root = os.path.expanduser(args.set)
    if args.what == "links":
        links(root, os.path.expanduser(args.to))
    else:
        truth(root, os.path.expanduser(args.looks))


if __name__ == "__main__":
    main()
