"""What a room makes of a song's looks, imitated on the looks themselves, for
a lesson that should hear music as a microphone does.

The looks of a song heard through a room drawn for it (`write_looks` with
`BUTTERCANDY_CAPTURE=draw`) are nearer the truth: there the sound goes
through the room and the app's own analyzer hears it. They take a night to
write and 31 GB to keep, and each song has one room. Here a stretch of clean
looks is given a room of its own every time it is taught on: a speaker's and
a microphone's curve, what rings on past fifty milliseconds, a floor of
noise and, half the time, a gain control. In a trial on 157 songs a small net
learned as much from these as from drawn rooms, but less of a loud party.

`narrowed` is another matter: what a device hands over that runs at 16 kHz,
as a headset does while it is also the microphone. No drawn room is so.

`Heard` is how the teachers have their stretches heard (`--rooms`,
`--narrow`, `--drawn`): a share of them through a room, the one drawn for
their song or, where none was, one imitated. `through_rooms` reads the drawn
looks, and stops where a folder is not what it should be.
"""

from __future__ import annotations

import argparse
import copy
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import held
import lessons
import looks as looks_of
from looks import A_SECOND, BANDS, CLASSES, EARLY, FLUX, HITS, MIDDLES, NOTES, SEMIS

# The middle of each single note and of each of the five columns of new
# sound, Hz.
NOTE_AT = 440.0 * 2.0 ** ((np.arange(NOTES) + 36 - 69) / 12.0)
NEW_AT = np.array([70.0, 200.0, 700.0, 2500.0, 8000.0])
# The first band that lies wholly above 8 kHz, and how much of the highest
# column of new sound (from about 4 kHz up) lies below that.
ABOVE, OF_HIGHEST = 53, 0.6
# So many songs of a set are asked whether what a room made of them is in
# step with them.
ASKED = 40


def many(rng: np.random.Generator, low: float, high: float) -> float:
    """A number from `low` to `high`, as likely to lie in one octave as in
    another."""
    return float(np.exp(rng.uniform(np.log(low), np.log(high))))


def curve(hz: np.ndarray, highs: list, lows: list, peaks: list) -> np.ndarray:
    """How much (dB) is left at each frequency after some high passes and
    low passes (where, of which order) and some peaks (where, by how much,
    how many octaves wide)."""
    db = np.zeros_like(hz)
    for at, order in highs:
        db -= 10.0 * np.log10(1.0 + (at / hz) ** (2 * order))
    for at, order in lows:
        db -= 10.0 * np.log10(1.0 + (hz / at) ** (2 * order))
    for at, by, wide in peaks:
        db += by * np.exp(-0.5 * (np.log2(hz / at) / wide) ** 2)
    return db


class Room:
    """One room: what it does to a stretch of `looks`, drawn by `rng`. (How
    strong the noise is goes by how loud the stretch is, so that is settled
    in `imitated`.)"""

    def __init__(self, looks: int, rng: np.random.Generator):
        highs = [(many(rng, 40, 250), rng.choice([2, 4])), (many(rng, 50, 200), 2)]
        lows = [(many(rng, 9000, 20000), 2), (many(rng, 8500, 18000), rng.choice([2, 4]))]
        peaks = [(many(rng, 100, 8000), rng.uniform(-6, 6), rng.uniform(0.3, 1.0)) for _ in range(rng.integers(0, 4))]
        peaks += [(many(rng, 1000, 6000), rng.uniform(-4, 4), rng.uniform(0.3, 1.0)) for _ in range(rng.integers(0, 3))]
        self.bands, self.notes, self.new = (curve(hz, highs, lows, peaks) for hz in (MIDDLES, NOTE_AT, NEW_AT))
        # The share that comes after fifty milliseconds, and how long it
        # takes to fall by 60 dB (longer in the low bands).
        self.late = 1.0 / (1.0 + 10.0 ** (rng.uniform(4, 18) / 10))
        rings = rng.uniform(0.2, 0.8) * np.interp(np.log2(MIDDLES), np.log2([125, 1000, 8000]), [1.25, 1.0, 0.7])
        self.rings = np.concatenate([rings, np.interp(NOTE_AT, MIDDLES, rings)])
        # The noise: how it leans, how far under the music it lies, and how
        # it flickers.
        lean = 10.0 ** (np.log2(MIDDLES / 500.0) * rng.uniform(-6, 1) / 10)
        self.noise = lean / lean.sum() * 10.0 ** (-rng.uniform(10, 45) / 10)
        self.flicker = rng.lognormal(0.0, 0.25, (looks, BANDS))
        # A gain control: how far from the middle level it aims, and how
        # fast it turns the sound up again.
        self.aims = None
        if rng.random() < 0.5:
            self.aims, self.slow = rng.uniform(-6, 6), 1.0 - np.exp(-1.0 / A_SECOND / many(rng, 0.4, 6.0))
        # What it keeps of the stretch before, if it goes on from one: what
        # still rings, how loud the noise is, where the gain control aims
        # and how far it has turned the sound up.
        self.tail, self.floor, self.aim, self.gain = np.zeros(BANDS + NOTES), None, None, 0.0

    def later(self, rng: np.random.Generator, goes_on: bool = False, looks: int | None = None) -> Room:
        """The same room at another time (its noise flickers otherwise), or
        just after (`goes_on`), with what it keeps of what it heard; for a
        stretch of `looks`, if that is another length."""
        out = copy.copy(self)
        out.flicker = rng.lognormal(0.0, 0.25, (looks or len(self.flicker), BANDS))
        if not goes_on:
            out.tail, out.floor, out.aim, out.gain = np.zeros(BANDS + NOTES), None, None, 0.0
        return out


def imitated(stretches: np.ndarray, rng: np.random.Generator, of: np.ndarray | None = None, rooms: list[Room] | None = None) -> np.ndarray:
    """Clean looks [stretches, looks, WIDTH], each stretch as a room of its
    own would give them, or as the room would that `of` numbers for it, or
    that `rooms` has for it (which then keep what they heard). (The pitch
    classes, the hits and the measures stay as they are, but for a gain
    control's part in the classes.)"""
    count, long = stretches.shape[:2]
    out = stretches.astype(np.float64)
    if rooms is None and of is None:
        rooms = [Room(long, rng) for _ in range(count)]
    elif rooms is None:
        by = {n: Room(long, rng) for n in dict.fromkeys(of.tolist())}
        rooms = [by[n].later(rng) for n in of.tolist()]
    late = np.array([room.late for room in rooms])[:, None]
    # What is heard of a look's power now, and what rings on of the looks
    # before it. (Time first: it is gone through look by look.)
    power = np.concatenate([out[:, :, :BANDS], out[:, :, SEMIS:EARLY] ** 2], 2).transpose(1, 0, 2).copy()
    fades = 10.0 ** (-6.0 / A_SECOND / np.array([room.rings for room in rooms]))
    tail = np.stack([room.tail for room in rooms])
    for i in range(long):
        now = power[i].copy()
        power[i] = (1.0 - late) * now + late * tail
        tail = fades * tail + (1.0 - fades) * now
    for s, room in enumerate(rooms):
        x, bands, notes = out[s], power[:, s, :BANDS], power[:, s, BANDS:]
        bands = bands * 10.0 ** (room.bands / 10)
        notes = notes * 10.0 ** (room.notes / 10)
        if room.floor is None:
            room.floor = bands.sum(1).mean()
        noise = room.noise * room.floor
        room.tail = tail[s]
        x[:, :BANDS] = bands + noise * room.flicker
        x[:, SEMIS:EARLY] = np.sqrt(notes + np.interp(NOTE_AT, MIDDLES, noise) * 0.1)
        new = 10.0 ** (room.new / 20) * np.sqrt(1.0 - room.late)
        x[:, FLUX:HITS] *= new
        x[:, EARLY:] *= new
        if room.aims is not None:
            level = 10.0 * np.log10(x[:, :BANDS].sum(1) + 1e-12)
            if room.aim is None:
                room.aim = float(np.median(level)) + room.aims
            aim, gain, gains = room.aim, room.gain, np.empty(long)
            for i, now in enumerate(level.tolist()):
                want = min(max(aim - now, -13.0), 24.0)
                gain += (want - gain) * (0.8 if want < gain else room.slow)
                gains[i] = gain
            room.gain = gain
            x[:, :BANDS] *= 10.0 ** (gains / 10)[:, None]
            for part in (slice(CLASSES, HITS), slice(SEMIS, None)):
                x[:, part] *= 10.0 ** (gains / 20)[:, None]
    return out.astype(np.float32)


def narrowed(looks: np.ndarray) -> np.ndarray:
    """Looks [..., WIDTH] with nothing in them from above 8 kHz."""
    out = looks.copy()
    out[..., ABOVE:BANDS] = 0.0
    out[..., HITS - 1] *= OF_HIGHEST
    out[..., EARLY + HITS - FLUX - 1] *= OF_HIGHEST
    return out


# How a teacher's stretches are heard.

# The version of the simulator whose drawn rooms are taught with.
SIMULATOR = 3


def asks(ap: argparse.ArgumentParser) -> None:
    """Has a script ask how its stretches are to be heard."""
    ap.add_argument("--rooms", type=float, default=0.0, help="the share of stretches heard through a room: the one drawn for their song, else one imitated")
    ap.add_argument("--drawn", help="the looks heard through drawn rooms, a folder for each set")
    ap.add_argument("--simulator", type=int, default=SIMULATOR, help="the version of the simulator that drew them")
    ap.add_argument("--narrow", type=float, default=0.0, help="the share of stretches with nothing above 8 kHz")


class Heard:
    """Has a lesson's stretches heard as `asks` was told: `roots` are the
    folders of looks, and `taught` and `kept` the pieces of each."""

    def __init__(self, args, roots=(), taught=(), kept=()):
        if args.drawn and not args.rooms:
            raise SystemExit("--drawn, but no share of stretches to hear through rooms (--rooms), so nothing is taught")
        self.rooms, self.narrow, self.drawn, self.rooms_of_kept = args.rooms, args.narrow, {}, {}
        if args.drawn:
            for side, teach in ((taught, True), (kept, False)):
                for root, pieces in zip(roots, side):
                    which = held.set_of(root)
                    found = through_rooms(args.drawn, {which: pieces}, teach, args.simulator)[which]
                    self.drawn.update({id(piece): there for piece, there in zip(pieces, found) if there is not None})
        if args.rooms:
            print(f"{args.rooms:.0%} of the stretches are heard through a room, {args.narrow:.0%} of all have nothing above 8 kHz", flush=True)

    def through(self, piece: lessons.Piece, rng: np.random.Generator) -> tuple[lessons.Piece, bool]:
        """The piece as a stretch of it is to be heard, and whether a room
        is still to be imitated on the stretch."""
        if not self.rooms or rng.random() >= self.rooms:
            return piece, False
        there = self.drawn.get(id(piece))
        return (piece, True) if there is None else (there, False)

    def made(self, looks: np.ndarray, imitate: list[bool], rng: np.random.Generator, of: np.ndarray | None = None) -> np.ndarray:
        """The stretches [stretches, looks, WIDTH] as they are heard, a room
        imitated on those that `imitate` says. Stretches with the same
        number in `of` are heard alike: in one room, by one microphone."""
        some = np.nonzero(imitate)[0]
        if len(some):
            looks[some] = imitated(looks[some], rng, None if of is None else np.asarray(of)[some])
        if self.narrow:
            dice = rng.random(len(looks))
            narrow = (dice if of is None else dice[np.asarray(of)]) < self.narrow
            looks[narrow] = narrowed(looks[narrow])
        return looks

    def kept(self, pieces: list[lessons.Piece], most: int | None) -> list[lessons.Piece]:
        """Pieces kept back, the first `most` looks of each, through the
        room drawn for it or one imitated, the same at every check."""
        out = []
        for n, piece in enumerate(pieces):
            if id(piece) not in self.rooms_of_kept:
                there = self.drawn.get(id(piece))
                if there is None:
                    there = lessons.Piece(piece.name, imitated(piece.looks[None, :most], np.random.default_rng(n))[0], piece.known)
                self.rooms_of_kept[id(piece)] = there
            out.append(self.rooms_of_kept[id(piece)])
        return out

    def checked(self, judge, kept: list[list[lessons.Piece]], most: int | None = None) -> tuple[float, str]:
        """What `judge` says of the pieces kept back (a score, and words),
        and where rooms are taught with, of the same through rooms too: the
        score is then the mean of both."""
        score, said = judge(kept)
        if not self.rooms:
            return score, said
        theirs, of = judge([self.kept(pieces, most) for pieces in kept])
        return (score + theirs) / 2, f"clean: {said} | through rooms: {of}"


# The looks heard through drawn rooms.


def named(path: str) -> set[tuple[str, str]]:
    """The songs a list of the drawn looks' job names, by its columns `set`
    and `name`: (set, name), the archive's by the name of their file alone."""
    try:
        with open(os.path.expanduser(path), encoding="utf-8") as f:
            head, *rows = [line.rstrip("\n").split("\t") for line in f if not line.startswith("#")]
        at = head.index("set"), head.index("name")
        out = {(row[at[0]], row[at[1]]) for row in rows}
    except (OSError, ValueError, IndexError) as e:
        raise SystemExit(f"{path} is not a list of the songs heard through drawn rooms, so nothing is taught: {e}") from e
    return {(which, os.path.basename(name) if which == "fma" else name) for which, name in out}


def listed(which: str, name: str) -> tuple[str, str]:
    """What such a list calls a song of a set (its name: a path from the
    set's folder of looks, with `.looks`)."""
    name = name[: -len(".looks")]
    if which in ("fma", "fma-artists"):
        return "fma", os.path.basename(name)
    if which == "guitarset":
        part, name = name.split(os.sep, 1)
        return f"{which}/{part}", name
    return which, name


def stamp(version: int) -> str:
    """What the simulator's `version` stamps a folder with whose looks were
    heard through rooms drawn for teaching (src/audio/capture.rs)."""
    digest = 0xCBF29CE484222325
    for byte in f"{version}:draw:{0x5EED7EACC0DE2026}".encode():
        digest = ((digest ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"buttercandy capture draw {digest:016x}"


def behind(clean: np.ndarray, heard: np.ndarray, most: int = 10) -> int:
    """How many looks later `heard` hears the music of `clean`, by where it
    grows louder and softer."""
    n = min(len(clean), len(heard))

    def moves(looks: np.ndarray) -> np.ndarray:
        level = np.log10(looks[:n, :BANDS].sum(1, dtype=np.float64) + 1e-12)
        return np.diff(np.maximum(level, np.median(level) - 2.0))

    a, b = moves(clean), moves(heard)
    alike = {k: float(a[max(0, -k) : n - 1 - max(0, k)] @ b[max(0, k) : n - 1 - max(0, -k)]) for k in range(-most, most + 1)}
    return max(alike, key=alike.get)


def through_rooms(drawn: str, of: dict[str, list[lessons.Piece]], teach: bool, version: int = SIMULATOR) -> dict[str, list[lessons.Piece | None]]:
    """Of each song of some sets, its looks heard through a drawn room with
    the marks of its clean ones, or None where it was not drawn. Stops if
    the folder is not what it should be, or says that a song to `teach` on
    is there only to measure by."""
    drawn, out = os.path.expanduser(drawn), {}
    if not os.path.exists(os.path.join(drawn, "CHECKED")):
        raise SystemExit(f"{drawn} holds no file CHECKED: it is not whole or nobody has looked it over, so nothing is taught")
    measure = named(os.path.join(drawn, "MEASURE.tsv"))
    if teach and (wrong := [p.name for which, pieces in of.items() for p in pieces if listed(which, p.name) in measure]):
        raise SystemExit(f"{len(wrong)} songs to teach on are in {drawn} to measure by, so nothing is taught: {wrong[:3]}")
    for which, pieces in of.items():
        stamps: dict[str, str] = {}

        def stamped(folder: str) -> str:
            """The stamp of the set a folder is of: its own, or that of the
            first folder above it that has one."""
            if folder not in stamps:
                path = os.path.join(folder, "CAPTURE")
                if os.path.exists(path):
                    with open(path, encoding="utf-8") as f:
                        stamps[folder] = f.read().strip()
                else:
                    stamps[folder] = stamped(os.path.dirname(folder)) if len(folder) > len(drawn) else "no stamp"
            return stamps[folder]

        found: list[lessons.Piece | None] = []
        for piece in pieces:
            path = os.path.join(drawn, which, piece.name)
            if not os.path.exists(path):
                found.append(None)
                continue
            if (stamp_there := stamped(os.path.dirname(path))) != stamp(version):
                raise SystemExit(f"{path} was not heard through a room drawn for teaching by version {version} of the simulator ({stamp_there}), so nothing is taught")
            looks = looks_of.read(path)
            n = min(len(looks), len(piece.looks))
            if len(piece.looks) - n > A_SECOND:
                raise SystemExit(f"{path} is {len(piece.looks) - n} looks shorter than the song's clean looks, so nothing is taught")
            found.append(lessons.Piece(piece.name, looks[:n], {kind: known[:n] for kind, known in piece.known.items()}))
        both = [(clean.looks, room.looks) for clean, room in zip(pieces, found) if room is not None]
        both = [both[i] for i in sorted({int(i) for i in np.linspace(0, len(both) - 1, min(ASKED, len(both)))})]
        late = [behind(*each) for each in both]
        if sum(abs(k) > 1 for k in late) > len(late) / 10:
            raise SystemExit(f"{os.path.join(drawn, which)} is not in step with the clean looks (later by {sorted(late)} looks), so nothing is taught")
        out[which] = found
    print(f"through drawn rooms ({drawn}): " + ", ".join(f"{sum(p is not None for p in found)} of {len(found)} of {which}" for which, found in out.items()), flush=True)
    return out
