"""Teaches the pulse: a net (net.py) that says, of every look, where in the
beat and where in the bar the music is, and how fast it goes. It is taught
on Slakh's pieces, whose beats and bars are known from the MIDI they were
made from (truth.py writes them out), and on recordings whose beats and
bars another net marked (marks.py): the first are exact but rendered, the
second are real music with that net's mistakes.

  python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh \
      --shares 2 1 --out ~/buttercandy-teach/nets/pulse-3.bin

The net kept is the one that does best on the pieces kept back from the
folder named first.

Where in the beat, and in the bar, are each asked for as a point on a
circle (once round is one beat, or one bar): a net unsure of it answers
near the middle, so how far out its answer lies says how sure it is. How
fast is one of `TEMPOS` steps, sixteen to a doubling, from `SLOWEST` beats
a minute up. Each stretch is played faster or slower than it was written
(`--paces`), so that every tempo is heard, and pieces in three to the bar,
which are rare, may be taught on more often than the rest (`--threes`), as
may fast pieces (`--fasts`): a stretch played faster does not teach fast
music.
A share of the stretches may begin where the piece does (`--starts`), as a
song is heard when it begins: a third with nothing before, a third after up
to `--hush` seconds of silence, and a third after the end of another piece
and a few seconds of silence or none. A stretch from anywhere seldom has a
song's first bars, where there is least to go on, and never a song after
another, which the net must let go of.

A `--centered` net hears as far after each look as before it (net.py), as
a music file can be heard, whole, before it plays: its answers come late,
and each is asked of the look it is centered on.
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

TEMPOS = 40
SLOWEST = 40.0
A_DOUBLING = 16
OUTS = 4 + TEMPOS


def step_of(bpm):
    """Which of the tempo steps so many beats a minute is."""
    return np.clip(np.round(np.log2(np.maximum(bpm, 1.0) / SLOWEST) * A_DOUBLING), 0, TEMPOS - 1).astype(np.int64)


def wanted(pulse: np.ndarray, pace: float):
    """What the net should answer at each look: the two points on their
    circles, and the tempo's step; and whether the beat is known there,
    and the bar."""
    # (Past a piece's end nothing is known: there the numbers are noughts.)
    beat = (pulse[:, 0] >= 0) & (pulse[:, 2] > 0)
    known = np.stack([beat, beat & (pulse[:, 1] >= 0)], 1)
    turn = 2 * np.pi * pulse[:, :2]
    points = np.concatenate([np.cos(turn[:, :1]), np.sin(turn[:, :1]), np.cos(turn[:, 1:]), np.sin(turn[:, 1:])], 1)
    return points.astype(np.float32), step_of(pulse[:, 2] * pace), known


def off(out: torch.Tensor, points: torch.Tensor, tempo: torch.Tensor, known: torch.Tensor) -> torch.Tensor:
    """How far the answers are from what was wanted, where that is known."""
    beat, bar = known[..., 0], known[..., 1]
    near = torch.nn.functional.cross_entropy(out[beat][:, 4:], tempo[beat], label_smoothing=0.1)
    away = (out[..., :4] - points) ** 2
    return (away[beat][:, :2].mean() + away[bar][:, 2:].mean() if bar.any() else away[beat][:, :2].mean() * 2.0) + 0.5 * near


def judged(out: np.ndarray, pulse: np.ndarray, pace: float = 1.0) -> dict:
    """Of one piece: how far the beat and the bar are from where they are
    (in beats, in bars; half the looks are nearer than this), how often
    the bar is told to within a quarter of one, and how often the tempo's
    step is the right one, or a neighbor of it, or that of half or twice
    the tempo."""
    known = (pulse[:, 0] >= 0) & (pulse[:, 2] > 0)
    if known.sum() < 5 * A_SECOND:
        return {}
    out, pulse = out[known], pulse[known]
    away = lambda x, y, of: np.abs((np.arctan2(y, x) / (2 * np.pi) - of + 0.5) % 1.0 - 0.5)
    beat = away(out[:, 0], out[:, 1], pulse[:, 0])
    told = out[:, 4:].argmax(1)
    apart = np.abs(told - step_of(pulse[:, 2] * pace))
    found = {
        "beat": float(np.median(beat)),
        "beat near": float((beat < 0.15).mean()),
        "tempo": float((apart <= 1).mean()),
        "tempo, any": float(((apart <= 1) | (np.abs(apart - A_DOUBLING) <= 1)).mean()),
    }
    barred = pulse[:, 1] >= 0
    if barred.sum() >= 5 * A_SECOND:
        bar = away(out[barred, 2], out[barred, 3], pulse[barred, 1])
        found["bar"], found["bar near"] = float(np.median(bar)), float((bar < 0.125).mean())
    return found


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files with .pulse beside them")
    ap.add_argument("--shares", nargs="+", type=float, help="how often to teach on each folder, against the others")
    ap.add_argument("--rate", type=float, default=2e-3)
    ap.add_argument("--semis", action="store_true", help="show the net the single notes too")
    ap.add_argument("--early", action="store_true", help="show the net the new sound of each look's first half too")
    ap.add_argument("--paces", type=float, nargs=2, default=[0.75, 1.33], help="how much slower and faster a stretch may be played")
    ap.add_argument("--threes", type=float, default=1.0, help="how many times as often a piece in three to the bar is taught on")
    ap.add_argument("--fasts", type=float, default=1.0, help="how many times as often a fast piece (see --fast) is taught on")
    ap.add_argument("--fast", type=float, default=170.0, help="what --fasts counts as fast: beats a minute, the piece's middling tempo")
    ap.add_argument("--starts", type=float, default=0.0, help="the share of stretches that begin where the piece does")
    ap.add_argument("--hush", type=float, default=10.0, help="the most seconds of silence before a piece's beginning")
    ap.add_argument("--further", action="store_true", help="filters reaching twice as far back (25 seconds)")
    ap.add_argument("--deep", action="store_true", help="the stack of filters twice over")
    ap.add_argument("--centered", action="store_true", help="a net that hears as far after each look as before it, for music heard whole")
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
    taught, kept = lessons.gathered(args.looks, {"pulse": (4, np.float32)}, held.lists(args.lists), args.limit)
    heard = rooms.Heard(args, args.looks, taught, kept)
    reach = nets.REACH + ((3, 128),) if args.further else nets.REACH
    if args.deep:
        reach = reach + nets.REACH
    net = nets.Follower(OUTS, args.wide, reach, semis=args.semis, early=args.early, centered=args.centered).to(device)
    # (A centered net's answers come `delay` looks late: a stretch is that
    # much longer, and each answer is asked of the look it is centered on.)
    delay = net.delay
    if delay:
        print(f"the net hears {delay / A_SECOND:.1f} s either side of a look", flush=True)
    long = int(args.seconds * A_SECOND) + delay
    # Music in three is rare, and fast music: their pieces may be taught on
    # more often.
    often = []
    for root, pieces in zip(args.looks, taught):
        per = [p.known["pulse"][:, 3] for p in pieces]
        threes = np.array([np.isin(n[n > 0], (3, 6)).mean() > 0.5 if (n > 0).any() else False for n in per])
        print(f"{root}: {threes.sum()} of {len(pieces)} pieces are in three", flush=True)
        weight = np.where(threes, args.threes, 1.0)
        if args.fasts != 1.0:
            bpm = [p.known["pulse"][:, 2] for p in pieces]
            fast = np.array([np.median(b[b > 0]) > args.fast if (b > 0).any() else False for b in bpm])
            print(f"{root}: {fast.sum()} of {len(pieces)} pieces are faster than {args.fast:.0f} beats a minute", flush=True)
            weight = weight * np.where(fast, args.fasts, 1.0)
        often.append(weight)

    def made(rng: np.random.Generator):
        looks, points, tempo, known, imitate = [], [], [], [], []
        for _ in range(args.stretches):
            song = lessons.one_of(taught, rng, args.shares, often)
            piece, bare = heard.through(song, rng)
            imitate.append(bare)
            pace = float(np.exp(rng.uniform(*np.log(args.paces)))) if rng.random() < 0.8 else 1.0
            bright = int(rng.choice([-1, 0, 0, 1]))
            if rng.random() < args.starts:
                # (A drawn room begins with its song: nothing goes before it.)
                way = int(rng.integers(3)) if piece is song else 0
                if way == 0:
                    x, of = lessons.begun(piece, rng, long, pace, 0, bright)
                elif way == 1:
                    x, of = lessons.begun(piece, rng, long, pace, int(rng.uniform(0.0, args.hush) * A_SECOND), bright)
                else:
                    other = lessons.one_of(taught, rng, args.shares, often)
                    ending = int(rng.uniform(2.0, 12.0) * A_SECOND)
                    hush = int(rng.uniform(0.0, 4.0) * A_SECOND) if rng.random() < 0.75 else 0
                    x, of = lessons.begun(piece, rng, long, pace, hush, bright, other, ending)
            else:
                x, of = lessons.cut(piece, rng, long, pace, bright=bright)
            p, t, k = wanted(of["pulse"][: long - delay], pace)
            looks.append(x), points.append(p), tempo.append(t), known.append(k)
        return heard.made(np.stack(looks), imitate, rng), np.stack(points), np.stack(tempo), np.stack(known)

    ready = lessons.Ready(made, args.seed, args.workers)

    def lesson() -> torch.Tensor:
        looks, points, tempo, known = (torch.from_numpy(rows).to(device) for rows in ready())
        return off(net(looks)[:, delay:], points, tempo, known)

    def judge(kept):
        score, said = None, []
        for root, pieces in zip(args.looks, kept):
            found: dict[str, list[float]] = {}
            for piece in pieces:
                looks = piece.looks[: 240 * A_SECOND + delay]
                out = net(torch.from_numpy(looks.copy()).to(device)[None])[0].cpu().numpy()[delay:]
                pulse = piece.known["pulse"][: len(out)]
                for key, value in judged(out, pulse).items():
                    found.setdefault(key, []).append(value)
                # (And of its first ten seconds alone.)
                first = 10 * A_SECOND
                if (start := judged(out[:first], pulse[:first])).get("beat near") is not None:
                    found.setdefault("start", []).append(start["beat near"])
            m = {key: float(np.mean(values)) for key, values in found.items()}
            said.append(
                f"{os.path.basename(root.rstrip('/'))}: the beat within 0.15 of one {100 * m['beat near']:.0f}%, the bar within an eighth "
                f"{100 * m.get('bar near', 0):.0f}%, tempo right {100 * m['tempo']:.0f}% (or half or twice: {100 * m['tempo, any']:.0f}%), "
                f"the beat in the first ten seconds {100 * m.get('start', 0):.0f}%"
            )
            if score is None:
                score = m["beat near"] + m.get("bar near", 0) + m["tempo"]
        return score, "; ".join(said)

    def check():
        score, said = heard.checked(judge, kept, 240 * A_SECOND + delay)
        return score, "kept back, " + said

    lessons.teach(net, lesson, check, args.steps, args.out, args.check, args.check_looks, args.rate)
    ready.done()


if __name__ == "__main__":
    main()
