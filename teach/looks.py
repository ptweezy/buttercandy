"""Reads what the app's analyzer wrote of each song (src/audio/teach.rs, looks.rs).

A .looks file is a song summed up twenty times a second. Each look holds the
power in 64 bands, the twelve pitch classes, the new sound in five bands, the
hardest hit of four voices, eight measures, 72 single notes and the new sound
of the look's first half in the five bands; the layout below must match
src/audio/looks.rs. (A file written before the last two were added is read
with noughts in their place: good for the nets that are not shown them.)
"""

from __future__ import annotations

import mmap
import os
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass

import numpy as np

MAGIC = b"bclooks1"
A_SECOND = 20
BANDS = 64
CLASSES = BANDS
FLUX = CLASSES + 12
HITS = FLUX + 5
MEASURES = HITS + 4
SEMIS = MEASURES + 8
NOTES = 72
EARLY = SEMIS + NOTES
WIDTH = EARLY + 5
# Where the bass note's pitch is, and how many numbers a look held at first.
BASS_AT = SEMIS - 1
ONCE = SEMIS
# How many kinds of instrument are told apart (slakh.py).
WHO = 7

import held  # noqa: E402
import hindsight  # noqa: E402  (it reads the layout above)


def _mel(hz):
    return 2595.0 * np.log10(1.0 + hz / 700.0)


# The middle of each band, Hz (as src/audio/looks.rs lays them out).
MIDDLES = 700.0 * (10.0 ** ((_mel(30.0) + (_mel(15000.0) - _mel(30.0)) * np.arange(1, BANDS + 1) / (BANDS + 1)) / 2595.0) - 1.0)


def read(path: str) -> np.ndarray:
    """A song's looks, [looks, WIDTH]. They are mapped from the file, not
    copied out of it: a teacher holds thousands of songs at once, and two
    teachers often run side by side. Mapped, the system keeps one copy of
    each for all of them, and lets it go when memory runs short."""
    with open(path, "rb") as f:
        head = f.read(24)
        if head[:8] != MAGIC:
            raise ValueError(f"{path}: not a looks file")
        width, count = (int(n) for n in np.frombuffer(head[8:16], "<u4"))
        if width not in (WIDTH, ONCE):
            raise ValueError(f"{path}: {width} numbers to a look, {WIDTH} expected")
        if width == ONCE or count == 0:
            looks = np.frombuffer(f.read(), "<f4")[: count * width].reshape(count, width)
        else:
            try:
                # (Without keeping a file open for each: there are thousands.)
                mapped = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ, trackfd=False)
            except TypeError:  # (Python before 3.13)
                mapped = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
            looks = np.frombuffer(mapped, "<f4", count=count * width, offset=24).reshape(count, width)
    if width == ONCE:
        looks = np.concatenate([looks, np.zeros((count, WIDTH - ONCE), np.float32)], 1)
    return looks


@dataclass
class Song:
    name: str
    """Its folder: songs that share one are of one album (or one set)."""
    group: str
    looks: np.ndarray
    """The looks its first sound and the end of its last fall in."""
    first: int
    last: int
    """How loud it is, taken all in all (decibels of its mean power)."""
    loud: float = 0.0
    """Seconds from each look to the next time the song lifts, falls away
    and goes over to another part (hindsight.py)."""
    ahead: np.ndarray | None = None
    """Which kinds of instrument are playing in each look, [looks, 7] (1 or
    0), where that is known (slakh.py)."""
    who: np.ndarray | None = None

    @property
    def seconds(self) -> float:
        return (self.last - self.first) / A_SECOND


def song(root: str, name: str) -> Song | None:
    try:
        looks = read(os.path.join(root, name))
    except (OSError, ValueError):
        return None
    power = looks[:, :BANDS].sum(1)
    if len(power) < 20 * A_SECOND:
        return None
    # Sound is what stands within 50 dB of the song's loud moments.
    least = max(1e-9, 1e-5 * float(np.quantile(power, 0.9)))
    loud = np.flatnonzero(power > least)
    if len(loud) < 15 * A_SECOND:
        return None
    first, last = int(loud[0]), int(loud[-1]) + 1
    ahead = np.full((len(looks), len(hindsight.NEXT)), np.inf, np.float32)
    ahead[first:last] = hindsight.ahead(looks[first:last])
    loud = 10.0 * float(np.log10(power[first:last].mean()))
    who = None
    if os.path.exists(os.path.join(root, name[: -len(".looks")] + ".who")):
        known = np.fromfile(os.path.join(root, name[: -len(".looks")] + ".who"), np.uint8).reshape(-1, WHO)
        who = np.zeros((len(looks), WHO), np.int8)
        who[: len(known)] = known[: len(looks)]
    return Song(name, os.path.dirname(name), looks, first, last, loud, ahead, who)


def gathered(root: str, lists: held.Lists, limit: int | None = None) -> tuple[list[Song], list[Song]]:
    """The songs under `root` to teach on, and those kept back to check the
    teaching by, as held.py has them."""
    at = os.path.expanduser(root)
    names = held.looks_under(at)
    side = held.sides(held.set_of(root), names, at, lists)
    a, b = (folder(at, limit, [name + ".looks" for name in names if side.get(name) == which]) for which in (held.TEACH, held.CHECK))
    if not a or not b:
        raise SystemExit(f"{root}: {len(a)} songs to teach on and {len(b)} to check by, so nothing is taught")
    held.stop_at_listed(held.set_of(root), *([s.name[: -len(".looks")] for s in of] for of in (a, b)), lists)
    said = f"of {len(names)} there, {list(side.values()).count(held.TEST)} are to test with and {len(names) - len(side)} for nothing"
    print(f"{root}: {len(a)} songs to teach on, {len(b)} kept back; {said}", flush=True)
    return a, b


def folder(root: str, limit: int | None = None, names: list[str] | None = None) -> list[Song]:
    """Every song written under `root`, in order of name (or those in
    `names`)."""
    if names is None:
        names = [name + ".looks" for name in held.looks_under(root)]
    if limit:
        names = names[:limit]
    with ThreadPoolExecutor(16) as pool:
        songs = list(pool.map(lambda name: song(root, name), names))
    return [s for s in songs if s is not None]


def halves(songs: list[Song], every: int = 10) -> tuple[list[Song], list[Song]]:
    """The songs to teach on, and those kept back to check the teaching by:
    every `every`th group (an album goes to one side whole)."""
    groups = sorted({s.group for s in songs})
    # (Of a handful of songs, a third: there must be a few to check by.)
    every = max(2, min(every, len(songs) // 4))
    # (Where each song is its own group, or all are one, go by the songs.)
    if len(groups) < 2 * every:
        kept = {s.name for s in songs[every - 1 :: every]}
        return [s for s in songs if s.name not in kept], [s for s in songs if s.name in kept]
    kept = set(groups[every - 1 :: every])
    return [s for s in songs if s.group not in kept], [s for s in songs if s.group in kept]
