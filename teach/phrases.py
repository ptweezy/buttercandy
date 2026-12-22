"""Where each moment of a song is in its lines of four, eight and sixteen
bars, from where its bars and its parts were marked: the truth that a net or
a setting that follows phrases is taught or fitted on.

A phrase is counted in bars from the start of the part it is in, and starts
again at each part. So within a part of eight bars the place of four runs
0, 1, 2, 3, 0, 1, 2, 3, and the place of eight 0 to 7; a moment halfway
through the third bar is at 2.5. The place is known only where it can be
counted:

- the part begins on a bar's first beat (within a quarter of its own first
  bar), and ends on one (within a quarter of its own last bar): where the
  next part begins, or where the song's last bar ends;
- its length in bars is a whole number of fours (for the place of four),
  of eights or of sixteens: a part of six bars, or of eight and a one-bar
  link, has no place of four;
- the marks kept the beat and the bar all through it: each of its bars has
  two to seven beats, and no beat is lost for longer than `LONGEST`
  (marks.py's own rules);
- its bars have three or four marked beats (`METERS`), as the grid's bars
  do: at least half of them have one such count and no other count is as
  common, none is more than a beat longer or shorter than that, and all of
  them together have within a beat of as many beats as that many bars of
  it would. A beat lost or added, or one bar 1 marked a beat late, leaves
  the count of bars right; but where the marks count bars of two beats, or
  of six, or lose or gain beats that do not even out, a place counted in
  their bars would be in other bars than the grid's.

The bars are the marks' bars, at the marks' beat. Nothing here checks that
the grid hears the beat at the same level, not at half or twice its pace;
whatever holds the grid's bars against these places must check that
(`bar_lengths` gives the marked bar's length at any moment).

Each part as marked is a part here, so two choruses in a row are two
phrases counted apart, as the form net is taught that the song went over
to another part between them. Where nothing is known the place is -1.

The songs that may teach, and their marks:

  music  the private collection: bars by Beat This! (`marks/beats`), parts
         by All-In-One (`marks/parts`), which marks only parts here
  fma    the Free Music Archive's songs, marked the same way (`marks/*/fma`)
  aam    AAM's songs: every beat and part as their makers wrote them down
         (`aam/annotations`), all in four; its parts are 4, 6, 8, 12 or 16
         bars long, about as often each, and a net taught on them is not to
         learn that from them (`aam_weights`, `weights`)

  python teach/phrases.py --sets music fma aam --out songs.tsv
  python teach/phrases.py --sets music fma aam --sides
  python teach/phrases.py --check
  python teach/phrases.py --song "fma/000/000614.mp3"

The first counts what is known of each set (and writes a line a song to
`--out`); `--sides` also holds each song's places against what is written
beside its looks (the bar of `.pulse`, the changes of part of `.form`) and,
for AAM, against its own count of each part's bars; `--check` tries the
counting on made-up songs; `--song` shows one song part by part. Nothing is
written beside the looks: a teaching script asks `known` for a song's
places as it reads the song.
"""

from __future__ import annotations

import argparse
import collections
import os
import re
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, field

import numpy as np

import aam as aam_marks
import marks
from looks import A_SECOND

# The lines a place is counted to: four bars, eight and sixteen.
LINES = (4, 8, 16)
# A part begins on a bar's first beat if it is within this share of the bar
# of it.
NEAR = 0.25
# A marking net's beats this far apart lose the beat between them, and a bar
# of fewer beats or more than these is no bar (marks.py).
LONGEST = marks.LONGEST
BARS = marks.BARS
# How many beats a bar has as the app's grid counts (grid.rs, `choose_bars`).
METERS = (3, 4)
# Two of AAM's beats this close are one.
TWICE = 0.01
# The kinds of part, numbered as marks.py numbers them; AAM's parts are of
# none (0).
KINDS = marks.KINDS
# The lengths of AAM's parts that count in fours, which `aam_weights` weighs.
WEIGHED = (4, 8, 12, 16)
UNKNOWN = -1.0


@dataclass
class Bars:
    """A song's bars: where each begins and how many beats it has. The last
    line ends the last bar."""

    lines: np.ndarray
    """Each bar's first beat, in seconds, and where the last bar ends."""
    beats: np.ndarray
    """How many beats each bar has."""
    sound: np.ndarray
    """Whether each bar can be counted: two to seven beats, none lost."""

    def at(self, x: float, after: bool) -> int | None:
        """The line a part's edge `x` is on, within a quarter of the part's
        own bar there (the bar after the line for a start, `after`; the bar
        before it for an end), so that a long gap in the beats on the far
        side of the line lends no room; None if it is on none."""
        if len(self.lines) < 2:
            return None
        i = int(np.argmin(np.abs(self.lines - x)))
        bar = i if after else i - 1
        if not 0 <= bar < len(self.lines) - 1:
            return None
        return i if abs(self.lines[i] - x) <= NEAR * (self.lines[bar + 1] - self.lines[bar]) else None


@dataclass
class Part:
    """A marked part of a song, as it lies on the song's bars."""

    start: float
    end: float
    kind: int
    """As marks.py numbers them (0 for AAM's)."""
    mark: str
    """What the marks call it: All-In-One's word, or AAM's letter."""
    first: int | None = None
    """The line it begins on, if it begins on one."""
    bars: int | None = None
    """Its length in whole bars, if it ends on a line too."""
    sound: bool = False
    """Whether all of its bars can be counted."""
    steady: bool = False
    """Whether its bars are bars as the grid counts them (`METERS`)."""

    def counted(self, line: int) -> bool:
        """Whether places are counted to lines of `line` bars in it."""
        return self.first is not None and self.bars is not None and self.sound and self.steady and self.bars % line == 0


@dataclass
class Song:
    name: str
    bars: Bars
    parts: list[Part] = field(default_factory=list)


def bars_of(when: np.ndarray, first: np.ndarray) -> Bars:
    """The bars of a song from its beats (`when`, in seconds) and which of
    them begin a bar (`first`). After the last first beat one more bar is
    laid, as long as the bar before it, if the beats go on through it."""
    when = np.asarray(when, np.float64)
    at = np.flatnonzero(np.asarray(first, bool))
    if len(at) < 2:
        return Bars(np.zeros(0), np.zeros(0, np.int64), np.zeros(0, bool))
    lines = list(when[at])
    beats = [int(n) for n in np.diff(at)]
    gaps = np.diff(when)
    lost = [bool(gaps[a:b].max() > LONGEST) for a, b in zip(at[:-1], at[1:])]
    last, per = int(at[-1]), beats[-1]
    if len(when) - 1 - last >= per - 1 and per >= BARS[0]:
        lines.append(lines[-1] + (lines[-1] - lines[-2]))
        beats.append(per)
        lost.append(bool(gaps[last : last + per - 1].max(initial=0.0) > LONGEST))
    beats_ = np.array(beats, np.int64)
    sound = (beats_ >= BARS[0]) & (beats_ <= BARS[1]) & ~np.array(lost, bool)
    return Bars(np.array(lines), beats_, sound)


def laid(bars: Bars, parts: list[Part]) -> list[Part]:
    """The parts, each with the lines it begins and ends on."""
    for part in parts:
        a, b = bars.at(part.start, after=True), bars.at(part.end, after=False)
        part.first, part.bars, part.sound, part.steady = a, None, False, False
        if a is not None and b is not None and b > a:
            part.bars = b - a
            part.sound = bool(bars.sound[a:b].all())
            part.steady = steady(bars.beats[a:b])
    return parts


def steady(beats: np.ndarray) -> bool:
    """Whether bars of these many beats are bars of the grid's size: at
    least half of them have one count of `METERS` and no other count is as
    common (so which count it is does not hang on the order of the bars),
    none is more than a beat off it, and together they are within a beat of
    as many beats as that many bars of it would have, so that the count of
    bars comes out right."""
    ranked = collections.Counter(beats.tolist()).most_common(2)
    usual, most = ranked[0]
    return (
        usual in METERS
        and (len(ranked) == 1 or most > ranked[1][1])
        and 2 * most >= len(beats)
        and bool(np.all(np.abs(beats - usual) <= 1))
        and abs(int(beats.sum()) - usual * len(beats)) <= 1
    )


def in_order(rows: list[tuple[float, int, int]]) -> list[tuple[float, int, int]]:
    """AAM's beats (when, bar, beat of the bar), as its files have them, with
    those it wrote on past a part's end left out: it writes a part's beats
    on into the next part's time (its 13th bar of 12, say), and then the
    next part's own from where that begins."""
    out: list[tuple[float, int, int]] = []
    for row in rows:
        while out and out[-1][0] >= row[0] - TWICE:
            out.pop()
        out.append(row)
    return out


def beats_music(path: str) -> tuple[np.ndarray, np.ndarray]:
    """A `.beats` file of Beat This!'s: each beat, and whether it begins a
    bar."""
    rows = []
    with open(path) as f:
        for line in f:
            words = line.split()
            if len(words) == 2:
                rows.append((float(words[0]), int(float(words[1])) == 1))
    return np.array([r[0] for r in rows], np.float64), np.array([r[1] for r in rows], bool)


def parts_music(path: str) -> list[Part]:
    """A `.parts` file of All-In-One's: the parts of a song (not the silence
    before the music and after it)."""
    out = []
    with open(path) as f:
        for line in f:
            words = line.split()
            if len(words) == 3 and words[2] in KINDS:
                out.append(Part(float(words[0]), float(words[1]), KINDS[words[2]], words[2]))
    return out


def aam_rows(path: str) -> list[tuple[float, int, int]]:
    """An AAM `_beatinfo.arff`: each beat, its bar counted from 1 in each
    part, and which beat of the bar it is (from 1), in order of time."""
    return sorted(in_order([(float(r[0]), int(r[1]), int(r[2])) for r in aam_marks.rows_of(path)]))


def beats_aam(path: str) -> tuple[np.ndarray, np.ndarray]:
    """An AAM `_beatinfo.arff`: each beat, and whether it begins a bar."""
    rows = aam_rows(path)
    return np.array([r[0] for r in rows], np.float64), np.array([r[2] == 1 for r in rows], bool)


def parts_aam(path: str) -> list[Part]:
    """An AAM `_segments.arff`: its parts, each until the next (the last row
    is where the song ends)."""
    rows = [(float(r[0]), r[1]) for r in aam_marks.rows_of(path)]
    return [Part(a, b, 0, mark) for (a, mark), (b, _) in zip(rows, rows[1:]) if b > a]


def places(song: Song, t: np.ndarray) -> np.ndarray:
    """The place of each moment `t` (seconds) in its lines of four, eight and
    sixteen bars (`LINES`), with the share of its bar gone by: a row a
    moment, -1 where it is not known."""
    t = np.asarray(t, np.float64)
    out = np.full((len(t), len(LINES)), UNKNOWN, np.float32)
    lines = song.bars.lines
    if len(lines) < 2:
        return out
    bar = np.searchsorted(lines, t, side="right") - 1
    inside = (bar >= 0) & (bar < len(lines) - 1)
    bar = np.clip(bar, 0, len(lines) - 2)
    gone = (t - lines[bar]) / (lines[bar + 1] - lines[bar])
    for j, line in enumerate(LINES):
        # The first bar of the counted part each bar is in.
        begun = np.full(len(lines) - 1, -1, np.int64)
        for part in song.parts:
            if part.counted(line):
                begun[part.first : part.first + part.bars] = part.first
        known = inside & (begun[bar] >= 0)
        place = np.mod(bar[known] - begun[bar[known]] + gone[known], line).astype(np.float32)
        # (A moment a hair before a line rounds up to it in float32: it
        # stays in the bar it is in, below the line.)
        out[known, j] = np.minimum(place, np.nextafter(np.float32(line), np.float32(0)))
    return out


def bar_lengths(song: Song, t: np.ndarray) -> np.ndarray:
    """The length in seconds of the marked bar each moment `t` lies in (-1
    outside the bars). A fit or a measure that holds the grid's own bars
    against `places` leaves out the bars where the grid's bar is not about
    as long as this one: there the grid hears the beat at half or twice the
    marks' pace, or the bar in other beats, and counts other bars."""
    t = np.asarray(t, np.float64)
    out = np.full(len(t), UNKNOWN, np.float32)
    lines = song.bars.lines
    if len(lines) < 2:
        return out
    bar = np.searchsorted(lines, t, side="right") - 1
    inside = (bar >= 0) & (bar < len(lines) - 1)
    out[inside] = (lines[bar[inside] + 1] - lines[bar[inside]]).astype(np.float32)
    return out


def phrase_of(song: Song, looks: int) -> np.ndarray:
    """`places` of each of `looks` looks, each of the moment it ends, as
    truth.py's are."""
    return places(song, (np.arange(looks) + 1.0) / A_SECOND)


def song_of(name: str, beats: str, parts: str) -> Song:
    """A song, its parts laid on its bars (an AAM song if `name` begins
    with `aam/`)."""
    if name.startswith("aam/"):
        when, first = beats_aam(beats)
        found = parts_aam(parts)
    else:
        when, first = beats_music(beats)
        found = parts_music(parts)
    bars = bars_of(when, first)
    return Song(name, bars, laid(bars, found))


def looks_in(path: str) -> int:
    """How many looks a `.looks` file holds (0 if there is none)."""
    try:
        with open(path, "rb") as f:
            return int(np.frombuffer(f.read(16)[12:16], "<u4")[0])
    except (OSError, IndexError, ValueError):
        return 0


def with_masks(found: np.ndarray) -> np.ndarray:
    """Places as a lesson keeps them: the places of four, eight and sixteen
    (-1 where not known), then 1 where each is known and 0 where it is not.
    lessons.cut and lessons.begun fill 0 past a piece's end and in the hush
    before it, and a teaching script's own lead of silence is best laid as
    0 too; 0 is a real place (a line's first bar), but in the masks it is
    "not known". So a lesson weighs by the masks, never by place >= 0."""
    return np.concatenate([found, (found >= 0).astype(np.float32)], axis=1)


def known(teach: str, looks_path: str) -> np.ndarray | None:
    """The places of every look of a song written under `<teach>/looks`
    (`phrase_of`), from its marks, with their masks (`with_masks`): a row
    of six a look. None if it has no marks."""
    rel = os.path.relpath(looks_path, os.path.join(teach, "looks"))
    m = re.fullmatch(r"aam/([^/]+)/(\d{4})_mix\.flac\.looks", rel)
    if m:
        base = os.path.join(teach, "aam", "annotations", m.group(1), m.group(2))
        name, beats, parts = f"aam/{m.group(2)}", base + "_beatinfo.arff", base + "_segments.arff"
    else:
        name = rel[: -len(".looks")]
        if name.startswith("music/"):
            name = name[len("music/") :]
        elif name.endswith(".flac"):
            # (The looks of an FMA song are of its decoded copy.)
            name = name[: -len(".flac")]
        beats = os.path.join(teach, "marks", "beats", name + ".beats")
        parts = os.path.join(teach, "marks", "parts", name + ".parts")
    if not (os.path.exists(beats) and os.path.exists(parts)):
        return None
    return with_masks(phrase_of(song_of(name, beats, parts), looks_in(looks_path)))


def held(teach: str) -> set[str]:
    """The songs of the private collection that are kept to measure by
    (`held.txt`, named as under `marks`): no lesson or fit of the phrase
    follower uses them."""
    with open(os.path.join(teach, "held.txt")) as f:
        return {line.strip() for line in f if line.strip() and not line.startswith("#")}


def teaching(teach: str, songs: list[tuple[str, str]]) -> set[str]:
    """Of the private collection, (name, looks path), the songs a lesson would
    teach on: not held.txt's, and not the tenth that lessons.halves keeps back
    of the rest (in order of their looks). A lesson that splits its pieces
    itself passes its own taught songs instead."""
    out = held(teach)
    rest = sorted((looks, name) for name, looks in songs if name not in out and os.path.exists(looks))
    kept = {name for _, name in rest[9::10]}
    return {name for _, name in rest if name not in kept}


def lengths_of(song: Song) -> list[int]:
    """The lengths in bars of a song's parts that are counted in fours."""
    return [p.bars for p in song.parts if p.counted(LINES[0]) and p.bars is not None]


def aam_weights(music: list[int], aam: list[int]) -> dict[int, float]:
    """How much an AAM part of each length in `WEIGHED` counts: as often as
    a part of its length is in the private collection (`music`, the lengths
    of its parts counted in fours) against how often it is among AAM's, so
    that the lengths AAM's parts run to are not learned from it; scaled so
    that a bar of AAM counts 1 on the whole. `music` is to hold only the
    songs the lesson or fit is taught on (`teaching`): never held.txt's,
    nor those a lesson keeps back to check by."""
    ours = collections.Counter(n for n in music if n in WEIGHED)
    theirs = collections.Counter(n for n in aam if n in WEIGHED)
    raw = {n: (ours[n] / sum(ours.values())) / (theirs[n] / sum(theirs.values())) for n in WEIGHED if theirs[n] and ours[n]}
    bars = sum(n * theirs[n] for n in raw)
    return {n: w * bars / sum(raw[k] * k * theirs[k] for k in raw) for n, w in raw.items()}


def weights(song: Song, by_length: dict[int, float], looks: int) -> np.ndarray:
    """How much each look of an AAM song counts in a lesson (`aam_weights`);
    0 for looks of no part counted in fours, or of a length not weighed."""
    out = np.zeros(looks, np.float32)
    t = (np.arange(looks) + 1.0) / A_SECOND
    lines = song.bars.lines
    for part in song.parts:
        if part.counted(LINES[0]) and part.bars in by_length:
            out[(t >= lines[part.first]) & (t < lines[part.first + part.bars])] = by_length[part.bars]
    return out


# --- The sets ---------------------------------------------------------------

SETS = ("music", "fma", "aam")
# Folders under marks/ that hold sets other than the private collection.
OTHERS = ("fma", "78s", "musopen", "musopen-dvd", "marine-band")


def marked(teach: str, name: str) -> list[tuple[str, str, str, str]]:
    """The songs of a set with both marks, in order of name: (name, beats,
    parts, looks), the looks' path whether they are written or not."""
    out = []
    if name == "aam":
        found: dict[str, dict[str, str]] = {}
        for dir, _, files in os.walk(os.path.join(teach, "aam", "annotations")):
            for file in files:
                m = re.fullmatch(r"(\d{4})_(beatinfo|segments)\.arff", file)
                if m:
                    found.setdefault(m.group(1), {})[m.group(2)] = os.path.join(dir, file)
        for number, of in sorted(found.items()):
            if len(of) == 2:
                folder = os.path.basename(os.path.dirname(of["beatinfo"]))
                looks = os.path.join(teach, "looks", "aam", folder, f"{number}_mix.flac.looks")
                out.append((f"aam/{number}", of["beatinfo"], of["segments"], looks))
        return out
    parts_root = os.path.join(teach, "marks", "parts")
    for dir, _, files in os.walk(parts_root):
        rel_dir = os.path.relpath(dir, parts_root)
        top = rel_dir.split(os.sep)[0]
        if (name == "fma") != (top == "fma") or (name == "music" and top in OTHERS):
            continue
        for file in files:
            if not file.endswith(".parts"):
                continue
            rel = os.path.normpath(os.path.join(rel_dir, file[: -len(".parts")]))
            beats = os.path.join(teach, "marks", "beats", rel + ".beats")
            if not os.path.exists(beats):
                continue
            looks = os.path.join(teach, "looks", rel + ".flac.looks") if name == "fma" else os.path.join(teach, "looks", "music", rel + ".looks")
            out.append((rel, beats, os.path.join(dir, file), looks))
    return sorted(out)


# --- What is known of each set ------------------------------------------------


def tally(job: tuple[str, str, str, str, bool]) -> tuple[dict, str, list[int]]:
    """What is known of one song: counts for its set's tally, a line for
    `--out`, and the lengths of its parts counted in fours."""
    name, beats, parts, looks, sides = job
    c: collections.Counter = collections.Counter()
    try:
        song = song_of(name, beats, parts)
    except (OSError, ValueError, IndexError):
        c["unread"] += 1
        return dict(c), "", []
    lines, found = song.bars.lines, song.parts
    c["songs"] += 1
    c["no bars"] += len(lines) < 2
    c["parts"] += len(found)
    # The time the music fills: from its first part's start to its last's end.
    music = found[-1].end - found[0].start if found else 0.0
    c["music s"] += music
    for p in found:
        if len(lines):
            c["start within 0.1 s"] += bool(np.min(np.abs(lines - p.start)) <= 0.1)
        c["start on a line"] += p.first is not None
        c["whole bars"] += p.bars is not None
        c["sound"] += p.bars is not None and p.sound
        c["steady"] += p.bars is not None and p.sound and p.steady
        if p.first is not None and p.bars is not None:
            c[f"length {min(p.bars, 33)}"] += 1
        for line in LINES:
            if p.counted(line):
                c[f"parts {line}"] += 1
                c[f"s {line}"] += lines[p.first + p.bars] - lines[p.first]
    c["any 4"] += any(p.counted(LINES[0]) for p in found)
    # The line moves where a counted part begins off the line that the
    # counted part before it would have gone on with.
    for line in (4, 8):
        at = [p.first for p in found if p.counted(line)]
        c[f"follow {line}"] += max(len(at) - 1, 0)
        c[f"moves {line}"] += sum((b - a) % line != 0 for a, b in zip(at, at[1:]))
        c[f"from first {line}"] += sum((b - at[0]) % line == 0 for b in at[1:])
    if sides:
        beside(song, looks, c)
    share = [c[f"s {line}"] / music if music else 0.0 for line in LINES]
    row = "\t".join(
        [name, str(max(len(lines) - 1, 0)), f"{music:.1f}", str(len(found))]
        + [str(c[f"parts {line}"]) for line in LINES]
        + [f"{s:.3f}" for s in share]
        + [str(c["moves 4"]), str(c["moves 8"]), "1" if os.path.exists(looks) else "0"]
    )
    return dict(c), row, lengths_of(song)


def beside(song: Song, looks: str, c: collections.Counter) -> None:
    """Holds a song's places against what marks.py and aam.py wrote beside
    its looks from the same marks: the bar of `.pulse`, and the changes of
    part of `.form`."""
    count = looks_in(looks)
    base = looks[: -len(".looks")]
    if not count or not os.path.exists(base + ".pulse"):
        return
    c["beside"] += 1
    ours = phrase_of(song, count)
    c["places"] += int((ours >= 0).sum())
    c["places on a line"] += int(sum((ours[:, j] >= line).sum() for j, line in enumerate(LINES)))
    pulse = np.fromfile(base + ".pulse", np.float32).reshape(-1, 4)[:count]
    n = min(len(ours), len(pulse))
    # Ours goes on evenly in time from one first beat to the next, the
    # pulse's from beat to beat: where both know the bar they should
    # hardly differ.
    both = (ours[:n, 0] >= 0) & (pulse[:n, 1] >= 0)
    if both.any():
        off = np.abs(np.mod(ours[:n, 0][both], 1.0) - pulse[:n, 1][both])
        off = np.minimum(off, 1.0 - off)
        c["pulse looks"] += int(both.sum())
        c["pulse off 0.02"] += int((off > 0.02).sum())
        c["pulse off 0.1"] += int((off > 0.1).sum())
    if not os.path.exists(base + ".form"):
        return
    # A counted part's start is a change of part in the form (but for the
    # song's first part, which comes after no other).
    since = np.fromfile(base + ".form", np.float32).reshape(-1, 3)[:count, 1]
    for p in song.parts[1:]:
        i = int(np.ceil(p.start * A_SECOND - 1.0 - 1e-6))
        if p.counted(LINES[0]) and 0 <= i < len(since):
            c["form starts"] += 1
            c["form starts told"] += bool(since[i] < 0.1)


def aam_beside(job: tuple[str, str, str]) -> dict:
    """AAM counts the bars of each part from 1: at each bar's first beat the
    places counted here from the beats' times must say the same, and each
    part must be as long as AAM counts it."""
    name, beats, parts = job
    c: collections.Counter = collections.Counter()
    song = song_of(name, beats, parts)
    rows = aam_rows(beats)
    when = np.array([r[0] for r in rows])
    bar = np.array([r[1] for r in rows])
    keep = np.array([r[2] == 1 for r in rows], bool)
    ours = places(song, when[keep] + 1e-4)
    theirs = bar[keep] - 1
    for j, line in enumerate(LINES):
        has = ours[:, j] >= 0
        c[f"aam bars {line}"] += int(has.sum())
        c[f"aam agree {line}"] += int((np.floor(ours[has, j] + 1e-6) == np.mod(theirs[has], line)).sum())
    for p in song.parts:
        if p.bars is not None:
            inside = (when >= p.start - 1e-6) & (when < p.end - TWICE)
            c["aam parts"] += 1
            c["aam length agrees"] += bool(inside.any() and bar[inside].max() == p.bars)
    return dict(c)


def summary(teach: str, sets: list[str], out: str | None, sides: bool) -> None:
    rows = []
    # Each song's lengths of parts counted in fours, by set: (name, looks, lengths).
    lengths: dict[str, list[tuple[str, str, list[int]]]] = {}
    for name in sets:
        found = marked(teach, name)
        c: collections.Counter = collections.Counter()
        lengths[name] = []
        with ProcessPoolExecutor(8) as pool:
            jobs = [(n, b, p, lk, sides) for n, b, p, lk in found]
            for (song, _, _, looks, _), (counts, row, of) in zip(jobs, pool.map(tally, jobs, chunksize=32)):
                c.update(counts)
                lengths[name].append((song, looks, of))
                if row:
                    rows.append(name + "\t" + row)
            if sides and name == "aam":
                for counts in pool.map(aam_beside, [(n, b, p) for n, b, p, _ in found], chunksize=32):
                    c.update(counts)
        say(name, c)
    if "music" in lengths and "aam" in lengths:
        taught = teaching(teach, [(song, looks) for song, looks, _ in lengths["music"]])
        music = [n for song, _, of in lengths["music"] if song in taught for n in of]
        aam = [n for _, _, of in lengths["aam"] for n in of]
        print(f"parts counted in fours, of 4, 8, 12 and 16 bars (the private collection's: the {len(taught)} songs a lesson would teach on):")
        for name, of in (("music", music), ("aam", aam)):
            n = collections.Counter(x for x in of if x in WEIGHED)
            print(f"  {name:6}" + "  ".join(f"{k}: {100 * n[k] / max(sum(n.values()), 1):.1f}%" for k in WEIGHED))
        w = aam_weights(music, aam)
        print("  so a part of AAM's counts " + "  ".join(f"{k}: {v:.3f}" for k, v in w.items()) + " (a bar 1 on the whole)")
    if out:
        with open(out, "w") as f:
            f.write("set\tsong\tbars\tmusic_s\tparts\tparts4\tparts8\tparts16\tshare4\tshare8\tshare16\tmoves4\tmoves8\tlooks\n")
            f.write("".join(r + "\n" for r in rows))


def say(name: str, c: collections.Counter) -> None:
    pc = lambda a, b: f"{100 * c[a] / max(c[b], 1):.1f}%"
    print(f"{name}: {c['songs']} songs with both marks ({c['unread']} unread, {c['no bars']} with no bars), {c['any 4']} with a place counted")
    print(
        f"  {c['parts']} parts: begin within 0.1 s of a first beat {pc('start within 0.1 s', 'parts')}, on a line (within a quarter bar) "
        f"{pc('start on a line', 'parts')}; end on one too {pc('whole bars', 'parts')}; and all their bars counted {pc('sound', 'parts')}"
    )
    counted = [
        f"in {line}s {c[f'parts {line}']} parts ({pc(f'parts {line}', 'parts')}), {pc(f's {line}', 'music s')} of the music's time"
        for line in LINES
    ]
    print("  counted: " + "; ".join(counted))
    on = sum(v for k, v in c.items() if k.startswith("length "))
    lengths = [f"{k}: {100 * c[f'length {k}'] / max(on, 1):.1f}%" for k in (1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16, 24, 32)]
    print("  lengths of parts on lines (bars): " + "  ".join(lengths))
    print(
        f"  the line moves at {pc('moves 4', 'follow 4')} of {c['follow 4']} counted parts after another in fours "
        f"({c['moves 4'] / max(c['any 4'], 1):.2f} a song with any), "
        f"at {pc('moves 8', 'follow 8')} of {c['follow 8']} in eights; counted from the first counted part "
        f"they begin on the line of four {pc('from first 4', 'follow 4')}, of eight {pc('from first 8', 'follow 8')}"
    )
    print(f"  parts on lines and counted throughout whose bars have the grid's three or four beats: {pc('steady', 'sound')}")
    if c["beside"]:
        print(
            f"  beside the looks ({c['beside']} songs): the bar off .pulse's by over 0.02 of a bar at {pc('pulse off 0.02', 'pulse looks')} "
            f"of {c['pulse looks']} looks known to both, by over 0.1 at {pc('pulse off 0.1', 'pulse looks')}; "
            f"counted parts that .form tells began there {pc('form starts told', 'form starts')} of {c['form starts']}; "
            f"places as large as their line {c['places on a line']} of {c['places']}"
        )
    if c["aam parts"]:
        print(
            "  against AAM's own count of bars: "
            + ", ".join(f"in {line}s {pc(f'aam agree {line}', f'aam bars {line}')} of {c[f'aam bars {line}']} first beats" for line in LINES)
            + f"; parts as long as AAM counts them {pc('aam length agrees', 'aam parts')} of {c['aam parts']}"
        )


# --- Checks on made-up songs ----------------------------------------------------


def made_up(lengths: list[int], per: int = 4, beat: float = 0.5) -> tuple[np.ndarray, np.ndarray, list[Part]]:
    """A made-up song: a bar's worth of nothing, then parts of `lengths`
    bars of `per` beats each, and the first beat of the bar after."""
    start = per * beat
    when = start + beat * np.arange(sum(lengths) * per + 1)
    first = np.arange(sum(lengths) * per + 1) % per == 0
    parts, at = [], 0
    for n in lengths:
        parts.append(Part(start + at * per * beat, start + (at + n) * per * beat, KINDS["verse"], "verse"))
        at += n
    return when, first, parts


def check() -> None:
    """Tries the counting on made-up songs whose places are known."""
    # Parts of 8, 8, a link of 1, 8, 6 and 4 bars of two seconds each, from
    # the second second.
    when, first, parts = made_up([8, 8, 1, 8, 6, 4])
    song = Song("made up", bars_of(when, first), [])
    song.parts = laid(song.bars, parts)
    assert [p.bars for p in song.parts] == [8, 8, 1, 8, 6, 4], [p.bars for p in song.parts]
    assert [p.counted(4) for p in song.parts] == [True, True, False, True, False, True]
    assert [p.counted(8) for p in song.parts] == [True, True, False, True, False, False]
    assert not any(p.counted(16) for p in song.parts)
    at = lambda bar, gone=0.0: 2.0 + 2.0 * (bar + gone)
    got = places(song, np.array([at(0), at(3, 0.5), at(9), at(16, 0.25), at(17), at(20), at(25), at(31, 0.9), at(35)]))
    assert np.allclose(got[:, 0], [0.0, 3.5, 1.0, -1.0, 0.0, 3.0, -1.0, 0.9, -1.0], atol=1e-4), got[:, 0]
    assert np.allclose(got[:, 1], [0.0, 3.5, 1.0, -1.0, 0.0, 3.0, -1.0, -1.0, -1.0], atol=1e-4), got[:, 1]
    # Sixteen bars, then a part that begins a third of a bar early (a
    # pick-up: no place, and the part before it ends off its line too), and
    # one that begins a fifth of a bar late (on its line).
    when, first, parts = made_up([16, 8, 8])
    parts[1].start -= 2.0 / 3
    parts[0].end = parts[1].start
    parts[2].start += 2.0 / 5
    parts[1].end = parts[2].start
    song = Song("made up", bars_of(when, first), [])
    song.parts = laid(song.bars, parts)
    assert song.parts[0].first == 0 and song.parts[0].bars is None and not song.parts[0].counted(16)
    assert song.parts[1].first is None and not song.parts[1].counted(4)
    assert song.parts[2].first == 24 and song.parts[2].bars == 8 and song.parts[2].counted(8)
    # The song's last bar, after its last first beat, is laid if its beats
    # are all there.
    when, first, parts = made_up([8, 4])
    song = Song("made up", bars_of(when[:-1], first[:-1]), [])
    song.parts = laid(song.bars, parts)
    assert len(song.bars.lines) == 13 and abs(song.bars.lines[-1] - when[-1]) < 1e-9 and song.parts[1].counted(4)
    song = Song("made up", bars_of(when[:-3], first[:-3]), [])
    song.parts = laid(song.bars, parts)
    assert len(song.bars.lines) == 12 and not song.parts[1].counted(4)
    # A beat lost for two seconds: the bars of its part are not counted.
    when, first, parts = made_up([8, 8])
    lost = (when > 22.0) & (when < 24.0)
    song = Song("made up", bars_of(when[~lost], first[~lost]), [])
    song.parts = laid(song.bars, parts)
    assert song.parts[0].counted(8) and not song.parts[1].counted(4)
    # Three beats to the bar.
    when, first, parts = made_up([8, 4], per=3)
    song = Song("made up", bars_of(when, first), [])
    song.parts = laid(song.bars, parts)
    assert [p.bars for p in song.parts] == [8, 4] and all(p.counted(4) for p in song.parts)
    assert abs(places(song, np.array([1.5 + 1.5 * 9.5]))[0, 0] - 1.5) < 1e-4
    # A bar with a beat lost or added is still a bar; half bars, or bars of
    # six, are not the grid's.
    when, first, parts = made_up([8, 8, 8])
    # (The first part's fourth bar begins a beat late; a bar of the second
    # is marked as two; every bar of the third is.)
    first[12], first[13] = False, True
    first[4 * 10 + 2] = True
    first[4 * 16 : 4 * 24 : 2] = True
    song = Song("made up", bars_of(when, first), [])
    song.parts = laid(song.bars, parts)
    assert list(song.bars.beats[:4]) == [4, 4, 5, 3], list(song.bars.beats[:4])
    assert song.parts[0].counted(8) and song.parts[0].steady
    assert song.parts[1].first == 8 and song.parts[1].bars == 9 and not song.parts[1].steady
    assert song.parts[2].first == 17 and song.parts[2].bars == 16 and song.parts[2].sound and not song.parts[2].counted(4)
    # A bar a beat long and one a beat short leave the count right, and so
    # does one beat more; two beats more do not, nor a tie between two
    # counts, whichever bar comes first, nor no count holding half the bars.
    for beats, want in (
        ([4, 5, 3, 4], True),
        ([4, 5, 4, 4], True),
        ([4, 5, 5, 4], False),
        ([5, 4, 4, 5], False),
        ([3, 2, 2, 3], False),
        ([2, 3, 3, 2], False),
        ([4, 5, 5, 5, 4, 4, 4, 4], False),
        ([3, 2, 4, 3, 2, 4, 3, 4, 2, 3], False),
        ([3, 3, 3, 3], True),
        ([2, 2, 2, 2], False),
        ([6, 6, 6, 6], False),
    ):
        assert steady(np.array(beats)) == want, (beats, want)
    # A part's edge on the far side of a long gap in the beats: the gap's
    # bar lends it no room (a start 8 s before its line, an end 4 s after).
    gap = Bars(np.array([0.0, 2.0, 4.0, 44.0, 46.0, 48.0]), np.array([4, 4, 3, 4, 4]), np.array([True, True, False, True, True]))
    assert gap.at(36.0, after=True) is None and gap.at(44.4, after=True) == 3 and gap.at(43.6, after=True) == 3
    assert gap.at(8.0, after=False) is None and gap.at(4.4, after=False) == 2 and gap.at(3.6, after=False) == 2
    # A moment a hair before the song's last line stays in its last bar.
    song = Song("made up", Bars(np.array([0.0, 2.0, 4.0, 6.0, 8.0 + 2e-14]), np.array([4] * 4), np.ones(4, bool)), [])
    song.parts = [Part(0.0, 8.0, 0, "x", first=0, bars=4, sound=True, steady=True)]
    got = places(song, np.array([8.0]))[0, 0]
    assert 3.99 < got < 4.0 and np.floor(got) == 3, got
    assert np.allclose(bar_lengths(song, np.array([-1.0, 1.0, 7.0, 9.0])), [-1.0, 2.0, 2.0, -1.0])
    # As a lesson keeps them: a place of 0 is known by its mask, and only
    # the mask says so (a row padded with 0 has masks of 0).
    rows = with_masks(np.array([[0.5, 4.5, -1.0], [-1.0, -1.0, -1.0], [0.0, 0.0, 0.0]], np.float32))
    assert rows.shape == (3, 6) and list(rows[0, 3:]) == [1, 1, 0] and list(rows[1, 3:]) == [0, 0, 0]
    assert list(rows[2, 3:]) == [1, 1, 1]
    # AAM writes a part's beats on past its end (a 13th bar of 12, here at
    # another tempo), then the next part's own from its start.
    rows = [(0.0, 1, 1), (0.5, 1, 2), (1.0, 1, 3), (1.5, 1, 4), (2.0, 2, 1), (2.7, 2, 2)]
    rows += [(2.0 + TWICE / 2, 1, 1), (2.4, 1, 2), (2.8, 1, 3), (3.2, 1, 4), (3.6, 2, 1)]
    kept = in_order(rows)
    assert [r[0] for r in kept] == [0.0, 0.5, 1.0, 1.5, 2.0 + TWICE / 2, 2.4, 2.8, 3.2, 3.6], kept
    assert list(bars_of(np.array([r[0] for r in kept]), np.array([r[2] == 1 for r in kept])).beats) == [4, 4]
    # The looks: each of the moment it ends.
    when, first, parts = made_up([8])
    song = Song("made up", bars_of(when, first), [])
    song.parts = laid(song.bars, parts)
    look = phrase_of(song, 20 * A_SECOND)
    i = int(round((2.0 + 2.0 * 1.25) * A_SECOND)) - 1
    assert abs(look[i, 0] - 1.25) < 1e-4 and abs(look[i, 1] - 1.25) < 1e-4, look[i]
    assert look[: 2 * A_SECOND - 1, 0].max() == UNKNOWN
    # AAM's parts weighed: lengths as often as they are among the others'.
    w = aam_weights([8, 8, 8, 4], [4, 8, 12, 16])
    assert set(w) == {4, 8} and abs(w[8] / w[4] - 3.0) < 1e-9 and abs((4 * w[4] + 8 * w[8]) / 12 - 1.0) < 1e-9, w
    print("the made-up songs are counted as they should be")


def show(teach: str, name: str) -> None:
    """One song, part by part."""
    for set_name in SETS:
        for n, b, p, lk in marked(teach, set_name):
            if n != name:
                continue
            song = song_of(n, b, p)
            print(f"{n}: {max(len(song.bars.lines) - 1, 0)} bars; looks {'written' if os.path.exists(lk) else 'not written'}")
            for part in song.parts:
                lines = "".join("+" if part.counted(line) else "-" for line in LINES)
                print(
                    f"  {part.start:8.2f} {part.end:8.2f} {part.mark:8} line {part.first} bars {part.bars} "
                    f"sound {part.sound} steady {part.steady} counted in 4, 8, 16: {lines}"
                )
            return
    print(f"no song {name}")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--teach", default="~/buttercandy-teach", help="the teaching folder")
    ap.add_argument("--sets", nargs="+", default=list(SETS), choices=SETS)
    ap.add_argument("--out", help="a line a song, of what is known of it")
    ap.add_argument("--sides", action="store_true", help="hold the places against what is written beside the looks")
    ap.add_argument("--check", action="store_true", help="try the counting on made-up songs")
    ap.add_argument("--song", help="show one song (named as in --out)")
    args = ap.parse_args()
    teach = os.path.expanduser(args.teach)
    if args.check:
        check()
    elif args.song:
        show(teach, args.song)
    else:
        summary(teach, args.sets, args.out, args.sides)


if __name__ == "__main__":
    main()
