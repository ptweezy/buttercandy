"""Teaches who is playing: a net (net.py) that says, of every look, which
of twenty instruments are heard, the singing voice among them. It is
taught on three things at once:

  OpenMIC-2018's clips of real recordings, each marked by people for a few
  of the instruments (openmic.py),
  Slakh's pieces, of which it is known look by look which kinds of
  instrument are playing (slakh.py), though not which of a kind,
  and whole songs that a separating net has taken apart into the voice,
  the drums, the bass and the rest (mark_stems.py, marks.py): where the
  voice's part is loud against the whole, somebody sings.

  python -I teach/teach_who.py --openmic ~/buttercandy-teach/openmic/openmic-2018 \\
      --clips ~/buttercandy-teach/looks/openmic --looks ~/buttercandy-teach/looks/slakh \\
      --songs ~/buttercandy-teach/looks/music --out ~/buttercandy-teach/nets/who-1.bin

A clip is marked as a whole, so what the net says of its looks is summed
up for the clip (the surer looks counting for more), and that is held to
the mark. Half the clips are heard two at once: whatever is in either is
in both together. The other half are heard over a stretch of a Slakh
piece, as loud as the clip or thereabouts: a voice has to be heard in the
middle of a band, which is where voices are. Of a Slakh piece, the chance that any instrument of a
kind is heard is held to whether that kind is playing; nobody sings in
Slakh. Of a song taken apart, the voice, the drums and the bass are held
to their parts' levels, look by look, where those are clear. The net is
chosen by the clips and songs kept back, and judged on the set's test
half.

No clip teaches, or chooses, that is cut from a song on the lists (held.py).
With `--open`, only those do whose license allows commercial use and works
made from them: about one in twelve.
"""

from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import argparse

import numpy as np
import torch

import held
import lessons
import looks as looks_of
import net as nets
import openmic
import rooms
from looks import A_SECOND, BANDS, CLASSES, HITS, SEMIS, WIDTH
from teach_same import often

softplus = torch.nn.functional.softplus
# This net's reach: a little over six seconds (a clip is ten).
REACH = nets.REACH[:6]
HEARD = 127
CLIP = 10 * A_SECOND
KINDS = [[openmic.CLASSES.index(name) for name in kind] for kind in openmic.KINDS]


def read_clips(root: str, clips: list[openmic.Clip]) -> np.ndarray:
    """The looks of each clip, [clips, CLIP, WIDTH] (a short one followed
    by silence)."""
    out = np.zeros((len(clips), CLIP, WIDTH), np.float32)
    for i, clip in enumerate(clips):
        looks = looks_of.read(os.path.join(root, clip.key[:3], clip.key + ".ogg.looks"))[:CLIP]
        out[i, : len(looks)] = looks
    return out


def together(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """Two clips heard at once: powers add."""
    out = a.copy()
    out[..., :BANDS] = a[..., :BANDS] + b[..., :BANDS]
    out[..., CLASSES:HITS] = np.sqrt(a[..., CLASSES:HITS] ** 2 + b[..., CLASSES:HITS] ** 2)
    out[..., SEMIS:] = np.sqrt(a[..., SEMIS:] ** 2 + b[..., SEMIS:] ** 2)
    return out


def louder(looks: np.ndarray, gain: float) -> None:
    """A clip `gain` times as loud, as power."""
    looks[:, :BANDS] *= gain
    looks[:, CLASSES:HITS] *= np.sqrt(gain)
    looks[:, SEMIS:] *= np.sqrt(gain)


def of_clip(out: torch.Tensor) -> torch.Tensor:
    """What the net says of a whole clip, [clips, classes] (0..1): of the
    looks it has heard enough before, the surer the more."""
    p = torch.sigmoid(out[:, HEARD:])
    return (p * p).sum(1) / p.sum(1).clamp(min=1e-6)


def off_clips(out: torch.Tensor, marks: torch.Tensor) -> torch.Tensor:
    p = of_clip(out).clamp(1e-5, 1 - 1e-5)
    known = marks >= 0
    wrong = -torch.where(marks == 1, torch.log(p), torch.log1p(-p))
    return (wrong * known).sum() / known.sum().clamp(min=1)


def off_kinds(out: torch.Tensor, who: torch.Tensor) -> torch.Tensor:
    """Against Slakh: for each kind, that none of its instruments is heard
    is as likely as all of them not being heard together."""
    out, who = out[:, HEARD:], who[:, HEARD:].float()
    wrong = softplus(out[..., openmic.VOICE]).mean()
    for k, kind in enumerate(KINDS):
        none = -softplus(out[..., kind]).sum(-1).clamp(min=1e-6)
        wrong = wrong - (who[..., k] * torch.log(-torch.expm1(none)) + (1 - who[..., k]) * none).mean()
    return wrong / (len(KINDS) + 1)


# Of a song taken apart (marks.py's .parts: the level in dB of the drums,
# the bass, the rest, the voice and the whole): which parts are told of,
# and how far under the whole a part is heard, and is not.
PARTS = ((0, KINDS[0]), (1, KINDS[1]), (3, [openmic.VOICE]))
HEARD_FROM, UNHEARD_UNDER = -15.0, -30.0


def heard_of(parts: np.ndarray) -> np.ndarray:
    """Of each look of a song taken apart, whether the drums, the bass
    and the voice are heard: 1 where the part is loud against the whole
    within half a second, 0 where it is far under it for a second either
    side (or all is silent), -1 where it is neither, or nothing is known."""
    whole = parts[:, 4]
    unknown = (parts == 0).all(1)
    out = np.full((len(parts), len(PARTS)), -1, np.int8)
    for k, (part, _) in enumerate(PARTS):
        under = parts[:, part] - whole
        loud = (under > HEARD_FROM) & (whole > -60.0) & ~unknown
        soft = ((under < UNHEARD_UNDER) | (whole < -70.0)) & ~unknown
        near = np.convolve(loud, np.ones(A_SECOND + 1), "same") > 0
        far = np.convolve(~soft, np.ones(2 * A_SECOND + 1), "same") == 0
        out[far, k] = 0
        out[near, k] = 1
    return out


def said_of_parts(out: torch.Tensor) -> torch.Tensor:
    """How likely each of the parts is heard at each look, [.., looks,
    parts] (a kind is heard if any of its instruments is)."""
    return torch.stack([-torch.expm1(-softplus(out[..., kind]).sum(-1)) for _, kind in PARTS], -1)


def off_parts(out: torch.Tensor, heard: torch.Tensor) -> torch.Tensor:
    """Against songs taken apart, where it is known."""
    p = said_of_parts(out[:, HEARD:]).clamp(1e-5, 1 - 1e-5)
    heard = heard[:, HEARD:]
    wrong = -torch.where(heard == 1, torch.log(p), torch.log1p(-p))
    known = heard >= 0
    return (wrong * known).sum() / known.sum().clamp(min=1)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--openmic", required=True, help="the set, unpacked")
    ap.add_argument("--clips", required=True, help="its clips' looks")
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files with .who beside them")
    ap.add_argument("--songs", nargs="*", default=[], help="folders of .looks files with .parts beside them")
    ap.add_argument("--of-songs", type=int, default=32)
    ap.add_argument("--rate", type=float, default=2e-3)
    ap.add_argument("--deep", action="store_true", help="the stack of filters twice over")
    ap.add_argument("--semis", action="store_true", help="show the net the single notes too")
    ap.add_argument("--out", required=True)
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    ap.add_argument("--steps", type=int, default=4000)
    ap.add_argument("--stretches", type=int, default=32)
    ap.add_argument("--of-clips", type=int, default=64)
    ap.add_argument("--wide", type=int, default=64)
    ap.add_argument("--check", type=int, default=500)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--open", action="store_true", help="only clips whose license allows commercial use and works made from them")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3, help="threads that make lessons ready")
    held.asks(ap)
    rooms.asks(ap)
    args = ap.parse_args()

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.manual_seed(args.seed)
    lists = held.lists(args.lists)
    all_clips = openmic.clips(os.path.expanduser(args.openmic))
    # (The clips are cut from the archive's songs, and those on the lists teach
    # nothing in pieces either.)
    others = [c for c in all_clips if not c.test]
    listed = {c.key for c in others if c.song in lists.unfit | held.TALK}
    shut = {c.key for c in others if args.open and not c.open} - listed
    print(f"of {len(others)} clips outside the test half, {len(listed)} are left out for the song they are cut from and {len(shut)} for their license", flush=True)
    all_clips = [c for c in all_clips if c.key not in listed | shut]
    judged_by = {c.song for c in all_clips if c.test}
    for same in lists.copies["fma"]:
        if judged_by & (numbers := {name[:6] for name in same}):
            judged_by |= numbers
    if args.limit:
        all_clips = all_clips[:: max(1, len(all_clips) // (50 * args.limit))]
    # Taught on: the clips outside the set's test half, but for every
    # tenth. Chosen by: those. Judged at the end: the test half.
    groups = [
        [c for c in all_clips if not c.test and not c.kept],
        [c for c in all_clips if c.kept],
        [c for c in all_clips if c.test],
    ]
    taught, chosen, tested = ((read_clips(os.path.expanduser(args.clips), g), np.stack([c.marks for c in g])) for g in groups)
    print(f"clips: {len(taught[0])} to teach on, {len(chosen[0])} to choose by, {len(tested[0])} to judge by", flush=True)
    of_slakh = lessons.gathered(args.looks, {"who": (7, np.uint8)}, lists, args.limit)
    of_songs = lessons.gathered(args.songs, {"parts": (5, np.float32)}, lists, args.limit)
    heard = rooms.Heard(args, [*args.looks, *args.songs], of_slakh[0] + of_songs[0], of_slakh[1] + of_songs[1])
    pieces, kept, songs, songs_kept = ([p for of in side for p in of] for side in (*of_slakh, *of_songs))
    # (Nor is the net taught on, or chosen by, a song that a clip it is judged
    # by is cut from, or the same recording under another name.)
    cut_from = lambda p: (its := held.ARCHIVE.fullmatch(p.name[: -len(".looks")])) and its[1] in judged_by
    some = len(songs) + len(songs_kept)
    songs, songs_kept = ([p for p in of if not cut_from(p)] for of in (songs, songs_kept))
    print(f"{len(pieces)} pieces to teach on, {len(kept)} kept back", flush=True)
    print(f"{len(songs)} songs taken apart to teach on, {len(songs_kept)} kept back; {some - len(songs) - len(songs_kept)} left out that clips to judge by are cut from", flush=True)
    net = nets.Follower(len(openmic.CLASSES), args.wide, REACH + REACH if args.deep else REACH, semis=args.semis).to(device)
    to = lambda rows: torch.from_numpy(np.asarray(rows)).to(device)

    def made(rng: np.random.Generator):
        i = rng.integers(len(taught[0]), size=args.of_clips)
        x, marks = taught[0][i], taught[1][i].copy()
        for n in range(0, args.of_clips, 2):
            j = int(rng.integers(len(taught[0])))
            gain = 10.0 ** rng.uniform(-0.6, 0.6)
            other = taught[0][j].copy()
            louder(other, gain)
            x[n] = together(x[n], other)
            theirs = taught[1][j]
            marks[n] = np.where((marks[n] == 1) | (theirs == 1), 1, np.where((marks[n] == 0) & (theirs == 0), 0, -1))
        for n in range(1, args.of_clips, 2):
            piece = pieces[int(rng.integers(len(pieces)))]
            under, of = lessons.cut(piece, rng, CLIP, 1.0, int(rng.integers(-3, 4)))
            ours, theirs = x[n][:, :BANDS].mean(), under[:, :BANDS].mean()
            if theirs <= 0:
                continue
            gain = ours / theirs * 10.0 ** rng.uniform(-0.6, 0.6)
            louder(under, gain)
            x[n] = together(x[n], under)
            # (An instrument marked as not heard may now be: the band's.)
            for k, kind in enumerate(KINDS):
                if of["who"][:, k].any():
                    marks[n, kind] = np.where(marks[n, kind] == 0, -1, marks[n, kind])
        # (What is heard together is heard in one room.)
        x = heard.made(x, rng.random(len(x)) < args.rooms if args.rooms else [], rng)
        looks, who, imitate = [], [], []
        for _ in range(args.stretches):
            piece, bare = heard.through(pieces[int(rng.integers(len(pieces)))], rng)
            imitate.append(bare)
            pace = float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0
            a, of = lessons.cut(piece, rng, 20 * A_SECOND, pace, int(rng.integers(-3, 4)), int(rng.choice([-1, 0, 0, 1])))
            looks.append(a), who.append(of["who"])
        out = [x, marks, heard.made(np.stack(looks), imitate, rng), np.stack(who)]
        if songs:
            looks, parts_heard, imitate = [], [], []
            for _ in range(args.of_songs):
                piece, bare = heard.through(songs[int(rng.integers(len(songs)))], rng)
                imitate.append(bare)
                pace = float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0
                a, of = lessons.cut(piece, rng, 20 * A_SECOND, pace, int(rng.integers(-3, 4)), int(rng.choice([-1, 0, 0, 1])))
                looks.append(a), parts_heard.append(heard_of(of["parts"]))
            out += [heard.made(np.stack(looks), imitate, rng), np.stack(parts_heard)]
        return out

    ready = lessons.Ready(made, args.seed, args.workers)

    def lesson() -> torch.Tensor:
        x, marks, looks, who, *of = (to(rows) for rows in ready())
        off = off_clips(net(x), marks) + off_kinds(net(looks), who)
        return off + off_parts(net(of[0]), of[1]) if of else off

    def said_of(clips: tuple[np.ndarray, np.ndarray]) -> np.ndarray:
        return np.concatenate([of_clip(net(to(clips[0][k : k + 512]))).cpu().numpy() for k in range(0, len(clips[0]), 512)])

    def apart(clips: tuple[np.ndarray, np.ndarray]) -> np.ndarray:
        """Of each instrument: how often a clip with it is said to have it
        more surely than a clip without (a half is a guess)."""
        said = said_of(clips)
        out = np.full(len(openmic.CLASSES), np.nan)
        for c in range(len(out)):
            yes, no = said[clips[1][:, c] == 1, c], said[clips[1][:, c] == 0, c]
            if len(yes) and len(no):
                out[c] = often(yes, no)
        return out

    def kinds(kept: list[lessons.Piece]) -> np.ndarray:
        """On Slakh's pieces kept back: how often each kind is told where
        it plays, and where it does not."""
        hit = np.zeros((2, len(KINDS)))
        of = np.zeros((2, len(KINDS)))
        for piece in kept:
            out = net(to(piece.looks[: 120 * A_SECOND].copy())[None])[0, HEARD:]
            who = piece.known["who"][HEARD : 120 * A_SECOND]
            for k, kind in enumerate(KINDS):
                told = (1 - torch.exp(-softplus(out[:, kind]).sum(-1)) > 0.5).cpu().numpy()
                for plays in (0, 1):
                    hit[plays, k] += told[who[:, k] == plays].sum()
                    of[plays, k] += (who[:, k] == plays).sum()
        return hit / np.maximum(of, 1)

    def parts(songs_kept: list[lessons.Piece]) -> np.ndarray:
        """On the songs kept back: how often a look where a part is
        heard is said to have it more surely than one where it is not
        (the drums, the bass, the voice)."""
        said, plays = [], []
        for piece in songs_kept:
            out = net(to(piece.looks[: 240 * A_SECOND].copy())[None])[0, HEARD:]
            said.append(said_of_parts(out).cpu().numpy())
            plays.append(heard_of(piece.known["parts"][: 240 * A_SECOND])[HEARD:][: len(out)])
        said, plays = np.concatenate(said), np.concatenate(plays)
        return np.array([often(said[plays[:, k] == 1, k][::7], said[plays[:, k] == 0, k][::7]) for k in range(len(PARTS))])

    # (The clips to choose by, as rooms would give them.)
    chosen_rooms = (rooms.imitated(chosen[0], np.random.default_rng(1)), chosen[1]) if args.rooms else chosen

    def judge(of: list[list[lessons.Piece]]):
        kept, songs_kept = of
        a, k = apart(chosen if of[0] is some_kept else chosen_rooms), kinds(kept)
        short = lambda v: " ".join(f"{100 * x:.0f}" for x in v)
        said = (
            f"clips not taught on, each instrument told apart: {short(a)} (all {100 * np.nanmean(a):.1f}%, the voice {100 * a[openmic.VOICE]:.0f}%); "
            f"Slakh kept back, each kind told where it plays: {short(k[1])}, where not: {short(k[0])}"
        )
        score = float(np.nanmean(a)) + 0.25 * float((k[1] - k[0]).mean())
        if songs_kept:
            p = parts(songs_kept)
            said += f"; songs kept back, the drums, the bass and the voice told apart from none: {short(p)}"
            score += float(p.mean())
        return score, said

    some_kept = kept[:60]
    check = lambda: heard.checked(judge, [some_kept, songs_kept], 240 * A_SECOND)
    lessons.teach(net, lesson, check, args.steps, args.out, args.check, args.check_looks, args.rate)
    ready.done()
    net = nets.Follower.read(os.path.expanduser(args.out)).to(device).eval()
    with torch.no_grad():
        a = apart(tested)
    print("the set's test half, each instrument told apart: " + ", ".join(f"{n} {100 * x:.0f}" for n, x in zip(openmic.CLASSES, a)) + f"; all {100 * np.nanmean(a):.1f}%")


if __name__ == "__main__":
    main()
