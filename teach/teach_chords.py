"""Teaches the harmony: a net (net.py) that says, of every look, which of
the twelve notes are sounding, which is the bass note, what chord that is
and what key the music is in. It is taught on Slakh's pieces, whose notes
are known from the MIDI they were made from (truth.py writes them out,
with the chord and the key they make).

  python teach/teach_chords.py --looks ~/buttercandy-teach/looks/slakh --out ~/buttercandy-teach/nets/chords-1.bin

Each stretch is heard a few notes higher or lower than it was written, so
that every key is heard as often as any other.
"""

from __future__ import annotations

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
import torch

import held
import lessons
import net as nets
import rooms
from looks import A_SECOND
from truth import KNOWN_BASS, KNOWN_CHORD, KNOWN_KEY, KNOWN_SOUNDING, NO_CHORD, NONE_OF_12, NOTES

# The answers, in order: the twelve notes, the bass note (or none), the
# chord (or none) and the key (or none).
SOUNDING, BASS, CHORD, KEY = slice(0, 12), slice(12, 25), slice(25, 50), slice(50, 75)
OUTS = 75


def raised(notes: np.ndarray, up: int) -> np.ndarray:
    """What is known of the notes, `up` notes higher."""
    out = notes.copy()
    out[:, :12] = np.roll(notes[:, :12], up, axis=1)
    bass = notes[:, 12].astype(np.int64)
    out[:, 12] = np.where(bass < NONE_OF_12, (bass + up) % 12, NONE_OF_12)
    for col in (13, 14):
        chord = notes[:, col].astype(np.int64)
        out[:, col] = np.where(chord < NO_CHORD, (chord % 12 + up) % 12 + 12 * (chord // 12), NO_CHORD)
    return out


def off(out: torch.Tensor, notes: torch.Tensor) -> torch.Tensor:
    """How far the answers are from what is known of each look (its
    sixteenth number says which of them are)."""
    out, notes = out.flatten(0, 1), notes.flatten(0, 1).long()
    ce = torch.nn.functional.cross_entropy
    known = lambda bit: (notes[:, 15] & bit) > 0
    total = out.new_zeros(())
    if (k := known(KNOWN_SOUNDING)).any():
        total = total + torch.nn.functional.binary_cross_entropy_with_logits(out[k][:, SOUNDING], notes[k][:, :12].float())
    if (k := known(KNOWN_BASS)).any():
        total = total + 0.5 * ce(out[k][:, BASS], notes[k][:, 12])
    if (k := known(KNOWN_CHORD)).any():
        total = total + ce(out[k][:, CHORD], notes[k][:, 13], label_smoothing=0.05)
    if (k := known(KNOWN_KEY)).any():
        total = total + 0.5 * ce(out[k][:, KEY], notes[k][:, 14], label_smoothing=0.05)
    return total


def judged(out: np.ndarray, notes: np.ndarray) -> dict:
    """Of one piece: how often the chord, its root, the key and the bass
    note are right (where there is a chord, a key, a bass note)."""
    chord, key, bass = out[:, CHORD].argmax(1), out[:, KEY].argmax(1), out[:, BASS].argmax(1)
    known = lambda bit: (notes[:, 15] & bit) > 0
    is_chord, no_chord = known(KNOWN_CHORD) & (notes[:, 13] < NO_CHORD), known(KNOWN_CHORD) & (notes[:, 13] == NO_CHORD)
    is_bass, is_key = known(KNOWN_BASS) & (notes[:, 12] < NONE_OF_12), known(KNOWN_KEY)
    if is_chord.sum() < A_SECOND:
        return {}
    found = {
        "chord": float((chord == notes[:, 13])[is_chord].mean()),
        "root": float(((chord % 12 == notes[:, 13] % 12) & (chord < NO_CHORD))[is_chord].mean()),
        "none": float((chord == NO_CHORD)[no_chord].mean()) if no_chord.any() else 1.0,
    }
    if is_key.any():
        found["key"] = float((key == notes[:, 14])[is_key].mean())
    if is_bass.any():
        found["bass"] = float((bass == notes[:, 12])[is_bass].mean())
    return found


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files with .notes beside them")
    ap.add_argument("--shares", nargs="+", type=float, help="how often to teach on each folder, against the others")
    ap.add_argument("--rate", type=float, default=2e-3)
    ap.add_argument("--deep", action="store_true", help="the stack of filters twice over")
    ap.add_argument("--semis", action="store_true", help="show the net the single notes too")
    ap.add_argument("--early", action="store_true", help="show the net the new sound of each look's first half too")
    ap.add_argument("--out", required=True)
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    ap.add_argument("--steps", type=int, default=6000)
    ap.add_argument("--stretches", type=int, default=48)
    ap.add_argument("--seconds", type=float, default=30.0)
    ap.add_argument("--wide", type=int, default=96)
    ap.add_argument("--check", type=int, default=500)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3, help="threads that make lessons ready")
    held.asks(ap)
    rooms.asks(ap)
    args = ap.parse_args()

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.manual_seed(args.seed)
    taught, kept = lessons.gathered(args.looks, {"notes": (NOTES, np.uint8)}, held.lists(args.lists), args.limit)
    heard = rooms.Heard(args, args.looks, taught, kept)
    reach = nets.REACH + nets.REACH if args.deep else nets.REACH
    net = nets.Follower(OUTS, args.wide, reach, semis=args.semis, early=args.early).to(device)
    long = int(args.seconds * A_SECOND)

    def made(rng: np.random.Generator):
        looks, notes, imitate = [], [], []
        for _ in range(args.stretches):
            piece, bare = heard.through(lessons.one_of(taught, rng, args.shares), rng)
            imitate.append(bare)
            up = int(rng.integers(-5, 7))
            pace = float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0
            x, of = lessons.cut(piece, rng, long, pace, up, bright=int(rng.choice([-1, 0, 0, 1])))
            looks.append(x), notes.append(raised(of["notes"], up))
        return heard.made(np.stack(looks), imitate, rng), np.stack(notes)

    ready = lessons.Ready(made, args.seed, args.workers)

    def lesson() -> torch.Tensor:
        looks, notes = (torch.from_numpy(rows).to(device) for rows in ready())
        return off(net(looks), notes)

    def judge(kept):
        score, said = None, []
        for root, pieces in zip(args.looks, kept):
            found: dict[str, list[float]] = {}
            for piece in pieces:
                out = net(torch.from_numpy(piece.looks[: 240 * A_SECOND].copy()).to(device)[None])[0].cpu().numpy()
                for key, value in judged(out, piece.known["notes"][: 240 * A_SECOND]).items():
                    found.setdefault(key, []).append(value)
            m = {key: float(np.mean(values)) for key, values in found.items()}
            said.append(
                f"{os.path.basename(root.rstrip('/'))}: chord right {100 * m['chord']:.0f}% (its root {100 * m['root']:.0f}%), no chord told "
                f"where none is {100 * m['none']:.0f}%, key {100 * m.get('key', 0):.0f}%, bass note {100 * m.get('bass', 0):.0f}%"
            )
            if score is None:
                score = m["chord"] + 0.5 * m.get("key", 0)
        return score, "; ".join(said)

    def check():
        score, said = heard.checked(judge, kept, 240 * A_SECOND)
        return score, "kept back, " + said

    lessons.teach(net, lesson, check, args.steps, args.out, args.check, args.check_looks, args.rate)
    ready.done()


if __name__ == "__main__":
    main()
