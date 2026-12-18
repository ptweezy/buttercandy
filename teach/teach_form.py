"""Teaches the form: a net (net.py) that says, of every look, how long ago
the song last went over to another part, how soon it will again, which
kind of part this is (a verse, a chorus...), and a handful of numbers
that are alike for two moments of one kind of part of a song and unlike
for moments of its other parts. It is taught on recordings whose parts
another net marked, one that hears a whole song at once (mark_parts.py;
marks.py writes its marks out beside the looks).

  python teach/teach_form.py --looks ~/buttercandy-teach/looks/music \\
      --out ~/buttercandy-teach/nets/form-1.bin

How long ago is one of `SINCE` half-second steps, or longer ago than
those (or never): a net that follows the music cannot know that a part
has ended until it has heard some of the next, so it is asked where the
change was, each time it looks, and whoever listens to it adds up what it
said of one moment over the seconds after (`turned`). How soon is one of
a few widening spans (within a second, two, four...): that is a guess at
what has not been played yet, from how long parts last and from how the
music builds up to a change.

At each step it is shown a few stretches of each of some songs, so that
there are moments of the same kind of part from elsewhere in a song to
pull together, and of its other parts to push away. Nothing is asked of
a stretch's first half minute, which the net hears as if the music had
begun there; but every song has silence laid before it, and of a stretch
that begins in that silence everything is asked: that is what a song's
beginning sounds like, and how an intro is known.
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
from marks import FAR

# How long ago: so many steps of so many looks each, and one more answer
# for longer ago than that.
SINCE = 16
STEP = A_SECOND // 2
# How soon: within so many seconds, each span from the one before it, and
# one more answer for later than the last (or never).
UNTIL = (1.0, 2.0, 4.0, 8.0, 16.0)
# The kinds of part (marks.py: none, then seven), and how many numbers
# say which part of its song a moment is like.
KINDS = 8
LIKE = 12
AGO, SOON, KIND = SINCE + 1, SINCE + 1 + len(UNTIL) + 1, SINCE + 1 + len(UNTIL) + 1 + KINDS
OUTS = KIND + LIKE
# Nothing is asked of a stretch's first seconds: the net has heard too
# little of what came before them. And how much silence is laid before
# each piece.
WARM = 30 * A_SECOND
LEAD = 20 * A_SECOND
# A change found counts as the one marked if it is within so many seconds
# of it; and changes are told no nearer each other than so many.
NEAR = 3.0
APART = 6.0


def numbered(form: np.ndarray) -> np.ndarray:
    """The form of a piece (marks.py) with two more numbers to a look:
    which of the piece's parts it is in, counted from its beginning, and
    which look of the piece it is."""
    since = form[:, 1]
    part = np.cumsum(np.concatenate([[False], since[1:] < since[:-1] - 1e-3]))
    return np.concatenate([form, part[:, None].astype(np.float32), np.arange(len(form), dtype=np.float32)[:, None]], 1)


def led(piece: lessons.Piece) -> None:
    """Lay `LEAD` looks of silence before a piece, of which nothing is
    known but that they come before its first look."""
    form = numbered(piece.known["form"])
    before = np.zeros((LEAD, form.shape[1]), np.float32)
    before[:, 1:3] = FAR
    before[:, 4] = -1.0
    piece.known["form"] = np.concatenate([before, form])
    piece.looks = np.concatenate([np.zeros((LEAD, piece.looks.shape[1]), np.float32), piece.looks])


def wanted(form: np.ndarray, pace: float):
    """What the net should answer at each look: which step ago, which span
    until, which kind; which part of the piece the look is in; and
    whether any of it is known there. (Nothing of a stretch's first looks,
    unless it begins in the silence before its piece.)"""
    kind = form[:, 0].astype(np.int64)
    since, until = form[:, 1] / pace, form[:, 2] / pace
    ago = np.where(since * A_SECOND < SINCE * STEP, since * A_SECOND // STEP, SINCE).astype(np.int64)
    soon = np.searchsorted(np.array(UNTIL), until, side="right").astype(np.int64)
    known = kind > 0
    if form[0, 4] >= 0:
        known[:WARM] = False
    return ago, soon, kind, form[:, 3].astype(np.int64), known


def pulled(made: torch.Tensor, kind: torch.Tensor, part: torch.Tensor, song: torch.Tensor, warmth: float) -> torch.Tensor:
    """How far what was made of some moments is from where it should be:
    each toward the moments of its song's other parts of the same kind,
    away from those of another kind. (Its own part's moments are neither:
    that a moment is like the one before it teaches nothing.)"""
    made = torch.nn.functional.normalize(made, dim=-1)
    alike = made @ made.T / warmth
    same_song = song[:, None] == song[None, :]
    same_kind = kind[:, None] == kind[None, :]
    same_part = same_song & (part[:, None] == part[None, :])
    toward = same_song & same_kind & ~same_part
    weighed = same_song & ~same_part
    alike = alike.masked_fill(~weighed, float("-inf"))
    has = toward.any(1) & (weighed & ~same_kind).any(1)
    if not has.any():
        return made.sum() * 0.0
    log = alike[has] - torch.logsumexp(alike[has], 1, keepdim=True)
    toward = toward[has]
    return -(log.masked_fill(~toward, 0.0).sum(1) / toward.sum(1)).mean()


def off(out: torch.Tensor, ago, soon, kind, part, known, song, warmth: float, every: int) -> torch.Tensor:
    """How far the answers are from what was wanted, where that is known."""
    ce = torch.nn.functional.cross_entropy
    o = out[known]
    away = (
        ce(o[:, :AGO], ago[known], label_smoothing=0.05)
        + 0.5 * ce(o[:, AGO:SOON], soon[known], label_smoothing=0.05)
        + 0.5 * ce(o[:, SOON:KIND], kind[known], label_smoothing=0.1)
    )
    # (A moment every so often says which part it is like.)
    some = torch.zeros_like(known)
    some[:, int(torch.randint(every, (1,))) :: every] = True
    some &= known
    return away + pulled(out[some][:, KIND:], kind[some], part[some], song[:, None].expand_as(kind)[some], warmth)


def turned(ago: np.ndarray, over: int) -> np.ndarray:
    """From how likely the net held each step ago to be, look by look
    (`ago`: [looks, SINCE + 1]): how likely a change of part was at each
    look, as the looks of the `over` after it had it on average."""
    out = np.zeros(len(ago))
    for later in range(min(over, SINCE * STEP)):
        out[: len(ago) - later] += ago[later:, later // STEP]
    return out / over


def crests(curve: np.ndarray, least: float, apart: int) -> list[int]:
    """Where `curve` is at its highest, and at least `least`: the highest
    first, and then no other within `apart` of one taken."""
    taken: list[int] = []
    for at in np.argsort(-curve):
        if curve[at] < least:
            break
        if all(abs(at - t) >= apart for t in taken):
            taken.append(int(at))
    return sorted(taken)


def found(told: list[int], there: list[int], near: int) -> tuple[int, int, int]:
    """How many of the changes `there` were `told` (each told one counts
    once), how many were told, and how many there are."""
    used = [False] * len(told)
    hits = 0
    for at in there:
        for i, t in enumerate(told):
            if not used[i] and abs(t - at) <= near:
                used[i] = True
                hits += 1
                break
    return hits, len(told), len(there)


def often(a: np.ndarray, b: np.ndarray) -> float:
    """How often one of `a` is above one of `b`."""
    order = np.argsort(np.concatenate([a, b]), kind="stable")
    rank = np.empty(len(order))
    rank[order] = np.arange(1, len(order) + 1)
    return float((rank[: len(a)].sum() - len(a) * (len(a) + 1) / 2) / (len(a) * len(b)))


def softmax(x: np.ndarray) -> np.ndarray:
    x = np.exp(x - x.max(-1, keepdims=True))
    return x / x.sum(-1, keepdims=True)


def judged(out: np.ndarray, form: np.ndarray, least: float = 0.2) -> dict:
    """Of one piece: its changes of part found and told (hearing eight
    seconds on, and three), how often the kind is right and the span
    until the next change, and how often two moments of one kind (of
    different parts) are more alike than two of different kinds."""
    ago, soon, kind, part, known = wanted(form, 1.0)
    known = kind > 0
    if known.sum() < 30 * A_SECOND:
        return {}
    there = [int(i) for i in np.nonzero((part[1:] != part[:-1]) & known[1:] & known[:-1])[0] + 1]
    likely = softmax(out[:, :AGO])
    scores = {}
    for name, over in (("far", SINCE * STEP), ("near", 3 * A_SECOND)):
        told = crests(turned(likely, over), least * over / (SINCE * STEP), int(APART * A_SECOND))
        scores[name] = found(told, there, int(NEAR * A_SECOND))
    scores["kind"] = float((out[known, SOON:KIND].argmax(1) == kind[known]).mean())
    scores["soon"] = float((out[known, AGO:SOON].argmax(1) == soon[known]).mean())
    some = np.nonzero(known)[0][::A_SECOND]
    made = out[some, KIND:]
    made = made / (np.linalg.norm(made, axis=1, keepdims=True) + 1e-9)
    alike = made @ made.T
    apart = part[some][:, None] != part[some][None, :]
    same = kind[some][:, None] == kind[some][None, :]
    if (apart & same).any() and (~same).any():
        scores["like"] = often(alike[apart & same], alike[~same])
    return scores


def said(pieces: list[lessons.Piece], outs: list[np.ndarray], least: float = 0.2) -> tuple[float, str]:
    """A score of some pieces, and what to say of them."""
    all_of: dict[str, list] = {}
    for piece, out in zip(pieces, outs):
        for key, value in judged(out, piece.known["form"], least).items():
            all_of.setdefault(key, []).append(value)
    f = {}
    for name in ("far", "near"):
        hits, told, there = (sum(s[i] for s in all_of[name]) for i in range(3))
        f[name] = (hits / max(there, 1), hits / max(told, 1), 2 * hits / max(told + there, 1))
    kind, soon, like = (float(np.mean(all_of[key])) for key in ("kind", "soon", "like"))
    words = (
        f"changes of part found hearing 8 s on {100 * f['far'][0]:.0f}%, of those told {100 * f['far'][1]:.0f}% are (F {100 * f['far'][2]:.1f}); "
        f"hearing 3 s on {100 * f['near'][0]:.0f}%, {100 * f['near'][1]:.0f}% (F {100 * f['near'][2]:.1f}); the kind right {100 * kind:.0f}%, "
        f"how soon the next {100 * soon:.0f}%, a part more like its kind than another {100 * like:.0f}%"
    )
    return f["far"][2] + f["near"][2] + 0.5 * kind + like, words


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files with .form beside them")
    ap.add_argument("--rate", type=float, default=2e-3)
    ap.add_argument("--semis", action="store_true", help="show the net the single notes too")
    ap.add_argument("--further", action="store_true", help="filters reaching twice as far back (25 seconds)")
    ap.add_argument("--deep", action="store_true", help="the stack of filters twice over")
    ap.add_argument("--out", required=True)
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    ap.add_argument("--steps", type=int, default=6000)
    ap.add_argument("--songs", type=int, default=10, help="songs to a step")
    ap.add_argument("--each", type=int, default=4, help="stretches of each")
    ap.add_argument("--seconds", type=float, default=90.0)
    ap.add_argument("--wide", type=int, default=96)
    ap.add_argument("--warmth", type=float, default=0.1)
    ap.add_argument("--decay", type=float, default=1e-3, help="weight decay")
    ap.add_argument("--forget", type=float, default=0.1, help="the share of what a filter made that is dropped while taught")
    ap.add_argument("--average", type=float, default=0.0, help="check and keep the weights averaged over the steps (0.999, say)")
    ap.add_argument("--check", type=int, default=500)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3, help="threads that make lessons ready")
    held.asks(ap)
    rooms.asks(ap)
    args = ap.parse_args()

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.manual_seed(args.seed)
    taught, kept = lessons.gathered(args.looks, {"form": (3, np.float32)}, held.lists(args.lists), args.limit)
    heard = rooms.Heard(args, args.looks, taught, kept)
    for piece in [p for pieces in taught + kept for p in pieces]:
        led(piece)
    # (A drawn room begins with its song: nothing is laid before it.)
    for piece in heard.drawn.values():
        piece.known["form"] = numbered(piece.known["form"])
    reach = nets.REACH + ((3, 128),) if args.further else nets.REACH
    if args.deep:
        reach = reach + nets.REACH
    net = nets.Follower(OUTS, args.wide, reach, semis=args.semis).to(device)
    net.forget.p = args.forget
    long = int(args.seconds * A_SECOND)

    def made(rng: np.random.Generator):
        looks, rows, song, imitate = [], [], [], []
        for n in range(args.songs):
            # (Each song a little altered, all its stretches alike, and heard
            # in one room: its parts are to be told by what is played.)
            piece, bare = heard.through(lessons.one_of(taught, rng, None), rng)
            imitate += [bare] * args.each
            pace = float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0
            up = int(rng.integers(-3, 4)) if rng.random() < 0.5 else 0
            bright = int(rng.choice([-1, 0, 0, 1]))
            for _ in range(args.each):
                x, of = lessons.cut(piece, rng, long, pace, up, bright)
                looks.append(x), rows.append(wanted(of["form"], pace)), song.append(n)
        song = np.array(song)
        return (heard.made(np.stack(looks), imitate, rng, song), *(np.stack([row[i] for row in rows]) for i in range(5)), song)

    ready = lessons.Ready(made, args.seed, args.workers)

    def lesson() -> torch.Tensor:
        looks, ago, soon, kind, part, known, song = (torch.from_numpy(rows).to(device) for rows in ready())
        return off(net(looks), ago, soon, kind, part, known, song, args.warmth, A_SECOND)

    def judge(kept):
        score, words = None, []
        for root, pieces in zip(args.looks, kept):
            outs = [net(torch.from_numpy(piece.looks.copy()).to(device)[None])[0].cpu().numpy() for piece in pieces]
            s, w = said(pieces, outs)
            words.append(f"{os.path.basename(root.rstrip('/'))}: {w}")
            if score is None:
                score = s
        return score, "; ".join(words)

    def check():
        score, words = heard.checked(judge, kept)
        return score, "kept back, " + words

    lessons.teach(net, lesson, check, args.steps, args.out, args.check, args.check_looks, args.rate, args.decay, args.average)
    ready.done()


if __name__ == "__main__":
    main()
