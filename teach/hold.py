"""Fits how firmly the beat grid holds the count it shows (`Belief` in
src/audio/grid.rs): how likely the count is to be in step with the music,
from what each look at the music says of it. Two states, in step or not.
Between two looks a count in step is lost now and then, and one that is not
is found; and at each look every word for or against the count weighs in, in
log odds. What each word is worth, and how often a count is lost and found,
are the numbers fitted: those under which the beliefs, over all looks, were
most nearly what came of them (the least log loss), with a small pull toward
saying nothing.

It learns from `looks.tsv`, which the app's `hold_lessons` writes
(src/audio/trials/grid.rs): what every look said of the count over each song
of a list, and whether the count was right there by the song's marked beats.

  BUTTERCANDY_LESSONS=<folder> cargo test --release --locked \\
      audio::trials::grid::hold_lessons -- --exact --ignored --nocapture
  python teach/hold.py <folder>/looks.tsv --was src/audio/grid.rs --out <folder>/belief.txt

Every other song is fitted on first and the rest judged by that, and the
other way about, which says whether it carries to music it was not fitted
on; the numbers written are then fitted on all of them. They are also
printed as grid.rs has them. (To try numbers without building them in, name
the file written in BUTTERCANDY_BELIEF when running the tests.)
"""

from __future__ import annotations

import argparse
import re

import numpy as np

# How many numbers each kind of word has: the words of whoever's count it is
# (the net's, the grid's), those of the other one, and what speaks against
# it. Before them come how often a count is lost and found, at each look.
OWN, OTHER, AGAINST = 5, 7, 6
WORDS = 2 * OWN + 2 * OTHER + AGAINST
PULL = 1e-4


def expit(x: np.ndarray) -> np.ndarray:
    return 1.0 / (1.0 + np.exp(-x))


def logit(p: np.ndarray) -> np.ndarray:
    return np.log(p / (1.0 - p))


class Lessons:
    """The looks of every piece as they came, side by side: for look `t` of
    piece `b`, which words it had, whether nothing was held before it, and
    whether the count was right (-1 where that is not known, or where the
    piece is over)."""

    def __init__(self, path: str):
        with open(path, encoding="utf-8") as f:
            names = next(f).split()
            fields = f.read().split()
        rows = {name: np.array(fields[k :: len(names)], str if name == "set" else float) for k, name in enumerate(names)}
        key = rows["song"] * 100 + rows["piece"] * 10 + rows["carry"]
        begins = np.flatnonzero(np.r_[True, key[1:] != key[:-1]])
        ends = np.r_[begins[1:], len(key)]
        self.song = rows["song"][begins]
        self.set = rows["set"][begins]
        self.piece = rows["piece"][begins]
        long = int((ends - begins).max())
        shape = (len(begins), long)
        at = np.zeros(shape, int)
        there = np.zeros(shape, bool)
        for b, (i, j) in enumerate(zip(begins, ends)):
            at[b, : j - i] = np.arange(i, j)
            there[b, : j - i] = True
        self.there = there
        take = lambda name: rows[name][at]
        self.time = take("t")
        self.right = np.where(there, take("right"), -1)
        self.none = take("none") == 1
        self.lock = take("lock")
        self.hold = take("hold")
        self.led = take("led") == 1
        # Which of the numbers each look adds up: the owner's word, the
        # other's, and what speaks against it (the last one is always 0).
        whose = np.where(self.led, 0, 1)
        word, other = take("word"), take("other")
        marks = [take(name) for name in ("elsewhere", "another", "jump", "moved", "begun", "handed")]
        picks = [np.where(word >= 0, whose * OWN + word, WORDS), np.where(other >= 0, 2 * OWN + whose * OTHER + other, WORDS)]
        picks += [np.where(mark == 1, 2 * OWN + 2 * OTHER + k, WORDS) for k, mark in enumerate(marks)]
        self.picks = np.stack(picks, -1).astype(int)
        self.picks[~there] = WORDS

    def of(self, which: np.ndarray) -> "Lessons":
        """Some of the pieces alone."""
        out = object.__new__(Lessons)
        for name, value in vars(self).items():
            setattr(out, name, value[which])
        return out


def beliefs(numbers: np.ndarray, x: Lessons) -> tuple[np.ndarray, np.ndarray]:
    """How firmly the count is held after each look, and what it was held
    by between it and the one before (as grid.rs has both)."""
    lost, found = numbers[:2]
    odds = np.exp(np.r_[numbers[2:], 0.0][x.picks].sum(-1)).T
    kept = ~x.none.T
    held, before = np.empty(odds.shape), np.empty(odds.shape)
    was = np.zeros(odds.shape[1])
    for t in range(len(odds)):
        between = found + (1.0 - found - lost) * was * kept[t]
        before[t] = between
        was = between * odds[t]
        was /= 1.0 - between + was
        held[t] = was
    return held.T, before.T


def loss(free: np.ndarray, x: Lessons) -> tuple[float, np.ndarray]:
    """The log loss a look (with the pull), and which way each number would
    have to go: told back from the last look to the first."""
    lost, found = expit(free[:2])
    held, before = beliefs(np.r_[lost, found, free[2:]], x)
    known, y = x.right >= 0, x.right == 1
    count = known.sum()
    eps = 1e-12
    total = -np.log(np.where(y, held, 1.0 - held)[known] + eps).sum()
    # (How the log odds after each look bear on the loss: there, and
    # through all the looks that follow.)
    was = np.concatenate([np.zeros((len(held), 1)), held[:, :-1]], 1) * ~x.none
    on = ((1.0 - lost - found) * was * (1.0 - was) / (before * (1.0 - before))).T
    here = np.where(known, held - y, 0.0).T
    g = np.empty(here.shape)
    back = np.zeros(here.shape[1])
    for t in range(len(here) - 1, -1, -1):
        g[t] = here[t] + back
        back = g[t] * on[t]
    g = g.T
    by_word = np.bincount(x.picks.ravel(), np.repeat(g.ravel(), x.picks.shape[-1]), WORDS + 1)
    wide = g / (before * (1.0 - before))
    by_lost, by_found = -(wide * was).sum(), (wide * (1.0 - was)).sum()
    grad = np.r_[by_lost * lost * (1.0 - lost), by_found * found * (1.0 - found), by_word[:-1]] / count
    grad[2:] += 2.0 * PULL * free[2:]
    return total / count + PULL * (free[2:] ** 2).sum(), grad


def fitted(x: Lessons) -> np.ndarray:
    """The numbers with the least loss, by going down it (BFGS: each step
    by the slope and by how the slope has changed so far, shortened until
    it brings something)."""
    at = np.r_[logit(np.array([0.002, 0.01])), np.zeros(WORDS)]
    now, slope = loss(at, x)
    turned = np.eye(len(at))
    for step in range(400):
        way = -turned @ slope
        if way @ slope >= 0.0:
            turned, way = np.eye(len(at)), -slope
        # (No number moves by more than one at a step.)
        long = min(1.0, 1.0 / np.abs(way).max())
        while True:
            then, next_slope = loss(at + long * way, x)
            if then <= now + 1e-4 * long * (way @ slope) or long < 1e-8:
                break
            long *= 0.5
        moved, bent = long * way, next_slope - slope
        gained = now - then
        at, now, slope = at + moved, then, next_slope
        if moved @ bent > 1e-12:
            by = 1.0 / (moved @ bent)
            less = np.eye(len(at)) - by * np.outer(moved, bent)
            turned = less @ turned @ less.T + by * np.outer(moved, moved)
        if np.abs(slope).max() < 1e-5 or (gained < 1e-8 and step > 20):
            break
    print(f"  {step + 1} steps, log loss {now:.4f}, steepest slope left {np.abs(slope).max():.1e}", flush=True)
    return np.r_[expit(at[:2]), at[2:]]


def judged(x: Lessons, held: np.ndarray) -> str:
    """How near the belief, and the lock, came to what was so: the mean
    square (Brier) of each, and of knowing only how often it is right."""
    known = x.right >= 0
    y = (x.right == 1)[known].astype(float)
    off = lambda p: ((p[known] - y) ** 2).mean()
    tenths = np.minimum((held[known] * 10).astype(int), 9)
    table = " ".join(f"{100 * y[tenths == k].mean():.0f}" if (tenths == k).sum() > 50 else "-" for k in range(10))
    return (
        f"right {100 * y.mean():.1f}% of {len(y)} looks; off by {off(held):.4f}, the lock by {off(x.lock):.4f}, "
        f"that share alone {y.mean() * (1 - y.mean()):.4f}; right, by tenths of the belief, %: {table}"
    )


def was_in(path: str) -> np.ndarray:
    """The numbers `Belief` has in grid.rs, in order."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    body = text[text.index("const BELIEF: Belief = Belief {") :]
    body = body[body.index("{") + 1 : body.index("};")]
    return np.array([float(n) for n in re.findall(r"-?\d+\.\d+(?:e-?\d+)?", body)])


def as_rust(n: np.ndarray) -> str:
    row = lambda part: "[" + ", ".join(f"{v:.3f}" for v in part) + "]"
    own = n[2 : 2 + 2 * OWN].reshape(2, OWN)
    other = n[2 + 2 * OWN : 2 + 2 * OWN + 2 * OTHER].reshape(2, OTHER)
    lines = [
        "const BELIEF: Belief = Belief {",
        f"    lost: {n[0]:.6f},",
        f"    found: {n[1]:.6f},",
        "    own: [",
        *(f"        {row(part)}," for part in own),
        "    ],",
        "    other: [",
        *(f"        {row(part)}," for part in other),
        "    ],",
        f"    against: {row(n[-AGAINST:])},",
        "};",
    ]
    return "\n".join(lines)


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    args.add_argument("looks")
    args.add_argument("--was", help="grid.rs, to check this reckons as the app did")
    args.add_argument("--out", help="where to write the numbers")
    args = args.parse_args()
    x = Lessons(args.looks)
    print(f"{len(np.unique(x.song))} songs, {len(x.song)} pieces, {(x.right >= 0).sum()} looks judged")
    if args.was:
        held, _ = beliefs(was_in(args.was), x)
        off = np.abs(held - x.hold)[x.there].max()
        print(f"against the app's own: off by {off:.6f} at most")
        assert off < 1e-3, "this does not reckon as grid.rs does"
    halves = [x.song % 2 == k for k in (0, 1)]
    for k in (0, 1):
        print(f"fitted on one half of the songs ({k}), judged on the other")
        numbers = fitted(x.of(halves[k]))
        rest = x.of(halves[1 - k])
        held, _ = beliefs(numbers, rest)
        print(f"  all: {judged(rest, held)}")
        for name in np.unique(rest.set):
            here = rest.set == name
            print(f"  {name}: {judged(rest.of(here), held[here])}")
        early = (rest.time < 10.0) & rest.there
        only = rest.of(np.ones(len(rest.song), bool))
        only.right = np.where(early, rest.right, -1)
        print(f"  the first ten seconds: {judged(only, held)}")
    print("fitted on all")
    numbers = fitted(x)
    # (As they are built in: to three places, or six.)
    numbers = np.r_[np.round(numbers[:2], 6), np.round(numbers[2:], 3)]
    held, _ = beliefs(numbers, x)
    print(f"  {judged(x, held)}")
    print(as_rust(numbers))
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(" ".join(f"{n:.6f}" for n in numbers) + "\n")


if __name__ == "__main__":
    main()
