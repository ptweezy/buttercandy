"""Lays songs one after another, as they follow each other when music plays on.

Whether two stretches of music are the same song is known for certain when
both were cut from files: that is what the mind is taught on. A stream is a
few minutes of looks made of pieces of songs, each following the last in one
of the ways music does:

- plays on: a song runs to its end and the next begins, at once or after a
  short silence;
- faded: one fades out while the next fades in;
- skipped: a song is cut off in its middle for the next one's beginning;
- cut: cut off for the middle of another (a radio dial, a mix);
- sought: cut off for another place in the same song. No change of song.
- paused: the song stops, and after a silence goes on from where it was.
  No change of song either.

A song that is broken off is now and then faded out to nothing first, with
no other under it: what follows may be long in coming, or never come.

The first sound of a stream is a song beginning too: to a listener who has
heard nothing yet, or something else until now, it is another song.

With each look goes what is true of it: which song it is of, how far into the
song it falls and how long the song still has to run.
"""

from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np

from looks import A_SECOND, BANDS, BASS_AT, CLASSES, FLUX, HITS, MEASURES, MIDDLES, SEMIS, WHO, WIDTH, Song

# The mind looks at a second of looks, twice a second (mind.py).
EVERY = 10
CHUNK = 20


@dataclass
class Stream:
    looks: np.ndarray
    """Which of the stream's songs each look is of (-1: silence between two)."""
    song: np.ndarray
    """Seconds since the song's first sound, and until the end of its last."""
    into: np.ndarray
    left: np.ndarray
    """Where a song takes over from another, in looks, and from where on that
    is in doubt (a fade's beginning)."""
    changes: list[tuple[int, int]] = field(default_factory=list)
    """Where the same song goes on from another place."""
    seeks: list[int] = field(default_factory=list)
    """Seconds until the song next lifts, falls away and goes over to
    another part, [looks, 3] (hindsight.py); and for how many seconds from
    each look the song goes on being heard, where it is cut off."""
    ahead: np.ndarray | None = None
    known: np.ndarray | None = None
    """Which kinds of instrument are playing, [looks, WHO]: 1, 0, or -1
    where that is not known."""
    who: np.ndarray | None = None
    """Whether all that is known of the stream is where its songs change."""
    only_songs: bool = False


def seconds(rng: np.random.Generator, lo: float, hi: float) -> int:
    return int(rng.uniform(lo, hi) * A_SECOND)


def gained(looks: np.ndarray, db: float) -> np.ndarray:
    """The looks of the same music played `db` louder."""
    out = looks.copy()
    amp = 10.0 ** (db / 20.0)
    out[:, :BANDS] *= amp * amp
    out[:, CLASSES:HITS] *= amp
    out[:, SEMIS:] *= amp
    return out


def faded(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """One stretch of looks fading into another of the same length: powers
    add, a hit is a hit in either, the measures go by whichever is louder."""
    n = len(a)
    turn = (np.arange(n, dtype=np.float32) + 0.5) / n * (np.pi / 2)
    wa, wb = np.cos(turn)[:, None] ** 2, np.sin(turn)[:, None] ** 2
    out = np.empty_like(a)
    out[:, :BANDS] = wa * a[:, :BANDS] + wb * b[:, :BANDS]
    out[:, CLASSES:HITS] = np.sqrt(wa * a[:, CLASSES:HITS] ** 2 + wb * b[:, CLASSES:HITS] ** 2)
    out[:, HITS:MEASURES] = np.maximum(np.sqrt(wa) * a[:, HITS:MEASURES], np.sqrt(wb) * b[:, HITS:MEASURES])
    pa = wa[:, 0] * a[:, :BANDS].sum(1)
    pb = wb[:, 0] * b[:, :BANDS].sum(1)
    share = (pb / np.maximum(pa + pb, 1e-12))[:, None]
    out[:, MEASURES:SEMIS] = (1 - share) * a[:, MEASURES:SEMIS] + share * b[:, MEASURES:SEMIS]
    out[:, SEMIS:] = np.sqrt(wa * a[:, SEMIS:] ** 2 + wb * b[:, SEMIS:] ** 2)
    # (The bass note is a pitch, not a level: the louder one's.)
    out[:, BASS_AT] = np.where(share[:, 0] > 0.5, b[:, BASS_AT], a[:, BASS_AT])
    return out


def altered(s: Song, rng: np.random.Generator) -> Song:
    """The song as another recording of it might be: played a little faster
    or slower, in another key, its sound a little brighter or duller. (So
    that what is learned is how songs go, and not these songs by heart.)"""
    looks, ahead, who, first, last = s.looks, s.ahead, s.who, s.first, s.last
    if rng.random() < 0.5:
        pace = rng.uniform(0.9, 1.1)
        at = np.arange(int((len(looks) - 1) / pace)) * pace
        i = at.astype(np.int64)
        part = (at - i).astype(np.float32)[:, None]
        slow = (1.0 - part) * looks[i] + part * looks[i + 1]
        # (A hit is a hit, not half of one; and a note is the nearer one.)
        slow[:, HITS:MEASURES] = np.maximum(looks[i, HITS:MEASURES], looks[i + 1, HITS:MEASURES])
        near = np.round(at).astype(np.int64)
        slow[:, BASS_AT] = looks[near, BASS_AT]
        looks, ahead = slow, ahead[near] / pace
        who = who[near] if who is not None else None
        first, last = int(np.ceil(first / pace)), min(int(last / pace), len(looks))
    else:
        looks = looks.copy()
    if rng.random() < 0.5:
        up = int(rng.integers(-3, 4))
        looks[:, CLASSES:FLUX] = np.roll(looks[:, CLASSES:FLUX], up, axis=1)
        looks[:, BASS_AT] += up * (looks[:, BASS_AT] > 0)
    if rng.random() < 0.3:
        up = int(rng.choice([-1, 1]))
        bands = np.roll(looks[:, :BANDS], up, axis=1)
        bands[:, 0 if up > 0 else BANDS - 1] = looks[:, 0 if up > 0 else BANDS - 1]
        looks[:, :BANDS] = bands
    return Song(s.name, s.group, looks, first, last, s.loud, ahead, who)


# The bands the analyzer weighs new sound in (grid.rs), in hertz, and which
# of a look's bands lie in each.
NEW_IN = ((30, 150), (150, 400), (400, 1200), (1200, 3500), (3500, 14_000))
IN_BAND = np.stack([(MIDDLES >= lo) & (MIDDLES < hi) for lo, hi in NEW_IN], 1).astype(np.float32)
# How fast the analyzer's trail of the sound follows it: the share of the
# way it is still behind, a hop (analysis.rs); and the hops to a look.
BEHIND, HOPS = 5.0 / 6.0, 10


def leapt(looks: np.ndarray, at: int, begins: bool, rng: np.random.Generator) -> None:
    """Make the looks at `at`, where the music leaps from one place to
    another (or begins, after nothing), what the analyzer makes of such a
    leap. The songs here were each heard alone, from silence: so a song's
    first look holds the new sound of all of it arriving at once, and a
    look from its middle holds none but the music's own. Heard after other
    music, what is new is only what stands above what was sounding; and
    heard after a leap into its middle, all of that is new. (`begins`:
    the look is a song's first.) The leap falls somewhere within the look,
    so the look before has a share in it."""
    look = looks[at]
    before = looks[at - 1] if at > 0 else np.zeros_like(look)
    rise = np.maximum(np.sqrt(look[:BANDS]) - np.sqrt(before[:BANDS]), 0.0) ** 2 @ IN_BAND
    if begins:
        # (Only for the first few hops of the look: by then the analyzer's
        # trail has come down to the new song, and what is new in it is
        # new.)
        whole = look[:BANDS] @ IN_BAND
        look[FLUX:HITS] *= np.sqrt(0.6 + 0.4 * np.clip(rise / np.maximum(whole, 1e-20), 0.0, 1.0))
        return
    # How far into the look the leap falls; what is new there rings on in
    # the analyzer for a few hops, and so into the next look.
    into = rng.uniform(0.0, 0.9)
    look[:FLUX] = into * before[:FLUX] + (1.0 - into) * look[:FLUX]
    hops = (1.0 - into) * HOPS
    all_of = 1.0 / (1.0 - BEHIND**2)
    here = all_of * (1.0 - BEHIND ** (2 * hops))
    look[FLUX:HITS] = np.sqrt(look[FLUX:HITS] ** 2 + rise * here / HOPS)
    if at + 1 < len(looks):
        after = looks[at + 1]
        after[FLUX:HITS] = np.sqrt(after[FLUX:HITS] ** 2 + rise * (all_of - here) / HOPS)


WAYS_ON = (("plays on", 0.6), ("faded", 0.4))
# The longest silence the mind is taught to hear through, in seconds: after
# a longer one the app has it begin again from nothing (`FORGET` in
# src/audio/analysis.rs).
LONGEST = 18
WAYS_OFF = (("skipped", 0.3), ("faded", 0.2), ("cut", 0.2), ("sought", 0.15), ("paused", 0.15))
# How often a song that is broken off is faded out to nothing first (as a
# player or a radio does), and how often the music then stops for good.
FADED_OUT, THEN_STOPS = 0.25, 0.2


def stream(
    songs: list[Song],
    rng: np.random.Generator,
    length: int = 180 * A_SECOND,
    way: str | None = None,
    alter: bool = False,
) -> Stream:
    """A stream of `length` looks. `way` asks for every change to be of one
    kind (to measure by; "fades away": one song, faded out to nothing, and
    then silence); left out, they are mixed as WAYS has them. With `alter`,
    each song is altered a little (see `altered`): for teaching."""
    out = Stream(
        np.zeros((length, WIDTH), np.float32),
        np.full(length, -1, np.int32),
        np.zeros(length, np.float32),
        np.zeros(length, np.float32),
    )
    out.ahead = np.full((length, 3), np.inf, np.float32)
    out.who = np.full((length, WHO), -1, np.int8)
    cuts = [length]
    by_group: dict[str, list[Song]] = {}
    for s in songs:
        by_group.setdefault(s.group, []).append(s)

    def pick(but: Song | None) -> Song:
        # Often the next song is of the same album: the hardest to tell apart.
        if but is not None and rng.random() < 0.3 and len(by_group[but.group]) > 1:
            pool = by_group[but.group]
        else:
            pool = songs
        # (Another song than the last, where there is one.)
        for _ in range(20):
            s = pool[rng.integers(len(pool))]
            if s is not but:
                break
        return s

    # Half the time the songs are all brought to one loudness, as players
    # that even out the volume do; else each is as loud as its file is.
    evened = rng.random() < 0.5
    t, number = 0, -1
    # The song last heard (as it was heard, altered or not), and as picked.
    last: Song | None = None
    plain: Song | None = None
    last_end, ran_out, faded_out = 0, False, False
    while t < length:
        # (Now and then the music stops for good where a song ends or is
        # faded out, and the rest is silence.)
        if way is None and (ran_out or faded_out) and rng.random() < (THEN_STOPS if faded_out else 0.06):
            break
        if way == "fades away" and last is not None:
            break
        if last is None:
            how = "first"
        elif way is not None:
            how = way
        else:
            ways = WAYS_ON if ran_out or faded_out else WAYS_OFF
            how = ways[rng.choice(len(ways), p=[p for _, p in ways])][0]
        if how == "sought" and last.last - last.first < 60 * A_SECOND:
            how = "skipped"
        if how not in ("sought", "paused"):
            plain = pick(plain)
            s = altered(plain, rng) if alter else plain
        else:
            s = last
        span = s.last - s.first

        # Where in the song the piece begins, and where it ends.
        if way == "plays on":
            runs_out = True
        elif way in ("skipped", "cut", "sought", "paused", "fades away"):
            runs_out = False
        else:
            runs_out = rng.random() < 0.5
        if how in ("plays on", "skipped") or (how == "faded" and rng.random() < 0.8):
            begin = s.first
        elif how == "sought":
            while True:
                begin = s.first + int(rng.integers(max(1, span - 15 * A_SECOND)))
                if abs(begin - last_end) > 20 * A_SECOND:
                    break
        elif how == "paused":
            begin = last_end
        elif how == "first" and rng.random() < 0.3:
            begin = s.first
        else:
            begin = s.first + int(rng.integers(max(1, span - 15 * A_SECOND)))
        if runs_out:
            if how in ("first", "cut", "sought"):
                begin = max(begin, s.last - seconds(rng, 20, 150))
            end = s.last
        else:
            end = min(begin + seconds(rng, 15, 90), s.last)
            runs_out = end == s.last
        if end - begin < A_SECOND:
            # (A song paused at its very end: the next one plays on.)
            how, plain = "plays on", pick(plain)
            s = altered(plain, rng) if alter else plain
            begin, end, runs_out = s.first, s.last, True
        piece = gained(s.looks[begin:end], rng.uniform(-3, 3) - (s.loud + 20.0 if evened else 0.0))
        # (Broken off, it is now and then faded out to nothing first. A
        # fade with no other song under it is not yet another song.)
        faded_out = not runs_out and (way == "fades away" or (way is None and rng.random() < FADED_OUT))
        if faded_out:
            over = min(seconds(rng, 1, 10), len(piece) // 2)
            amp = (1.0 - (np.arange(over, dtype=np.float32) + 0.5) / max(over, 1)) ** rng.uniform(1.0, 2.0)
            tail = piece[len(piece) - over :]
            tail[:, :BANDS] *= (amp * amp)[:, None]
            tail[:, CLASSES:MEASURES] *= amp[:, None]

        # Where it falls in the stream.
        at = t
        if how == "faded":
            over = min(seconds(rng, 1, 12), len(piece) // 2, (t - out.changes[-1][0] if out.changes else t) // 2)
            if over >= A_SECOND // 2:
                at = t - over
                piece[:over] = faded(out.looks[at:t], piece[:over])
                out.changes.append((at + over // 2, at))
            else:
                out.changes.append((at, at))
        elif how == "plays on":
            # (Mostly straight on or after a moment; now and then after a
            # long silence, so that a song's ending is not taken for the
            # next one's beginning: there may be none.)
            if rng.random() < 0.5:
                at = t + (seconds(rng, 0, 1.5) if rng.random() < 0.75 else seconds(rng, 1.5, LONGEST))
            if at >= length:
                break
            # (The silence between two songs is still the song before.)
            out.changes.append((at, at))
        elif how in ("skipped", "cut", "first"):
            # (Now and then after a silence: the music was stopped first.)
            if how != "first" and rng.random() < 0.25:
                at = t + (seconds(rng, 0.3, 4) if rng.random() < 0.8 else seconds(rng, 4, LONGEST))
            if at >= length:
                break
            out.changes.append((at, at))
        elif how == "sought":
            out.seeks.append(at)
        elif how == "paused":
            at = t + (seconds(rng, 0.5, 8) if rng.random() < 0.75 else seconds(rng, 8, LONGEST))
            if at >= length:
                break
            out.seeks.append(at)
        if how not in ("sought", "paused"):
            number += 1
        if last is not None and not ran_out:
            cuts.append(at)

        n = min(len(piece), length - at)
        # (Where a fade is, the song that is fading stays the song until the
        # fade's middle.)
        keep = (out.changes[-1][0] - at) if how == "faded" and out.changes[-1][0] > at else 0
        out.looks[at : at + n] = piece[:n]
        if how != "faded" and n > 0:
            leapt(out.looks[: at + n], at, begin == s.first, rng)
        where = np.arange(keep, n)
        out.song[at + keep : at + n] = number
        out.into[at + keep : at + n] = (begin + where - s.first) / A_SECOND
        out.left[at + keep : at + n] = (s.last - begin - where) / A_SECOND
        out.ahead[at + keep : at + n] = s.ahead[begin + keep : begin + n]
        if s.who is not None:
            out.who[at + keep : at + n] = s.who[begin + keep : begin + n]
        if how == "faded":
            # (While two songs sound at once, who is playing is anyone's guess.)
            out.who[at:t] = -1
        t = at + n
        last, last_end, ran_out = s, end, runs_out

    # How long each look's song goes on being heard: to where it is cut off.
    cuts = np.array(sorted(set(cuts)))
    at = np.arange(length)
    out.known = ((cuts[np.searchsorted(cuts, at, side="right").clip(max=len(cuts) - 1)] - at) / A_SECOND).astype(np.float32)

    out.looks = played(out.looks, rng)
    return out


def played(looks: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    """The looks of a whole stream as they would be were it played louder
    or quieter, as the volume is set; through another pair of speakers (a
    tilt of the spectrum, the same throughout); and, more often than not,
    with nothing above some pitch, as a stream that is squeezed to save
    bytes has: where each file's own squeezing cuts off says which file it
    is, and is nothing to tell a song by. (Not far quieter than music is
    kept: the analyzer leaves the faintest notes out, as a plain scaling
    here would not.)"""
    looks = gained(looks, rng.uniform(-15, 3))
    tilt = rng.uniform(-4, 4)
    looks[:, :BANDS] *= 10.0 ** (tilt * (np.arange(BANDS, dtype=np.float32) / (BANDS - 1) - 0.5) / 10.0)
    if rng.random() < 0.7:
        looks[:, :BANDS][:, MIDDLES > rng.uniform(10_000, 15_000)] *= 1e-4
    return looks


# How little power in a look counts as silence.
SILENT = 1e-8
# A change counts as told from this long after it to this long (seconds), and
# for a while either side of that it is neither here nor there.
TOLD_FROM, TOLD_TO, TOLD_PAST = 0.75, 5.0, 8.0
# The song is ending when it has this long left, or less (seconds).
ENDING = (5.0, 10.0, 20.0)
# What the music does next is told when it is this near (seconds); a little
# further off than that it is neither here nor there.
SOON, SOON_PAST = 4.0, 6.0
# A kind of instrument is playing in a chunk when it sounds for this much of
# it; for less than that, it is neither here nor there.
PLAYS = 0.3
ANSWERS = 8 + WHO


def marks(s: Stream) -> tuple[np.ndarray, np.ndarray]:
    """What the mind should say after each chunk of a stream, and how much
    each answer counts: [chunks, ANSWERS] each. The answers: another song
    has just begun; the song ends within 5, 10 and 20 seconds; how far
    through it is; that within a few seconds the music lifts, falls away,
    goes over to another part; and which kinds of instrument are playing."""
    chunks = (len(s.looks) - CHUNK) // EVERY + 1
    end = np.arange(chunks) * EVERY + CHUNK
    want = np.zeros((chunks, ANSWERS), np.float32)
    count = np.ones((chunks, ANSWERS), np.float32)
    for at, doubt in s.changes:
        a, b, c = at + int(TOLD_FROM * A_SECOND), at + int(TOLD_TO * A_SECOND), at + int(TOLD_PAST * A_SECOND)
        # (A song that began before the stream did is told at its first sound.)
        a = min(a, CHUNK) if at == 0 else a
        count[(end > doubt) & (end < a), 0] = 0
        count[(end > b) & (end <= c), 0] = 0
        want[(end >= a) & (end <= b), 0] = 1
    for at in s.seeks:
        # (The same song from another place, or going on after a silence,
        # is the best lesson in what a change of song is not.)
        count[(end >= at + int(TOLD_FROM * A_SECOND)) & (end <= at + int(TOLD_PAST * A_SECOND)), 0] = 3
    song, into, left = s.song[end - 1], s.into[end - 1], s.left[end - 1]
    for i, within in enumerate(ENDING):
        want[:, 1 + i] = left <= within
    want[:, 4] = into / np.maximum(into + left, 1.0)
    ahead, known = s.ahead[end - 1], s.known[end - 1]
    for i in range(ahead.shape[1]):
        want[:, 5 + i] = ahead[:, i] <= SOON
        count[(ahead[:, i] > SOON) & (ahead[:, i] <= SOON_PAST), 5 + i] = 0
        # (Where the song is cut off first, there is no knowing.)
        count[(ahead[:, i] > known) & (known < SOON_PAST), 5 + i] = 0
    count[song < 0, 1:8] = 0
    # Who is playing: over the chunk's looks.
    sounding = np.concatenate([np.zeros((1, WHO)), np.cumsum(s.who == 1, 0)])
    unknown = np.concatenate([np.zeros((1, WHO)), np.cumsum(s.who < 0, 0)])
    share = (sounding[end] - sounding[end - CHUNK]) / CHUNK
    want[:, 8:] = share >= PLAYS
    count[:, 8:] = ((unknown[end] - unknown[end - CHUNK]) == 0) & ((share == 0) | (share >= PLAYS))
    # (Nothing is said of another song while nothing sounds: a song's
    # ending is not the next one's beginning.)
    silent = s.looks[end - 1, :BANDS].sum(1) <= SILENT
    count[silent & (want[:, 0] == 0), 0] *= 2
    if s.only_songs:
        count[:, 1:] = 0
    return want, count
