"""Counts the tables the pull of the harmony is weighed by (src/audio/pull.rs),
from what other nets marked of songs that may teach, and writes them as
src/audio/pull_tables.rs:

- HAZARD: how likely the chord is to change on the coming beat, by that
  beat's place in a bar of four, how many beats have gone by since the
  chord last changed, and whether it changed four bars and eight bars
  before that beat; HAZARD_ANY the same without the place, for music whose
  bar is not known or is not of four.
- BIGRAM: how likely each chord is to follow another, in the key: its root
  above the key's tonic and whether it is minor, in major keys and in minor
  keys apart. A song's own changes so far weigh against it, ALPHA times as
  much as one change of the song's own (chosen here on songs not counted).

  python teach/pull_tables.py --teach ~/buttercandy-teach --out src/audio/pull_tables.rs

The chords are BTC's (mark_chords.py: one of 24 chords or none, 108
frames to ten seconds), the beats and bars Beat This!'s (mark_beats.py).
The songs are the Free Music Archive's that teach the other nets
(taught-fma.txt, less its seven interviews, which are talk) and the private
collection's, less those the mind is checked on (held.txt), and less any
song that a list given with `--leave-out` names. Every tenth of each, in
order of name, is kept back as lessons.halves keeps songs back, and not
counted: ALPHA is chosen on the Free Music Archive's tenth, and both tables
are checked on it. The old 78s, the marches and Musopen's recordings
are left out: their harmony is not the app's usual music.

A chord counts as the app will count it (pull.rs). Where no chord is heard,
the one before stands, as the chord the app tells stands under drums alone.
A chord that lasts less than a beat is passed over, so a passing chord
makes no change. A change is dated from when its chord began, and belongs
to the beat it falls on: from 0.6 of a beat before it (pushed ahead of the
beat) to a quarter of a beat after. The key is one a song, the one whose
scale best fits the notes of its chords (as marks.py fits it).

For each beat the table says what to expect of the beat after it, knowing
the changes up to the beat before it: a chord is only known to have
changed once it has held a beat. So as beat j begins and the table is asked
about beat j + 1, "since" counts the beats from the last change known to
beat j - 1 (0: the chord changed on beat j - 1), up to eight, which is eight
or more, or no change yet; "back" is no, yes, or not heard (before the song's
first beat), four and eight bars before beat j + 1.
"""

from __future__ import annotations

import argparse
import math
import os
from concurrent.futures import ProcessPoolExecutor

import numpy as np

from marks import FRAME, LONGEST, beats_of
from truth import MAJOR, MINOR

# BTC's "no chord"; in BIGRAM's rows, nothing before (a song's first chord).
NONE = 24
# A change belongs to a beat from this much of a beat before it to this much after.
BEFORE, AFTER = 0.6, 0.25
# Beats since the last change: 0 to 8, eight meaning eight or more, or none yet.
SINCE = 9
# Four bars and eight bars of four back; and what is known of each then.
BACK = (16, 32)
NO, YES, UNHEARD = 0, 1, 2
# How much a song's own changes weigh against the table's, tried once each.
ALPHAS = (1.0, 2.0, 5.0)
# What every possible next chord is given before any is counted.
SMOOTH = 0.5
# The Free Music Archive's interviews in its list: talk, not music.
TALK = {"003350", "003865", "003940", "003960", "003983", "003990", "004154"}
# Folders of BTC's marks that are not of the private collection.
OTHER_SETS = {"fma", "78s", "musopen", "musopen-dvd", "marine-band"}


def chords_of(path: str) -> np.ndarray:
    """BTC's chord at each of its frames, in the app's order (majors first,
    then minors), `NONE` for none."""
    theirs = np.load(path).astype(np.float32).argmax(1)
    return np.where(theirs == 24, NONE, theirs // 2 + 12 * (theirs % 2))


def key_of(chords: np.ndarray) -> int | None:
    """The key whose scale best fits the notes of the song's chords, each
    for as long as it lasts (as marks.py fits it); None where there are
    too few chords to tell."""
    whole = np.zeros(12)
    for chord, frames in zip(*np.unique(chords, return_counts=True)):
        if chord < NONE:
            for step in (0, 3 if chord >= 12 else 4, 7):
                whole[(chord % 12 + step) % 12] += frames
    if whole.sum() < 30.0 / FRAME:
        return None
    fits = [np.corrcoef(np.roll(shape, root), whole)[0, 1] for shape in (MAJOR, MINOR) for root in range(12)]
    return int(np.argmax(fits))


def runs_of(chords: np.ndarray) -> list[list]:
    """Each run of one chord: [from, to (seconds), chord]. Where none is
    heard, the chord before stands."""
    edges = np.flatnonzero(np.diff(chords)) + 1
    out: list[list] = []
    for a, b in zip(np.concatenate([[0], edges]), np.concatenate([edges, [len(chords)]])):
        c = int(chords[a])
        if out and (c == NONE or c == out[-1][2]):
            out[-1][1] = b * FRAME
        elif c != NONE:
            out.append([a * FRAME, b * FRAME, c])
    return out


class Beats:
    """A song's marked beats: when, and how long each one is."""

    def __init__(self, times: np.ndarray):
        self.t = times
        gaps = np.diff(times)
        usual = float(np.median(gaps)) if len(gaps) else 0.5
        self.usual = usual if 0.0 < usual <= LONGEST else 0.5
        # (The gap after each beat; the last beat's is the one before it.
        # Where the beat was lost for longer than a beat can be, a beat
        # is as long as the song's usual one.)
        self.gap = np.append(gaps, gaps[-1] if len(gaps) else self.usual)
        self.gap[(self.gap <= 0.0) | (self.gap > LONGEST)] = self.usual

    def period(self, at: float) -> float:
        """How long a beat is at `at`."""
        if len(self.t) == 0:
            return 0.5
        i = int(np.clip(np.searchsorted(self.t, at, side="right") - 1, 0, len(self.t) - 1))
        return float(self.gap[i])

    def of(self, at: float) -> int | None:
        """The beat a change at `at` belongs to, if any."""
        n = len(self.t)
        if n == 0:
            return None
        i = int(np.searchsorted(self.t, at))
        best = None
        # The beat at or after it, which it may be played ahead of...
        if i < n and self.t[i] - at <= BEFORE * self.gap[max(i - 1, 0)]:
            best = i
        # ...or the one before it, which it may be a little late for.
        if i > 0 and at - self.t[i - 1] <= AFTER * self.gap[i - 1]:
            if best is None or at - self.t[i - 1] < self.t[best] - at:
                best = i - 1
        return best


def settled(runs: list[list], beats: Beats) -> list[tuple[float, int]]:
    """The chords as they settle: when each began, and which, for each that
    held a beat and was not the chord before it."""
    out: list[tuple[float, int]] = []
    for a, b, c in runs:
        if b - a >= beats.period(a) and (not out or out[-1][1] != c):
            out.append((a, c))
    return out


def song(job: tuple[str, str, str]) -> dict | None:
    """Everything counted of one song."""
    name, chords_path, beats_path = job
    try:
        chords = chords_of(chords_path)
        marked = beats_of(beats_path)
    except (OSError, ValueError):
        return None
    if len(chords) == 0 or len(marked) < 2:
        return None
    beats = Beats(np.array([t for t, _, _ in marked]))
    places = [place if per == 4 else -1 for _, place, per in marked]
    chosen = settled(runs_of(chords), beats)
    hit = np.zeros(len(marked), bool)
    for at, _ in chosen:
        if (j := beats.of(at)) is not None:
            hit[j] = True
    # The hazard, beat by beat: what is known as beat j begins, of beat j + 1.
    count = np.zeros((4, SINCE, 3, 3), np.int64)
    changed = np.zeros((4, SINCE, 3, 3), np.int64)
    count_any = np.zeros((SINCE, 3, 3), np.int64)
    changed_any = np.zeros((SINCE, 3, 3), np.int64)
    cells = []
    last = None
    for j in range(len(marked) - 1):
        if j >= 1 and hit[j - 1]:
            last = j - 1
        coming = j + 1
        since = SINCE - 1 if last is None else min(SINCE - 1, j - 1 - last)
        back = [UNHEARD if coming - k < 0 else int(hit[coming - k]) for k in BACK]
        y = int(hit[coming])
        count_any[since, back[0], back[1]] += 1
        changed_any[since, back[0], back[1]] += y
        place = places[coming]
        if place >= 0:
            count[place, since, back[0], back[1]] += 1
            changed[place, since, back[0], back[1]] += y
        cells.append((place, since, back[0], back[1], y))
    # The changes in the key.
    key = key_of(chords)
    moves = []
    if key is not None:
        tonic = key % 12
        before = NONE
        for _, c in chosen:
            rel = (c % 12 - tonic) % 12 + 12 * (c >= 12)
            moves.append((before, rel))
            before = rel
    return {
        "name": name,
        "count": count,
        "changed": changed,
        "count_any": count_any,
        "changed_any": changed_any,
        "cells": np.array(cells, np.int8).reshape(-1, 5),
        "mode": None if key is None else int(key >= 12),
        "moves": moves,
        "changes": len(chosen),
        "minutes": len(chords) * FRAME / 60.0,
        "bars": sum(1 for p in places if p == 0),
        "beats": len(marked),
        "four": sum(1 for p in places if p >= 0),
    }


def named_in(lists: list[str]) -> tuple[set[str], set[str]]:
    """The songs that lists name to be left out, in each line's first column:
    the Free Music Archive's by number, and others as held.txt names them."""
    numbers, names = set(), set()
    for path in lists:
        with open(os.path.expanduser(path)) as f:
            for line in f:
                name = line.split("\t")[0].strip()
                if name.isdigit():
                    numbers.add(f"{int(name):06d}")
                elif name and name != "id":
                    names.add(name)
    return numbers, names


def jobs_of(marks: str, teach: str, lists: list[str]) -> tuple[list, list, list]:
    """The songs counted, the Free Music Archive's tenth kept back, and the
    private collection's tenth kept back: (name, chords, beats) each. The
    songs `lists` name are in none of them."""
    numbers, names = named_in(lists)
    chords_root, beats_root = os.path.join(marks, "chords"), os.path.join(marks, "beats")

    def job(rel: str) -> tuple[str, str, str] | None:
        c, b = os.path.join(chords_root, rel + ".npy"), os.path.join(beats_root, rel + ".beats")
        return (rel, c, b) if os.path.exists(c) and os.path.exists(b) else None

    # The Free Music Archive's songs that teach the other nets, by number.
    ids = set()
    with open(os.path.join(teach, "taught-fma.txt")) as f:
        for line in f:
            base = os.path.basename(line.strip())
            if base.endswith(".mp3.flac") and base[:6] not in TALK and base[:6] not in numbers:
                ids.add(base[:6])
    fma = [j for j in (job(f"fma/{i[:3]}/{i}.mp3") for i in sorted(ids)) if j]
    # The private collection, less the songs the mind is checked on.
    with open(os.path.join(teach, "held.txt")) as f:
        held = {line.strip() for line in f if line.strip()}
    for name in names:
        # (A name that is no song's would leave that song in.)
        if not os.path.exists(os.path.join(chords_root, name + ".npy")):
            raise SystemExit(f"not a song with chords marked: {name}")
    held |= names
    private = []
    for folder, dirs, files in os.walk(chords_root):
        rel_dir = os.path.relpath(folder, chords_root)
        if rel_dir == ".":
            dirs[:] = sorted(d for d in dirs if d not in OTHER_SETS and not d.startswith("_"))
            continue
        for file in files:
            if file.endswith(".npy"):
                rel = os.path.join(rel_dir, file[: -len(".npy")])
                if rel not in held and (j := job(rel)):
                    private.append(j)
    private.sort()

    # Every tenth kept back, as lessons.halves keeps them.
    def kept(all_of: list) -> list:
        return all_of[9::10]

    def taught(all_of: list) -> list:
        return [p for i, p in enumerate(all_of) if (i + 1) % 10]

    return taught(fma) + taught(private), kept(fma), kept(private)


def hazard(count: np.ndarray, changed: np.ndarray) -> tuple[np.ndarray, float]:
    """The chance of a change in each cell: one more beat counted in each,
    changed as often as beats are overall."""
    rate = changed.sum() / max(count.sum(), 1)
    return (changed + rate) / (count + 1.0), float(rate)


def bigram(moves: list[tuple[int, list]]) -> np.ndarray:
    """How likely each chord is to follow each other (or to begin a song),
    in the key, by mode: every chord but the one before may follow, each
    given `SMOOTH` before counting."""
    counts = np.zeros((2, 25, 25))
    for mode, of in moves:
        for before, after in of:
            counts[mode, before, after] += 1
    may = np.ones((25, 25))
    may[:, NONE] = 0.0
    np.fill_diagonal(may[:NONE, :NONE], 0.0)
    table = (counts + SMOOTH) * may
    return table / table.sum(2, keepdims=True)


def bits(songs: list[dict], table: np.ndarray, alpha: float | None, unigram: np.ndarray | None = None) -> float:
    """Bits a change to name the next chord, over the songs' changes (from a
    chord, not a song's first): by the table weighed against the song's own
    changes so far (`alpha`), by the table alone (None), or by how often
    each chord is heard (`unigram`)."""
    total, n = 0.0, 0
    for s in songs:
        if s["mode"] is None:
            continue
        own = np.zeros((25, 25))
        for before, after in s["moves"]:
            if before != NONE:
                if unigram is not None:
                    p = unigram[s["mode"], after] / (1.0 - unigram[s["mode"], before])
                elif alpha is None:
                    p = table[s["mode"], before, after]
                else:
                    p = (own[before, after] + alpha * table[s["mode"], before, after]) / (own[before].sum() + alpha)
                total -= math.log2(p)
                n += 1
            own[before, after] += 1
    return total / max(n, 1)


def auc(p: np.ndarray, y: np.ndarray) -> float:
    """The chance that a beat with a change is given more than one without
    (ties counted half)."""
    order = np.argsort(p, kind="mergesort")
    ranks = np.empty(len(p))
    _, first, counts = np.unique(p[order], return_index=True, return_counts=True)
    ranks[order] = np.repeat(first + (counts + 1) / 2.0, counts)
    pos = int(y.sum())
    return float((ranks[y == 1].sum() - pos * (pos + 1) / 2.0) / max(pos * (len(y) - pos), 1))


def checked(songs: list[dict], place: np.ndarray, any_: np.ndarray, rate: float) -> str:
    """How well the hazard tables foresee the kept-back songs' changes: AUC,
    and Brier skill (how much nearer the truth than the overall rate)."""
    cells = np.concatenate([s["cells"] for s in songs if len(s["cells"])]).astype(np.int64)
    if len(cells) == 0:
        return "nothing kept back to check on"
    at, s, b16, b32, y = cells.T
    out = []
    for name, p in (
        ("with the place where the bar is of four", np.where(at >= 0, place[np.maximum(at, 0), s, b16, b32], any_[s, b16, b32])),
        ("without the place", any_[s, b16, b32]),
    ):
        skill = 1.0 - np.mean((p - y) ** 2) / np.mean((rate - y) ** 2)
        out.append(f"{name}: AUC {auc(p, y):.3f}, Brier skill {skill:.3f}")
    return f"{len(cells)} beats, {100.0 * y.mean():.1f}% with a change; " + "; ".join(out)


def literal(x: float) -> str:
    """A number as Rust writes an f32, to six figures."""
    text = f"{float(np.float32(x)):.6g}"
    return text if any(c in text for c in ".e") else text + ".0"


def nested(a: np.ndarray, indent: int) -> str:
    """An array as Rust writes one, its last axis on a line."""
    pad = " " * indent
    if a.ndim == 1:
        return "[" + ", ".join(literal(x) for x in a) + "]"
    inner = ",\n".join(pad + "    " + nested(row, indent + 4) for row in a)
    return "[\n" + inner + ",\n" + pad + "]"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--teach", default="~/buttercandy-teach")
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--out", default=os.path.join(here, "..", "src", "audio", "pull_tables.rs"))
    ap.add_argument(
        "--leave-out", action="append", default=[], help="a list of songs not to count (named in the first column)"
    )
    ap.add_argument("--limit", type=int, default=None, help="only the first so many songs of each list (to try it)")
    ap.add_argument("--workers", type=int, default=8)
    args = ap.parse_args()
    teach = os.path.expanduser(args.teach)
    counted_jobs, kept_jobs, private_kept = jobs_of(os.path.join(teach, "marks"), teach, args.leave_out)
    if args.limit:
        counted_jobs, kept_jobs = counted_jobs[: args.limit], kept_jobs[: args.limit]
    with ProcessPoolExecutor(args.workers) as pool:
        counted = [s for s in pool.map(song, counted_jobs, chunksize=16) if s]
        kept = [s for s in pool.map(song, kept_jobs, chunksize=16) if s]
    fma = sum(1 for s in counted if s["name"].startswith("fma/"))
    private = len(counted) - fma
    changes, minutes = sum(s["changes"] for s in counted), sum(s["minutes"] for s in counted)
    print(
        f"counted: {len(counted)} songs ({fma} of the Free Music Archive, {private} of the private collection), "
        f"{minutes:.0f} minutes; kept back: {len(kept)} of the Free Music Archive "
        f"(and {len(private_kept)} of the private collection, not used)"
    )
    four = 100.0 * sum(s["four"] for s in counted) / max(sum(s["beats"] for s in counted), 1)
    print(f"chords that settled: {changes / minutes:.1f} changes a minute; {four:.0f}% of the beats in bars of four")
    keyed = [s for s in counted if s["mode"] is not None]
    major = sum(1 for s in keyed if s["mode"] == 0)
    print(f"a key for {len(keyed)} songs: {major} major, {len(keyed) - major} minor")

    place, rate4 = hazard(sum(s["count"] for s in counted), sum(s["changed"] for s in counted))
    any_, rate = hazard(sum(s["count_any"] for s in counted), sum(s["changed_any"] for s in counted))
    print(f"a change on {100.0 * rate:.1f}% of the beats ({100.0 * rate4:.1f}% of those in bars of four)")
    print("checked on the kept-back tenth:", checked(kept, place, any_, rate))

    table = bigram([(s["mode"], s["moves"]) for s in keyed])
    # (As often as each is heard: smoothed as the table is, so that a chord
    # the counted songs never play has some chance.)
    heard = np.full((2, 25), SMOOTH)
    heard[:, NONE] = 0.0
    for s in keyed:
        for _, after in s["moves"]:
            heard[s["mode"], after] += 1
    unigram = heard / heard.sum(1, keepdims=True)
    kept_keyed = [s for s in kept if s["mode"] is not None]
    moves = sum(1 for s in kept_keyed for b, _ in s["moves"] if b != NONE)
    print(f"naming the next chord, bits a change, over {moves} changes in {len(kept_keyed)} kept-back songs:")
    print(
        f"  any chord but the last alike {math.log2(23):.2f}; as often as each is heard "
        f"{bits(kept_keyed, table, None, unigram):.3f}; the table alone {bits(kept_keyed, table, None):.3f}"
    )
    tried = {alpha: bits(kept_keyed, table, alpha) for alpha in ALPHAS}
    print("  the song's own changes and the table: " + ", ".join(f"ALPHA {a:g} {b:.3f}" for a, b in tried.items()))
    alpha = min(tried, key=lambda a: tried[a])
    print(f"ALPHA = {alpha:g}")

    out = os.path.abspath(os.path.expanduser(args.out))
    with open(out + ".part", "w") as f:
        f.write(
            "//! What the pull of the harmony (pull.rs) is weighed by: counted by\n"
            "//! teach/pull_tables.py, which says how. Do not change by hand.\n"
            "//!\n"
            f"//! From the chords BTC heard in {fma} songs of the Free Music Archive (CC BY,\n"
            f"//! CC BY-SA, CC0 and the like: THIRD-PARTY.md) and {private} of a private\n"
            "//! collection, on the beats and bars Beat This! heard in them:\n"
            f"//! {minutes:.0f} minutes, {changes} changes of chord, a change on {100.0 * rate:.1f}% of the beats.\n"
            "\n"
            "/// The chance that the chord changes on the coming beat, in a bar of four,\n"
            "/// asked as the beat before it begins: by [the coming beat's place, 0 the\n"
            "/// bar's first][beats since the last change known, 0..8][a change four bars\n"
            "/// before the coming beat][eight bars before it].\n"
            "///\n"
            "/// A change is known once its chord has held a beat, so \"since\" counts from\n"
            "/// the last change known to the beat before the one now beginning: 0 is a\n"
            "/// change on that beat (two beats before the coming one), 8 is eight or\n"
            "/// more, or no change yet. Back: 0 none, 1 a change, 2 not heard.\n"
            "#[rustfmt::skip]\n"
            f"pub const HAZARD: [[[[f32; 3]; 3]; {SINCE}]; 4] = {nested(place, 0)};\n"
            "\n"
            "/// The same where the bar is not known or is not of four: by [since][four\n"
            "/// bars back][eight bars back].\n"
            "#[rustfmt::skip]\n"
            f"pub const HAZARD_ANY: [[[f32; 3]; 3]; {SINCE}] = {nested(any_, 0)};\n"
            "\n"
            "/// How likely each chord is to follow another: by [major key 0, minor key\n"
            "/// 1][the chord before, 24 at a song's first][the chord after], each chord\n"
            "/// by its root above the key's tonic, 12 more if it is minor. A chord never\n"
            "/// follows itself, and none (24) never follows.\n"
            "#[rustfmt::skip]\n"
            f"pub const BIGRAM: [[[f32; 25]; 25]; 2] = {nested(table, 0)};\n"
            "\n"
            "/// How much BIGRAM weighs against a song's own changes so far, in changes.\n"
            f"pub const ALPHA: f32 = {literal(alpha)};\n"
        )
    os.replace(out + ".part", out)
    print(f"written: {out}")


if __name__ == "__main__":
    main()
