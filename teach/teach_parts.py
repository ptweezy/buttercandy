"""Teaches the parts of a song heard whole: a net (net.py, `centered`) that
hears a song as far after each look as before it, and says of every look
whether the song goes over to another part there, which kind of part it
is in (a verse, a chorus...), and a handful of numbers that are alike for
two moments of one kind of part of a song and unlike for moments of its
other parts. It is taught on the same marks as the form that follows the
music as it plays (teach_form.py), and the app runs it over a music file,
which it hears through ahead of its playing (src/audio/parts.rs).

  python teach/teach_parts.py --looks ~/buttercandy-teach/looks/music \\
      --wide 128 --further --deep --semis --steps 10000 --check 500 \\
      --average 0.999 --out ~/buttercandy-teach/nets/parts.bin

Where the song goes over to another part is asked as a bump: one at the
change, falling away to nothing a second or so either side of it, so that
a net that is a look or two out is not told it is wrong. Whoever listens
to it takes the crests of the bump that stand high enough, and no two too
near each other (`crests`).

Every song has silence laid before it and after it: that is what a
song's beginning and its end sound like, and how an intro and an ending
are known. Nothing is asked of the looks of a stretch whose past the net
has not heard all of (unless the stretch begins in the silence before its
song), nor of those whose future it has not.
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
from looks import A_SECOND
from marks import FAR
from teach_form import KINDS, LIKE, crests, found, led, often, pulled, softmax

# The answers: whether a change of part is here, which kind of part this
# is, and the numbers that say which part of its song a moment is like.
CHANGE, KIND = 1, 1 + KINDS
OUTS = KIND + LIKE
# How far either side of a change the bump reaches: it is at half its
# height this many looks off.
WIDE = 12
# A change found counts as the one marked if it is within so many seconds
# of it; and changes are told no nearer each other than so many.
NEAR = 3.0
APART = 6.0


def tailed(piece: lessons.Piece, looks: int) -> None:
    """Lay `looks` of silence after a piece, of which nothing is known (it
    is no part of the song, and the music ending is no change of part)."""
    form = piece.known["form"]
    after = np.zeros((looks, form.shape[1]), np.float32)
    after[:, 1:3] = FAR
    after[:, 3:] = -1.0
    piece.known["form"] = np.concatenate([form, after])
    piece.looks = np.concatenate([piece.looks, np.zeros((looks, piece.looks.shape[1]), np.float32)])


def wanted(form: np.ndarray, pace: float, warm: int):
    """What the net should answer of each look: how much of a bump of
    change there is, and which kind of part; which part of the piece the
    look is in; and whether each is asked there. (Of a stretch's first
    `warm` looks, nothing, unless it begins in the silence before its
    piece; and nothing of a look of which nothing is known at all.)"""
    kind = form[:, 0].astype(np.int64)
    near = np.minimum(form[:, 1], form[:, 2]) / pace * A_SECOND
    bump = np.exp(-np.log(2.0) * (near / WIDE) ** 2).astype(np.float32)
    asked = ~np.all(form[:, :3] == 0.0, 1)
    if form[0, 4] >= 0:
        asked[:warm] = False
    return bump, kind, form[:, 3].astype(np.int64), asked, asked & (kind > 0)


def off(out: torch.Tensor, bump, kind, part, asked, known, song, warmth: float, every: int) -> torch.Tensor:
    """How far the answers are from what was wanted, where that is asked."""
    away = 2.0 * torch.nn.functional.binary_cross_entropy_with_logits(out[..., 0][asked], bump[asked])
    away = away + torch.nn.functional.cross_entropy(out[known][:, CHANGE:KIND], kind[known], label_smoothing=0.1)
    # (A moment every so often says which part it is like.)
    some = torch.zeros_like(known)
    some[:, int(torch.randint(every, (1,))) :: every] = True
    some &= known
    return away + pulled(out[some][:, KIND:], kind[some], part[some], song[:, None].expand_as(kind)[some], warmth)


def heard(net: nets.Follower, looks: np.ndarray, device: str) -> np.ndarray:
    """What the net answers of each of `looks` (a whole piece, silence laid
    after it already): [looks, OUTS], the last `delay` of them unanswered
    (zeros)."""
    with torch.no_grad():
        out = net(torch.from_numpy(looks.copy()).to(device)[None])[0].cpu().numpy()
    return np.concatenate([out[net.delay :], np.zeros((net.delay, out.shape[1]), out.dtype)])


def stretches(changes: list[int], looks: int) -> list[tuple[int, int]]:
    """The stretches between `changes`, from the first look to the last."""
    ends = [0] + list(changes) + [looks]
    return [(a, b) for a, b in zip(ends, ends[1:]) if b > a]


def kinds_of(out: np.ndarray, changes: list[int]) -> np.ndarray:
    """The kind of part of each look, as the stretch it is in has it on
    average."""
    kind = np.zeros(len(out), np.int64)
    likely = softmax(out[:, CHANGE:KIND])
    for a, b in stretches(changes, len(out)):
        kind[a:b] = likely[a:b, 1:].mean(0).argmax() + 1
    return kind


def judged(out: np.ndarray, form: np.ndarray, least: float) -> dict:
    """Of one piece: its changes of part found and told, how often the
    kind is right (look by look, and as each stretch between the changes
    told has it), and how often two moments of one kind (of different
    parts) are more alike than two of different kinds."""
    kind, part = form[:, 0].astype(np.int64), form[:, 3].astype(np.int64)
    known = kind > 0
    if known.sum() < 30 * A_SECOND:
        return {}
    there = [int(i) for i in np.nonzero((part[1:] != part[:-1]) & known[1:] & known[:-1])[0] + 1]
    bump = 1.0 / (1.0 + np.exp(-out[:, 0]))
    told = crests(np.where(known, bump, 0.0), least, int(APART * A_SECOND))
    scores = {"found": found(told, there, int(NEAR * A_SECOND))}
    scores["kind"] = float((out[known, CHANGE:KIND].argmax(1) == kind[known]).mean())
    scores["kinds"] = float((kinds_of(out, told)[known] == kind[known]).mean())
    some = np.nonzero(known)[0][::A_SECOND]
    made = out[some, KIND:]
    made = made / (np.linalg.norm(made, axis=1, keepdims=True) + 1e-9)
    alike = made @ made.T
    apart = part[some][:, None] != part[some][None, :]
    same = kind[some][:, None] == kind[some][None, :]
    if (apart & same).any() and (~same).any():
        scores["like"] = often(alike[apart & same], alike[~same])
    return scores


def said(pieces: list[lessons.Piece], outs: list[np.ndarray], least: float = 0.4) -> tuple[float, str]:
    """A score of some pieces, and what to say of them."""
    all_of: dict[str, list] = {}
    for piece, out in zip(pieces, outs):
        for key, value in judged(out, piece.known["form"], least).items():
            all_of.setdefault(key, []).append(value)
    hits, told, there = (sum(s[i] for s in all_of["found"]) for i in range(3))
    r, p = hits / max(there, 1), hits / max(told, 1)
    f = 2 * hits / max(told + there, 1)
    kind, kinds, like = (float(np.mean(all_of[key])) for key in ("kind", "kinds", "like"))
    words = (
        f"changes of part found {100 * r:.0f}%, of those told {100 * p:.0f}% are (F {100 * f:.1f}); "
        f"the kind right {100 * kind:.0f}% look by look, {100 * kinds:.0f}% as its stretch has it; "
        f"a part more like its kind than another {100 * like:.0f}%"
    )
    return f + 0.5 * kinds + like, words


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files with .form beside them")
    ap.add_argument("--rate", type=float, default=2e-3)
    ap.add_argument("--semis", action="store_true", help="show the net the single notes too")
    ap.add_argument("--further", action="store_true", help="one more filter, reaching twice as far: 12.8 s either side of a look (19.1 s with --deep)")
    ap.add_argument("--deep", action="store_true", help="the stack of filters twice over")
    ap.add_argument("--out", required=True)
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    ap.add_argument("--steps", type=int, default=10000)
    ap.add_argument("--songs", type=int, default=10, help="songs to a step")
    ap.add_argument("--each", type=int, default=4, help="stretches of each")
    ap.add_argument("--seconds", type=float, default=90.0, help="how much of each stretch is asked")
    ap.add_argument("--wide", type=int, default=128)
    ap.add_argument("--warmth", type=float, default=0.1)
    ap.add_argument("--decay", type=float, default=1e-3, help="weight decay")
    ap.add_argument("--forget", type=float, default=0.1, help="the share of what a filter made that is dropped while taught")
    ap.add_argument("--average", type=float, default=0.999, help="check and keep the weights averaged over the steps")
    ap.add_argument("--check", type=int, default=500)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3, help="threads that make lessons ready")
    held.asks(ap)
    args = ap.parse_args()

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.manual_seed(args.seed)
    reach = nets.REACH + ((3, 128),) if args.further else nets.REACH
    if args.deep:
        reach = reach + nets.REACH
    net = nets.Follower(OUTS, args.wide, reach, semis=args.semis, centered=True).to(device)
    net.forget.p = args.forget
    delay = net.delay
    print(f"the net hears {delay / A_SECOND:.1f} s either side of a look", flush=True)
    taught, kept = lessons.gathered(args.looks, {"form": (3, np.float32)}, held.lists(args.lists), args.limit)
    for piece in [p for pieces in taught + kept for p in pieces]:
        led(piece)
        tailed(piece, delay)
    long = int(args.seconds * A_SECOND) + delay

    def made(rng: np.random.Generator):
        looks, rows, song = [], [], []
        for n in range(args.songs):
            piece = lessons.one_of(taught, rng, None)
            # (Each song a little altered, all its stretches alike.)
            pace = float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0
            up = int(rng.integers(-3, 4)) if rng.random() < 0.5 else 0
            bright = int(rng.choice([-1, 0, 0, 1]))
            for _ in range(args.each):
                x, of = lessons.cut(piece, rng, long, pace, up, bright)
                looks.append(x), rows.append(wanted(of["form"][: long - delay], pace, delay)), song.append(n)
        return (np.stack(looks), *(np.stack([row[i] for row in rows]) for i in range(5)), np.array(song))

    ready = lessons.Ready(made, args.seed, args.workers)

    def lesson() -> torch.Tensor:
        looks, bump, kind, part, asked, known, song = (torch.from_numpy(rows).to(device) for rows in ready())
        return off(net(looks)[:, delay:], bump, kind, part, asked, known, song, args.warmth, A_SECOND)

    def check():
        score, words = None, []
        for root, pieces in zip(args.looks, kept):
            outs = [heard(net, piece.looks, device) for piece in pieces]
            s, w = said(pieces, outs)
            words.append(f"{os.path.basename(root.rstrip('/'))}: {w}")
            if score is None:
                score = s
        return score, "kept back, " + "; ".join(words)

    lessons.teach(net, lesson, check, args.steps, args.out, args.check, args.check_looks, args.rate, args.decay, args.average)
    ready.done()


if __name__ == "__main__":
    main()
