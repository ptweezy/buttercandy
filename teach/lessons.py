"""What the scripts that teach a follower net (net.py) share: the pieces
they teach on, stretches cut from them, and the teaching itself."""

from __future__ import annotations

import os
import time
import zlib
from collections import deque
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field

import numpy as np
import torch

import held
import looks as looks_of
import net as nets
from held import tune
from looks import BANDS, BASS_AT, CLASSES, EARLY, FLUX, HITS, MEASURES, SEMIS, WIDTH


@dataclass
class Piece:
    name: str
    looks: np.ndarray
    """What is known of each of its looks, by name (see truth.py)."""
    known: dict[str, np.ndarray] = field(default_factory=dict)


def pieces(root: str, kinds: dict[str, tuple[int, type]], limit: int | None = None, only: list[str] | None = None) -> list[Piece]:
    """Every piece written under `root` (in order of name) of which all of
    `kinds` is known: for each kind, how many numbers to a look and of
    what sort. Of those in `only`, if it is given (paths from `root`,
    without `.looks`)."""
    if only is None:
        only = held.looks_under(root)
    names = sorted(os.path.join(root, name + ".looks") for name in only)

    def read(path: str) -> Piece | None:
        known = {}
        for kind, (wide, sort) in kinds.items():
            beside = path[: -len(".looks")] + "." + kind
            if not os.path.exists(beside):
                return None
            known[kind] = np.fromfile(beside, sort).reshape(-1, wide)
        try:
            looks = looks_of.read(path)
        except (OSError, ValueError):
            return None
        return Piece(os.path.relpath(path, root), looks, {k: v[: len(looks)] for k, v in known.items()})

    with ThreadPoolExecutor(16) as pool:
        found = list(pool.map(read, names[:limit] if limit else names))
    return [p for p in found if p is not None and len(p.looks) > 0]


def gathered(roots: list[str], kinds: dict[str, tuple[int, type]], lists: held.Lists, limit: int | None = None):
    """The pieces of each folder in `roots`, in two lists of lists: those
    to teach on, and those kept back to check by, as held.py has them."""
    taught, kept = [], []
    for root in roots:
        at = os.path.expanduser(root)
        names = held.looks_under(at)
        side = held.sides(held.set_of(root), names, at, lists)
        a, b = (pieces(at, kinds, limit, [name for name in names if side.get(name) == which]) for which in (held.TEACH, held.CHECK))
        if not a or not b:
            raise SystemExit(f"{root}: {len(a)} pieces to teach on and {len(b)} to check by, so nothing is taught")
        held.stop_at_listed(held.set_of(root), *([p.name[: -len(".looks")] for p in of] for of in (a, b)), lists)
        said = f"of {len(names)} there, {list(side.values()).count(held.TEST)} are to test with and {len(names) - len(side)} for nothing"
        print(f"{root}: {len(a)} pieces to teach on, {len(b)} kept back; {said}", flush=True)
        taught.append(a), kept.append(b)
    return taught, kept


class Ready:
    """Lessons made ready ahead of the net by a few threads, in order and
    each from dice of its own, so that a seed gives the same lessons
    whoever is done first. `make` gives a lesson (a tuple of arrays) from
    its dice."""

    def __init__(self, make, seed: int, workers: int):
        self.make, self.seed, self.waited = make, seed, 0.0
        self.pool, self.next, self.made = ThreadPoolExecutor(workers), deque(), 0
        for _ in range(3 * workers):
            self.more()

    def more(self) -> None:
        self.next.append(self.pool.submit(self.make, np.random.default_rng([self.seed, self.made])))
        self.made += 1

    def __call__(self):
        began = time.time()
        out = self.next.popleft().result()
        self.waited += time.time() - began
        self.more()
        return out

    def done(self) -> None:
        self.pool.shutdown(cancel_futures=True)
        print(f"the net waited {self.waited:.0f} s in all for its lessons", flush=True)


def one_of(taught: list[list[Piece]], rng: np.random.Generator, shares: list[float] | None, often: list[np.ndarray] | None = None) -> Piece:
    """A piece to teach on: from each folder as often as its share says
    (as often as it has pieces, if no shares are given), and within a
    folder each piece as often as `often` says of it (all alike, if it
    is not given)."""
    if shares is None:
        shares = [float(len(pieces)) for pieces in taught]
    folder = int(rng.choice(len(taught), p=np.array(shares) / np.sum(shares)))
    of = taught[folder]
    if often is None:
        return of[int(rng.integers(len(of)))]
    return of[int(rng.choice(len(of), p=often[folder] / often[folder].sum()))]


def halves(all_of: list[Piece], every: int = 10) -> tuple[list[Piece], list[Piece]]:
    """The pieces to teach on, and every `every`th kept back to check by.
    Old 78s often hold one tune played by several bands: each of their
    tunes is kept back whole or taught on whole, one in `every` of them
    (chosen by its name, so that a side added later joins its tune).
    (For songs that `held.sides` knows nothing of.)"""
    tunes = [tune(p.name) for p in all_of]
    if all_of and all(t is not None for t in tunes):
        back = [zlib.crc32(t.encode()) % every == every - 1 for t in tunes]
        return [p for p, b in zip(all_of, back) if not b], [p for p, b in zip(all_of, back) if b]
    kept = all_of[every - 1 :: every]
    return [p for i, p in enumerate(all_of) if (i + 1) % every], kept


def over(rows: np.ndarray, at: np.ndarray) -> np.ndarray:
    """The sum of `rows` from their start up to each place in `at`
    (counted in rows, and part of one where a place falls within it)."""
    summed = np.concatenate([np.zeros((1, rows.shape[1]), np.float64), np.cumsum(rows, 0, dtype=np.float64)])
    i = np.minimum(at.astype(np.int64), len(rows) - 1)
    return summed[i] + (at - i)[:, None] * rows[i]


def paced(src: np.ndarray, long: int, pace: float) -> np.ndarray:
    """`long` looks of `src` played `pace` times as fast. Each then
    covers `pace` of the old ones: what sounds in it is their mean, what
    is new in it their sum (as power, and by halves of a look, so that
    the half a hit falls in is still told); a hit is the nearest look's."""
    t = np.arange(long + 1) * pace
    out = src[np.minimum(np.round(t[:-1]).astype(np.int64), len(src) - 1)].copy()
    for a, b in ((0, BANDS), (CLASSES, FLUX), (MEASURES, BASS_AT), (SEMIS, EARLY)):
        summed = over(src[:, a:b], t)
        out[:, a:b] = (summed[1:] - summed[:-1]) / pace
    # The new sound, half a look at a time: its first half, then the rest.
    halves = np.empty((2 * len(src), HITS - FLUX), np.float32)
    halves[0::2] = src[:, EARLY:] ** 2
    halves[1::2] = np.maximum(src[:, FLUX:HITS] ** 2 - halves[0::2], 0.0)
    summed = over(halves, np.arange(2 * long + 1) * pace)
    first, rest = summed[1::2] - summed[0:-1:2], summed[2::2] - summed[1::2]
    out[:, EARLY:] = np.sqrt(first)
    out[:, FLUX:HITS] = np.sqrt(first + rest)
    return out


# How long after it sounds the analyzer shows new sound, in looks (the
# grid's `LATE`): that long whatever the music's pace.
LATE = 1.0


def cut(piece: Piece, rng: np.random.Generator, long: int, pace: float = 1.0, up: int = 0, bright: int = 0, at: int | None = None):
    """`long` looks from somewhere in the piece, played `pace` times as
    fast, `up` notes higher and `bright` bands brighter, and what is known
    of each of them (of the look nearest in time). A piece too short is
    followed by silence, of which nothing is known (noughts). From `at`,
    if it is given.

    What is known of a look is known of the moment it ends, and what it
    shows sounded a little before. Played faster, the music is further on
    by the time the analyzer shows it: so what is known is taken that
    much later (or earlier, played slower)."""
    need = int(np.ceil(long * pace)) + 2
    if at is None:
        at = int(rng.integers(0, max(1, len(piece.looks) - need)))
    t = np.arange(long) * pace
    src = piece.looks[at : at + need]
    short = need - len(src)
    if short > 0:
        src = np.concatenate([src, np.zeros((short, WIDTH), np.float32)])
    looks = paced(src, long, pace) if pace != 1.0 else src[:long].copy()
    if up:
        looks[:, CLASSES:FLUX] = np.roll(looks[:, CLASSES:FLUX], up, axis=1)
        # (The single notes move up or down the same; what leaves at one
        # end does not come back at the other.)
        semis = looks[:, SEMIS:EARLY].copy()
        looks[:, SEMIS:EARLY] = 0.0
        if up > 0:
            looks[:, SEMIS + up : EARLY] = semis[:, :-up]
        else:
            looks[:, SEMIS : EARLY + up] = semis[:, -up:]
    if bright:
        bands = np.roll(looks[:, :BANDS], bright, axis=1)
        bands[:, 0 if bright > 0 else BANDS - 1] = looks[:, 0 if bright > 0 else BANDS - 1]
        looks[:, :BANDS] = bands
    ends = np.maximum(np.round(t + (1.0 + LATE) * (pace - 1.0)).astype(np.int64), 0)
    near = np.minimum(ends + at, len(piece.looks) - 1)
    there = (ends + at < len(piece.looks))[:, None]
    return looks, {kind: np.where(there, known[near], 0) for kind, known in piece.known.items()}


def begun(
    piece: Piece,
    rng: np.random.Generator,
    long: int,
    pace: float = 1.0,
    hush: int = 0,
    bright: int = 0,
    before: Piece | None = None,
    ending: int = 0,
):
    """As `cut`, but from the piece's very beginning, after `hush` looks of
    silence of which nothing is known, and before that the last `ending`
    looks of another piece: as a song is heard when it begins. (A net in
    the app is never cleared, so between songs it hears the silence, and
    what came before; at a stretch's first look it has heard nothing.)"""
    def joined(rows: np.ndarray, kind: str | None) -> np.ndarray:
        parts = []
        if before is not None and ending > 0:
            parts.append(before.looks[-ending:] if kind is None else before.known[kind][-ending:])
        parts += [np.zeros((hush,) + rows.shape[1:], rows.dtype), rows]
        return np.concatenate(parts)

    begins = Piece(piece.name, joined(piece.looks, None), {kind: joined(known, kind) for kind, known in piece.known.items()})
    return cut(begins, rng, long, pace, bright=bright, at=0)


def teach(
    net: nets.Follower,
    lesson,
    check,
    steps: int,
    out: str,
    every: int,
    check_looks: str,
    rate: float = 2e-3,
    decay: float = 1e-3,
    average: float = 0.0,
) -> None:
    """`lesson()` gives how far off the net is on some stretches (to be
    made less); `check()` a score on the pieces kept back (the more the
    better) and what to say of it. The net that scores best is written to
    `out`, with its check file beside it.

    With `average` (0.999, say), what is checked and written is not the
    net as it stands but its weights averaged over the steps before, each
    step's counting that much less than the next one's: a net taught on
    few songs swings about the best it could do, and the average sits
    nearer it."""
    opt = torch.optim.AdamW(net.parameters(), rate, weight_decay=decay)
    pace = torch.optim.lr_scheduler.OneCycleLR(opt, rate, total_steps=steps, pct_start=0.1)
    began, best, off = time.time(), None, []
    device = next(net.parameters()).device
    # (The state's tensors are the net's own: copying into them sets it.)
    state = list(net.state_dict().values())
    kept = [v.detach().clone() for v in state] if average else None
    for step in range(1, steps + 1):
        net.train()
        loss = lesson()
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
        opt.step()
        pace.step()
        off.append(loss.item())
        if kept:
            with torch.no_grad():
                for k, v in zip(kept, state):
                    k.lerp_(v, 1.0 - average) if v.is_floating_point() else k.copy_(v)
        if step % every == 0 or step == steps:
            net.eval()
            if kept:
                now = [v.detach().clone() for v in state]
                with torch.no_grad():
                    for k, v in zip(kept, state):
                        v.copy_(k)
            with torch.no_grad():
                score, said = check()
            print(f"step {step} ({time.time() - began:.0f} s): off by {np.mean(off):.3f}; {said}", flush=True)
            off = []
            if best is None or score > best:
                best = score
                nets.write(net, os.path.expanduser(out), nets.some_looks(os.path.expanduser(check_looks)))
                net.to(device)
                print(f"  kept ({score:.4f})", flush=True)
            if kept:
                with torch.no_grad():
                    for n, v in zip(now, state):
                        v.copy_(n)
