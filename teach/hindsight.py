"""What a song went on to do, known once it has been heard to its end.

Where the music is going can be marked without anyone listening: after the
fact it is plain where a song lifted (grew far louder and stayed so, or its
kick came back after a stretch without one), where it fell away, and where
it went over to another part. The mind is taught to say, as the music
plays, that one of these is a few seconds off.
"""

from __future__ import annotations

import numpy as np

from looks import A_SECOND, BANDS, CLASSES, FLUX, HITS

# What is marked: the music lifts, it falls away, another part begins.
NEXT = ("lift", "fall", "part")

# A lift or a fall: the three seconds after are this much louder or quieter
# than the three before (decibels).
SPAN = 3 * A_SECOND
LIFT = 4.0
# And this many times more than the song's loudness usually moves.
STANDS = 3.0
# Or the kick comes back: this many kicks in four seconds, after four
# seconds with one at the most.
BACK = 4 * A_SECOND
KICKS = 6
# Another part: the eight seconds after are unlike the eight before, this
# many times more than stretches of the song usually are; and no two parts
# begin within this long of each other.
PART = 8 * A_SECOND
UNLIKE = 1.6
APART = 8 * A_SECOND
# Nothing is marked this near a song's beginning or its end (seconds).
EDGE = 5 * A_SECOND


def _sums(x: np.ndarray, n: int) -> tuple[np.ndarray, np.ndarray]:
    """The mean of the `n` rows before each row, and of the `n` from it on
    (fewer at the ends)."""
    total = np.concatenate([np.zeros((1,) + x.shape[1:], np.float64), np.cumsum(x, 0, dtype=np.float64)])
    at = np.arange(len(x))
    lo, hi = np.maximum(at - n, 0), np.minimum(at + n, len(x))
    shape = (-1,) + (1,) * (x.ndim - 1)
    before = (total[at] - total[lo]) / np.maximum(at - lo, 1).reshape(shape)
    after = (total[hi] - total[at]) / np.maximum(hi - at, 1).reshape(shape)
    return before, after


def _peaks(x: np.ndarray, least: float, apart: int) -> list[int]:
    """Where `x` stands highest within `apart` either side, and is `least`
    at the least."""
    out = []
    for at in np.flatnonzero(x >= least):
        lo, hi = max(at - apart, 0), min(at + apart + 1, len(x))
        if x[at] >= x[lo:hi].max() and (not out or at - out[-1] > apart):
            out.append(int(at))
    return out


def events(looks: np.ndarray) -> tuple[list[int], list[int], list[int]]:
    """The looks of a song (from its first sound to its last) at which it
    lifts, falls away and goes over to another part."""
    n = len(looks)
    power = looks[:, :BANDS].astype(np.float64)
    whole = power.sum(1)
    floor = 1e-4 * float(np.quantile(whole, 0.9)) + 1e-12
    before, after = _sums(whole, SPAN)
    change = 10.0 * np.log10((after + floor) / (before + floor))
    inside = np.zeros(n, bool)
    inside[EDGE : n - EDGE] = True

    # (In music that swells and ebbs all the time, only what stands out.)
    least = max(LIFT, STANDS * float(np.median(np.abs(change[inside])))) if inside.any() else LIFT
    lifts = _peaks(np.where(inside, change, 0.0), least, 2 * A_SECOND)
    falls = _peaks(np.where(inside, -change, 0.0), least, 2 * A_SECOND)
    # The kick coming back. (A look holds the hardest kick heard in it.)
    kicked = (looks[:, HITS] > 0.0).astype(np.float64)
    kb, ka = _sums(kicked, BACK)
    back = (kb * BACK <= 1.0) & (ka * BACK >= KICKS) & inside & (kicked > 0)
    for at in np.flatnonzero(back):
        if all(abs(at - l) > 2 * A_SECOND for l in lifts):
            lifts.append(int(at))
    lifts.sort()

    # What each look sounds like, on a scale of the song's own: the bands in
    # bels, the new sound in each band, the notes that sound.
    notes = looks[:, CLASSES:FLUX].astype(np.float64)
    notes = notes / np.maximum(np.linalg.norm(notes, axis=1, keepdims=True), 1e-9)
    like = np.concatenate(
        [
            np.log10(power + floor / BANDS),
            np.log10(looks[:, FLUX:HITS].astype(np.float64) ** 2 + floor / BANDS),
            2.0 * notes,
        ],
        1,
    )
    like = (like - like.mean(0)) / np.maximum(like.std(0), 1e-6)
    before, after = _sums(like, PART)
    unlike = np.linalg.norm(after - before, axis=1)
    usual = float(np.median(unlike[EDGE : n - EDGE])) if n > 2 * EDGE + 1 else 1.0
    parts = _peaks(np.where(inside, unlike, 0.0), UNLIKE * usual, APART)
    return lifts, falls, parts


def ahead(looks: np.ndarray) -> np.ndarray:
    """Seconds from each look of a song to the next time it lifts, falls
    away and goes over to another part, [looks, 3]: infinity where it never
    does again."""
    out = np.full((len(looks), len(NEXT)), np.inf, np.float32)
    for i, found in enumerate(events(looks)):
        last = 0
        for at in found:
            out[last:at, i] = (at - np.arange(last, at)) / A_SECOND
            last = at
    return out
