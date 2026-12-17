"""Teaches the fingerprint: a net (net.py) that sums up the last few seconds
of music as a handful of numbers, alike for any two places in one song and
unlike for two songs. Nobody has to mark anything for it: that two stretches
are of the same song, or are not, is known of every song there is.

  python teach/teach_same.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh \\
      --out ~/buttercandy-teach/nets/same-1.bin

At each step it is shown a few stretches from each of some songs (each song
a little altered, so that it is not these songs it learns by heart), and
what it makes of each is pulled toward what it makes of the same song's
other stretches and away from every other song's. Songs of one folder (an
artist's, an album's) are shown together as often as not: those are the
ones hardest to tell apart, and the ones most often played in a row.

It is judged on songs kept back: how often the last two seconds are more
like the half minute before them than like half a minute of another song
(and the same for two seconds from elsewhere in the song, which is what a
leap within a song looks like).
"""

from __future__ import annotations

import argparse
import dataclasses
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
import torch

import held
import lessons
import looks as looks_of
import net as nets
import rooms
from looks import A_SECOND, BANDS, CLASSES, FLUX, WIDTH

# The fingerprint's own reach: a little over three seconds. (What it makes
# of longer is averaged by whoever asks it: a net that reached further
# would still be full of the last song long after another had begun.)
REACH = ((3, 1), (3, 2), (3, 4), (3, 8), (3, 16))
NUMBERS = 32


def reach(net: nets.Follower) -> int:
    return 1 + sum((k - 1) * d for k, d in net.reach)


def stretch(song: looks_of.Song, rng: np.random.Generator, long: int, how: tuple) -> np.ndarray:
    """`long` looks from somewhere in the song, altered as `how` says: its
    pace, how many notes up, how many bands brighter."""
    pace, up, bright = how
    need = int(np.ceil(long * pace)) + 2
    at = int(rng.integers(song.first, max(song.first + 1, song.last - need)))
    cut = song.looks[at : at + need]
    if len(cut) < need:
        cut = np.concatenate([cut, np.zeros((need - len(cut), WIDTH), np.float32)])
    if pace != 1.0:
        t = np.arange(long) * pace
        i = t.astype(np.int64)
        part = (t - i).astype(np.float32)[:, None]
        cut = (1.0 - part) * cut[i] + part * cut[i + 1]
    else:
        cut = cut[:long].copy()
    if up:
        cut[:, CLASSES:FLUX] = np.roll(cut[:, CLASSES:FLUX], up, axis=1)
    if bright:
        bands = np.roll(cut[:, :BANDS], bright, axis=1)
        bands[:, 0 if bright > 0 else BANDS - 1] = cut[:, 0 if bright > 0 else BANDS - 1]
        cut[:, :BANDS] = bands
    return cut


def lesson(groups: list[list[looks_of.Song]], rng: np.random.Generator, songs: int, each: int, long: int):
    """Stretches of `songs` songs, `each` of each, and which song each is of."""
    chosen: list[looks_of.Song] = []
    sizes = np.array([len(g) for g in groups], np.float64)
    while len(chosen) < songs:
        # (A folder as often as it has songs, and then one song of it or a
        # few: half the songs shown have another of their folder beside
        # them.)
        group = groups[int(rng.choice(len(groups), p=sizes / sizes.sum()))]
        take = min(len(group), 1 if rng.random() < 0.5 else int(rng.integers(2, 4)), songs - len(chosen))
        chosen += [group[i] for i in rng.choice(len(group), take, replace=False)]
    cuts, of = [], []
    for n, song in enumerate(chosen):
        how = (
            float(rng.uniform(0.9, 1.1)) if rng.random() < 0.5 else 1.0,
            int(rng.integers(-3, 4)) if rng.random() < 0.5 else 0,
            int(rng.choice([-1, 1])) if rng.random() < 0.3 else 0,
        )
        for _ in range(each):
            cuts.append(stretch(song, rng, long, how))
            of.append(n)
    return np.stack(cuts), np.array(of)


def pulled(made: torch.Tensor, of: torch.Tensor, stretch_of: torch.Tensor, warmth: float) -> torch.Tensor:
    """How far what was made of the stretches is from where it should be:
    each toward the same song's other stretches, away from all other
    songs'. (What was made of the same stretch a moment apart is neither.)"""
    made = torch.nn.functional.normalize(made, dim=-1)
    alike = made @ made.T / warmth
    same_stretch = stretch_of[:, None] == stretch_of[None, :]
    same_song = (of[:, None] == of[None, :]) & ~same_stretch
    alike = alike.masked_fill(same_stretch, float("-inf"))
    log = alike - torch.logsumexp(alike, 1, keepdim=True)
    return -(log.masked_fill(~same_song, 0.0).sum(1) / same_song.sum(1).clamp(min=1)).mean()


def often(a: np.ndarray, b: np.ndarray) -> float:
    """How often one of `a` is above one of `b`."""
    order = np.argsort(np.concatenate([a, b]), kind="stable")
    rank = np.empty(len(order))
    rank[order] = np.arange(1, len(order) + 1)
    return float((rank[: len(a)].sum() - len(a) * (len(a) + 1) / 2) / (len(a) * len(b)))


@torch.no_grad()
def judged(net: nets.Follower, songs: list[looks_of.Song], device: str, trials: int = 4000, seed: int = 5) -> dict:
    """On songs kept back: two seconds against the half minute before them,
    against half a minute elsewhere in the song, and against half a minute
    of another song (of the same folder, where there is one)."""
    net.eval()
    rng = np.random.default_rng(seed)
    made = []
    for s in songs:
        e = net(torch.from_numpy(s.looks[s.first : s.last].copy()).to(device)[None])[0]
        made.append(torch.nn.functional.normalize(e, dim=-1).cpu().numpy())
    now, half, gap = 2 * A_SECOND, 30 * A_SECOND, 5 * A_SECOND
    long = [i for i, m in enumerate(made) if len(m) > 3 * (half + gap)]
    by_group: dict[str, list[int]] = {}
    for i in long:
        by_group.setdefault(songs[i].group, []).append(i)
    near, far, other, kin = [], [], [], []
    for _ in range(trials):
        i = long[int(rng.integers(len(long)))]
        m = made[i]
        t = int(rng.integers(half + gap + now, len(m)))
        before = m[t - now - gap - half : t - now - gap].mean(0)
        cos = lambda a, b: float(a @ b / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))
        near.append(cos(m[t - now : t].mean(0), before))
        # (Elsewhere: from the far side of the song.)
        u = int(rng.integers(now, len(m)))
        while abs(u - (t - now - gap - half // 2)) < half + gap:
            u = int(rng.integers(now, len(m)))
        far.append(cos(m[u - now : u].mean(0), before))
        j = long[int(rng.integers(len(long)))]
        while j == i:
            j = long[int(rng.integers(len(long)))]
        u = int(rng.integers(now, len(made[j])))
        other.append(cos(made[j][u - now : u].mean(0), before))
        mates = [j for j in by_group[songs[i].group] if j != i]
        if mates:
            j = mates[int(rng.integers(len(mates)))]
            u = int(rng.integers(now, len(made[j])))
            kin.append(cos(made[j][u - now : u].mean(0), before))
    near, far, other, kin = map(np.array, (near, far, other, kin))
    return {
        "on": often(near, other),
        "leapt": often(far, other),
        "on, kin": often(near, kin) if len(kin) else float("nan"),
        "leapt, kin": often(far, kin) if len(kin) else float("nan"),
        "alike": (float(near.mean()), float(far.mean()), float(other.mean())),
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files")
    ap.add_argument("--out", required=True, help="where to write the weights (and the check file beside them)")
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    ap.add_argument("--steps", type=int, default=4000)
    ap.add_argument("--songs", type=int, default=96, help="songs to a step")
    ap.add_argument("--each", type=int, default=4, help="stretches of each")
    ap.add_argument("--seconds", type=float, default=10.0, help="how long a stretch is")
    ap.add_argument("--wide", type=int, default=64)
    ap.add_argument("--further", action="store_true", help="reach twice as far back")
    ap.add_argument("--warmth", type=float, default=0.1)
    ap.add_argument("--check", type=int, default=500)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3, help="threads that make lessons ready")
    held.asks(ap)
    rooms.asks(ap)
    args = ap.parse_args()

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.manual_seed(args.seed)
    if args.drawn:
        ap.error("no drawn rooms here: each song has one of its own there, and the net would tell the rooms apart, not the songs")
    taught, kept, lists = [], [], held.lists(args.lists)
    for root in args.looks:
        a, b = looks_of.gathered(root, lists, args.limit)
        # (Each folder of folders is told from the others: a song's folder
        # is its group only among its own.)
        for s in a + b:
            s.group = os.path.join(root, s.group)
        taught, kept = taught + a, kept + b
    by_group: dict[str, list[looks_of.Song]] = {}
    for s in taught:
        by_group.setdefault(s.group, []).append(s)
    groups = list(by_group.values())

    net = nets.Follower(NUMBERS, args.wide, REACH + (((3, 32),) if args.further else ())).to(device)
    long = int(args.seconds * A_SECOND)
    at = torch.arange(reach(net) + 16, long, A_SECOND, device=device)
    opt = torch.optim.AdamW(net.parameters(), 2e-3, weight_decay=1e-3)
    pace = torch.optim.lr_scheduler.OneCycleLR(opt, 2e-3, total_steps=args.steps, pct_start=0.1)
    began, best = time.time(), -1.0

    def in_one_room(rng: np.random.Generator):
        """A lesson, all of it heard in one room (or none) and by one
        microphone, as the app hears: what is to tell one song from another
        is never the room."""
        cuts, of = lesson(groups, rng, args.songs, args.each, long)
        if rng.random() < args.rooms:
            cuts = rooms.imitated(cuts, rng, np.zeros(len(cuts), int))
        if rng.random() < args.narrow:
            cuts = rooms.narrowed(cuts)
        return cuts, of

    # (The songs kept back, all through one room that stays the same.)
    in_room = []
    if args.rooms:
        room, dice = rooms.Room(1, np.random.default_rng(7)), np.random.default_rng(8)
        for s in kept:
            there = rooms.imitated(s.looks[None], dice, rooms=[room.later(dice, looks=len(s.looks))])[0]
            in_room.append(dataclasses.replace(s, looks=there))

    ready = lessons.Ready(in_one_room, args.seed, args.workers)
    for step in range(1, args.steps + 1):
        net.train()
        cuts, of = ready()
        made = net(torch.from_numpy(cuts).to(device))[:, at]
        of = torch.from_numpy(of).to(device)[:, None].expand(-1, len(at)).reshape(-1)
        which = torch.arange(len(cuts), device=device)[:, None].expand(-1, len(at)).reshape(-1)
        loss = pulled(made.reshape(-1, NUMBERS), of, which, args.warmth)
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
        opt.step()
        pace.step()
        if step % args.check == 0 or step == args.steps:
            scores, said = [], []
            for where, songs in (("", kept), (" | in a room: ", in_room)):
                if not songs:
                    continue
                j = judged(net, songs, device)
                scores.append((j["on"] + j["leapt"] + np.nan_to_num(j["on, kin"], nan=j["on"]) + np.nan_to_num(j["leapt, kin"], nan=j["leapt"])) / 4)
                said.append(
                    f"{where}playing on {100 * j['on']:.1f}%, after a leap {100 * j['leapt']:.1f}%; against its folder's songs "
                    f"{100 * j['on, kin']:.1f}% and {100 * j['leapt, kin']:.1f}%; alike {j['alike'][0]:.2f}, {j['alike'][1]:.2f}, {j['alike'][2]:.2f}"
                )
            score = float(np.mean(scores))
            print(f"step {step} ({time.time() - began:.0f} s): off by {loss.item():.3f}; kept back, the same song the more alike: {''.join(said)}", flush=True)
            if score > best:
                best = score
                nets.write(net, os.path.expanduser(args.out), nets.some_looks(os.path.expanduser(args.check_looks)))
                net.to(device)
                print(f"  kept ({100 * score:.1f}%)", flush=True)
    ready.done()


if __name__ == "__main__":
    main()
