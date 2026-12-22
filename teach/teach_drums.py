"""Teaches the drum net (src/audio/drums.rs) and writes src/audio/drums.bin.

The net says, for every five milliseconds of sound, how likely it is that a
kick, a snare or a hi-hat was struck a moment before. It is taught on what
the app's own analyzer makes of sound whose every hit is known:

- the made-up kits and pieces the project draws at random (src/audio/kit.rs;
  `write_made_up_lessons` writes them out with their marks);
- E-GMD: people playing an electronic kit, rendered through 43 kits, with
  the MIDI of what they played;
- Slakh2100: whole pieces of music with the MIDI of every part, so the drums
  are heard as they mostly are in the world, under everything else;
- and, if asked (`--stemgmd`), StemGMD: the same drumming as E-GMD through
  ten acoustic kits, each take's nine stems summed into its mixture; and
  (`--stemgmd-band`) other takes of it under the rest of a Slakh piece.

If asked (`--rooms`), a share of it is heard as a microphone would hear it:
through a speaker, a room and a microphone imitated on the looks themselves
(drum_rooms.py), others in every round.

  python teach/teach_drums.py --made-up ~/buttercandy-teach/frames/kit --made-up-times 2 \\
      --egmd ~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 ~/buttercandy-teach/frames/e-gmd \\
      --slakh ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/frames/slakh \\
      --stemgmd ~/buttercandy-teach/stemgmd ~/buttercandy-teach/frames/stemgmd --stemgmd-every 3 \\
      --stemgmd-band ~/buttercandy-teach/stemgmd ~/buttercandy-teach/frames/stemgmd-band \\
      --choose app --seed 3 --out src/audio/drums.bin

(`write_drum_frames` in src/audio/teach.rs writes the .frames files;
stemgmd_pull.py and stemgmd_band.py make StemGMD's two sets. README.md,
"How the drum net is taught", says how the net in drums.bin was chosen.)
"""

from __future__ import annotations

import argparse
import csv
import os
import struct
import time

import numpy as np
import torch
from torch import nn

import drum_rooms
import midi

# As src/audio/drums.rs and train.rs have them.
SHORT, LONG, NOISE, LOW = 21, 8, 5, 4
FRAME = 2 * SHORT + LONG + NOISE + LOW
FRAMES = 10
LONG_LAGS, NOISE_LAGS, LOW_LAGS = (0, 1, 2, 4), (0, 1, 2), (0, 2)
INPUTS = SHORT * (FRAMES + 1) + LONG * len(LONG_LAGS) + NOISE * len(NOISE_LAGS) + LOW * len(LOW_LAGS)
PACE = 0.005
DELAY = 0.022
APART = (0.06, 0.06, 0.04)
FIRM = 0.4
NO, YES, EITHER = 0, 1, 2
# How much more a hit missed costs than one made up: hits are few.
DEAR = 4.0
DRUMS = ("kick", "snare", "hat")
# The kind of a piece that has no drums in it.
NONE = "no drums"

# What each MIDI note of a drum part is taken for: which drum, and whether it
# must be heard (a full hit) or only may be (a side stick, a pedaled hat, a
# ride: what keeps time in a hat's place). Everything else on a kit (toms,
# crashes) is neither here nor there: whatever is heard at one is no mistake.
# The first are general MIDI's; the rest are the Roland kit's own (E-GMD).
MUST = {35: 0, 36: 0, 38: 1, 40: 1, 39: 1, 42: 2, 46: 2, 22: 2, 26: 2}
MAY = {37: 1, 44: 2, 51: 2, 59: 2, 53: 2, 54: 2}


def read_frames(path: str) -> tuple[np.ndarray, int]:
    """What the drum net is shown of a piece, [looks, FRAME], and the sample
    rate it was heard at."""
    with open(path, "rb") as f:
        head = f.read(24)
        assert head[:8] == b"bcframe1", f"{path}: not a frames file"
        width, count = struct.unpack("<II", head[8:16])
        (rate,) = struct.unpack("<f", head[20:24])
        assert width == FRAME
        frames = np.frombuffer(f.read(), "<f4")
    return frames[: count * width].reshape(count, width), int(rate)


def hop_of(rate: int) -> int:
    """How many samples the analyzer steps by at a sample rate: as it
    rounds them (a half goes up: 221 at 44.1 kHz, where Python's own
    `round` would say 220, and the marks would drift off the hits)."""
    return int(np.floor(rate * PACE + 0.5))


def marks(notes: list[midi.Note], looks: int, rate: int) -> np.ndarray:
    """What each look should be taken for, drum by drum, given the notes of
    the drum part: as `marks` in src/audio/train.rs."""
    out = np.zeros((looks, 3), np.uint8)
    hop = hop_of(rate)

    def look_of(at: float) -> int:
        return max(int(np.ceil((at + DELAY) * rate / hop)) - 1, 0)

    def either(c, f: int, before: int, after: int) -> None:
        out[max(f - before, 0) : f + after + 1, c] = EITHER

    firm = []
    for note in notes:
        f = look_of(note.on)
        if note.pitch in MUST:
            c = MUST[note.pitch]
            if note.hard >= FIRM:
                either(c, f, 1, 1)
                firm.append((f, c))
            else:
                either(c, f, 1, 2)
        elif note.pitch in MAY:
            either(MAY[note.pitch], f, 1, 2)
        else:
            either(slice(None), f, 1, 2)
    for f, c in firm:
        if f < looks:
            out[f, c] = YES
    return out


class Pieces:
    """Pieces of music as the net is shown them, with their marks."""

    def __init__(self):
        self.frames: list[np.ndarray] = []
        self.marks: list[np.ndarray] = []
        self.kind: list[str] = []
        self.rate: list[int] = []
        self.name: list[str] = []

    def add(self, kind: str, frames: np.ndarray, marks: np.ndarray, rate: int, name: str) -> None:
        n = min(len(frames), len(marks))
        self.frames.append(frames[:n].astype(np.float16))
        self.marks.append(marks[:n])
        self.kind.append(kind)
        self.rate.append(rate)
        self.name.append(name)

    def through_rooms(self, root: str) -> Pieces:
        """Those of the pieces that were also heard through a room drawn for
        each (under `root`, a folder for each kind: `write_drum_frames` and
        `write_made_up_lessons` with `BUTTERCANDY_CAPTURE=draw`), with the
        marks of the clean ones: the two are in step."""
        out = Pieces()
        for i, (marks, kind, rate, name) in enumerate(zip(self.marks, self.kind, self.rate, self.name)):
            heard = self.in_a_room(root, i)
            if heard is not None:
                out.add(kind + ", rooms", heard, marks, rate, name)
        return out

    def in_a_room(self, root: str, i: int) -> np.ndarray | None:
        """The looks of piece `i` as it was heard through a room, if it was."""
        folder = {"made up": "kit", "stemgmd+band": "stemgmd-band", NONE: "no-drums"}.get(self.kind[i], self.kind[i])
        paths = [os.path.join(root, folder, self.name[i] + ending) for ending in (".frames", ".flac.frames", ".wav.frames")]
        path = next((path for path in paths if os.path.exists(path)), None)
        if path is None:
            return None
        heard, at = read_frames(path)
        assert at == self.rate[i] and len(heard) <= len(self.frames[i]) + 2, f"{path} is not in step with the clean one"
        return heard

    def laid_in_rooms(self, root: str, clean: torch.Tensor) -> torch.Tensor:
        """The looks as `laid_out` lays them, those of each piece that was
        also heard through a room (see `through_rooms`) as they were there."""
        out, at, of, pieces = clean.clone(), 0, 0, 0
        for i, frames in enumerate(self.frames):
            at += FRAMES
            heard = self.in_a_room(root, i)
            if heard is not None:
                n = min(len(heard), len(frames))
                out[at : at + n] = torch.from_numpy(heard[:n].astype(np.float16))
                of, pieces = of + n, pieces + 1
            at += len(frames)
        print(f"{pieces} of the {len(self.frames)} pieces heard through a room as well, {of * PACE / 3600:.1f} hours", flush=True)
        return out

    def hours(self) -> float:
        return sum(len(f) for f in self.frames) * PACE / 3600

    def laid_out(self, times: dict[str, int] | None = None) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        """Every piece end to end, with nothing (as before the sound began)
        for the first looks of each to look back on; the marks; and which
        looks are a piece's own (those of a kind in `times`, so many times
        over: they are then taught on that much more often)."""
        gap = np.zeros((FRAMES, FRAME), np.float16)
        frames = np.concatenate([x for f in self.frames for x in (gap, f)])
        marks = np.concatenate([x for m in self.marks for x in (np.full((FRAMES, 3), EITHER, np.uint8), m)])
        own, at = [], 0
        for f, kind in zip(self.frames, self.kind):
            own += [np.arange(at + FRAMES, at + FRAMES + len(f))] * (times or {}).get(kind, 1)
            at += FRAMES + len(f)
        return torch.from_numpy(frames), torch.from_numpy(marks), torch.from_numpy(np.concatenate(own))


def shown(frames: torch.Tensor, at: torch.Tensor) -> torch.Tensor:
    """What the net is shown at looks `at`: as `gather` in drums.rs."""
    s, l, n = 2 * SHORT, 2 * SHORT + LONG, 2 * SHORT + LONG + NOISE
    parts = [frames[at - lag, :SHORT] for lag in range(FRAMES)]
    parts.append(frames[at, SHORT:s])
    parts += [frames[at - lag, s:l] for lag in LONG_LAGS]
    parts += [frames[at - lag, l:n] for lag in NOISE_LAGS]
    parts += [frames[at - lag, n:] for lag in LOW_LAGS]
    return torch.cat(parts, 1).float()


def made_up(pieces: Pieces, held: Pieces, root: str, hold_from: int = 2400) -> None:
    for name in sorted(os.listdir(root)):
        if not name.endswith(".frames"):
            continue
        frames, rate = read_frames(os.path.join(root, name))
        with open(os.path.join(root, name[:-7] + ".marks"), "rb") as f:
            m = np.frombuffer(f.read(), np.uint8).reshape(-1, 3)
        (held if int(name[:-7]) >= hold_from else pieces).add("made up", frames, m, rate, name[:-7])


def egmd(pieces: Pieces, held: Pieces, data: str, frames_root: str) -> None:
    with open(os.path.join(data, "e-gmd-v1.0.0.csv")) as f:
        rows = list(csv.DictReader(f))
    for row in rows:
        # (Heard from the .wav E-GMD came as, or from the FLAC it may since
        # have been made, which holds the same samples.)
        path = os.path.join(frames_root, row["audio_filename"] + ".frames")
        if not os.path.exists(path):
            path = os.path.join(frames_root, row["audio_filename"].removesuffix(".wav") + ".flac.frames")
        if not os.path.exists(path):
            continue
        try:
            notes = midi.notes(os.path.join(data, row["midi_filename"]))
        except (OSError, ValueError, IndexError):
            continue
        frames, rate = read_frames(path)
        to = pieces if row["split"] == "train" else held if row["split"] == "validation" else None
        if to is not None:
            to.add("e-gmd", frames, marks(notes, len(frames), rate), rate, row["audio_filename"].removesuffix(".wav"))


# StemGMD's hits sound some 4 ms sooner after the MIDI that struck them than
# E-GMD's do (the steepest rise around lone firm hits, measured on both), so
# its notes are moved that much to agree.
STEMGMD_SOONER = 0.004


def stemgmd(pieces: Pieces, held: Pieces, data: str, frames_root: str, every: int = 1, kind: str = "stemgmd") -> None:
    """StemGMD's mixtures (mix/<drummer>/<session>/<kit>/<take>.wav, each the
    sum of the take's stems through one kit, or the same under a band), with
    GMD's MIDI and splits, which are E-GMD's too: what is kept back of one is
    kept back of both."""
    with open(os.path.join(data, "info.csv")) as f:
        split = {row["midi_filename"].removesuffix(".mid"): row["split"] for row in csv.DictReader(f)}
    found = sorted(
        os.path.join(root, name) for root, _, names in os.walk(frames_root) for name in names if name.endswith(".frames")
    )
    for path in found[:: max(every, 1)]:
        drummer, session, _kit, take = os.path.relpath(path, frames_root).split(os.sep)
        take = os.path.splitext(take.removesuffix(".frames"))[0]
        to = {"train": pieces, "validation": held}.get(split.get(f"{drummer}/{session}/{take}", ""))
        if to is None:
            continue
        try:
            notes = midi.notes(os.path.join(data, "midi", drummer, session, take + ".mid"))
        except (OSError, ValueError, IndexError):
            continue
        for note in notes:
            note.on -= STEMGMD_SOONER
        frames, rate = read_frames(path)
        name = os.path.splitext(os.path.relpath(path, frames_root).removesuffix(".frames"))[0]
        to.add(kind, frames, marks(notes, len(frames), rate), rate, name)


def slakh_stems(track: str) -> dict[str, dict[str, str]]:
    """What a Slakh track's metadata says of each of its parts."""
    stems: dict[str, dict[str, str]] = {}
    now = None
    with open(os.path.join(track, "metadata.yaml")) as f:
        for line in f:
            if line.startswith("  S") and line.rstrip().endswith(":"):
                now = stems.setdefault(line.strip()[:-1], {})
            elif now is not None and line.startswith("    ") and ":" in line:
                key, value = line.strip().split(":", 1)
                now[key] = value.strip()
            elif not line.startswith(" "):
                now = None
    return stems


def slakh(pieces: Pieces, held: Pieces, data: str, frames_root: str, limit: int | None) -> None:
    for split, to in (("train", pieces), ("validation", held)):
        folder = os.path.join(frames_root, split)
        if not os.path.isdir(folder):
            continue
        for track in sorted(os.listdir(folder))[: limit if split == "train" else (limit or 0) // 8 or None]:
            path = os.path.join(folder, track, "mix.flac.frames")
            if not os.path.exists(path):
                continue
            notes: list[midi.Note] = []
            for stem, of in slakh_stems(os.path.join(data, split, track)).items():
                if of.get("is_drum") == "true" and of.get("audio_rendered") == "true":
                    try:
                        notes += midi.notes(os.path.join(data, split, track, "MIDI", stem + ".mid"))
                    except (OSError, ValueError, IndexError):
                        pass
            frames, rate = read_frames(path)
            to.add("slakh", frames, marks(sorted(notes, key=lambda n: n.on), len(frames), rate), rate, f"{split}/{track}/mix")


def without(pieces: Pieces, held: Pieces, root: str, hold: int = 12) -> None:
    """Music without drums, and people talking: nothing in it is a hit."""
    found = sorted(os.path.relpath(os.path.join(d, n), root) for d, _, names in os.walk(root) for n in names if n.endswith(".frames"))
    for i, name in enumerate(found):
        frames, rate = read_frames(os.path.join(root, name))
        to = held if i % hold == hold - 1 else pieces
        to.add(NONE, frames, np.full((len(frames), 3), NO, np.uint8), rate, name.removesuffix(".frames"))


def heard_anew(
    clean: torch.Tensor,
    to: torch.Tensor,
    rooms: drum_rooms.Rooms,
    share: float,
    narrow: float,
    dice: np.random.Generator,
    heard: torch.Tensor | None = None,
    of_those: float = 0.0,
) -> None:
    """Puts the looks of `clean` into `to`: a `share` of their stretches (of
    half a minute) as they would be heard through a room, another one each
    time, and of all of them a share `narrow` with nothing above 8 kHz. Of
    the stretches in a room a share `of_those` is taken from `heard`: the
    same looks as they were heard through one."""
    long, lead, at_once = 6000, drum_rooms.LEAD, 96
    for at in range(0, len(clean), 1 << 22):
        to[at : at + (1 << 22)] = clean[at : at + (1 << 22)].to(to.device)
    starts = np.arange(lead + dice.integers(long), len(clean) - long, long)
    room, cut = dice.random(len(starts)) < share, dice.random(len(starts)) < narrow
    was = room & (dice.random(len(starts)) < of_those) if heard is not None else np.zeros(len(starts), bool)
    for s in starts[was & ~cut].tolist():
        to[s : s + long] = heard[s : s + long].to(to.device)
    for some, source, through in ((room & ~was, clean, True), (cut & ~room, clean, False), (cut & was, heard, False)):
        some = np.flatnonzero(some)
        for k in range(0, len(some), at_once):
            of = some[k : k + at_once]
            looks = torch.stack([source[s - lead : s + long] for s in starts[of].tolist()]).to(rooms.device)
            if through:
                looks = rooms.imitated(looks, torch.from_numpy(cut[of]).to(rooms.device))
            else:
                looks = rooms.narrowed(looks)
            looks = looks[:, lead:].to(to.dtype)
            for s, stretch in zip(starts[of].tolist(), looks):
                to[s : s + long] = stretch


def struck(likely: np.ndarray, c: int, sure: float, rate: int) -> np.ndarray:
    """When drum `c` was struck (seconds), going by what the net made of each
    look: as `Drums::hear` tells it."""
    hop = hop_of(rate)
    out, last = [], -1e9
    for f in np.flatnonzero(likely[:, c] >= sure):
        at = (f + 1) * hop / rate
        if at - last >= APART[c] - 1e-9:
            out.append(at)
            last = at
    return np.array(out)


def score(likely: np.ndarray, m: np.ndarray, c: int, sure: float, rate: int) -> tuple[int, int, int]:
    """Hits heard, hits there were, and hits told that were none, for drum
    `c` of one piece. A hit told where the marks say either is no mistake."""
    hop = hop_of(rate)
    told = np.round(struck(likely, c, sure, rate) * rate / hop).astype(int) - 1
    there = np.flatnonzero(m[:, c] == YES)
    heard = sum(1 for f in there if ((told >= f - 2) & (told <= f + 4)).any())
    stray = 0
    for f in told:
        near = m[max(f - 4, 0) : f + 3, c]
        if not (near == YES).any() and not (near == EITHER).any():
            stray += 1
    return heard, len(there), stray


@torch.no_grad()
def check(net: nn.Module, held: Pieces, mean, dev, device, sure=(0.4, 0.5, 0.6)) -> dict:
    """How well the drums of the held-back pieces are heard, kind by kind:
    for each drum, the share of hits heard, of those told the share that
    were hits, and F (percent), at each of `sure`; and how many told were
    none, a minute."""
    net.eval()
    sums: dict = {}
    minutes: dict = {}
    for frames, m, kind, rate in zip(held.frames, held.marks, held.kind, held.rate):
        padded = torch.from_numpy(np.concatenate([np.zeros((FRAMES, FRAME), np.float16), frames])).to(device)
        at = torch.arange(FRAMES, len(padded), device=device)
        likely = torch.sigmoid(net((shown(padded, at) - mean) / dev)).cpu().numpy()
        minutes[kind] = minutes.get(kind, 0.0) + len(frames) * PACE / 60
        for s in sure:
            for c in range(3):
                a = sums.setdefault((kind, s, c), [0, 0, 0])
                for i, v in enumerate(score(likely, m, c, s, rate)):
                    a[i] += v
    out = {}
    for (kind, s, c), (heard, there, stray) in sums.items():
        recall = heard / max(there, 1)
        precision = heard / max(heard + stray, 1)
        out[(kind, s, c)] = (100 * recall, 100 * precision, 200 * recall * precision / max(recall + precision, 1e-9), stray / minutes[kind])
    return out


def written(net: nn.Sequential, mean: torch.Tensor, dev: torch.Tensor) -> bytes:
    """The net as src/audio/drums.rs reads it, with the scale of its inputs
    folded into its first layer."""
    layers = [l for l in net if isinstance(l, nn.Linear)]
    out = b"bcdrums1" + struct.pack("<I", len(layers))
    for i, layer in enumerate(layers):
        w, b = layer.weight.detach().double().cpu(), layer.bias.detach().double().cpu()
        if i == 0:
            w = w / dev.double().cpu()
            b = b - w @ mean.double().cpu()
        out += struct.pack("<II", w.shape[1], w.shape[0])
        out += w.float().numpy().astype("<f4").tobytes() + b.float().numpy().astype("<f4").tobytes()
    return out


def options() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--made-up", help="folder of the made-up pieces' .frames and .marks")
    ap.add_argument("--egmd", nargs=2, metavar=("SET", "FRAMES"), help="E-GMD, and its .frames")
    ap.add_argument("--slakh", nargs=2, metavar=("SET", "FRAMES"), help="Slakh2100, and its .frames")
    ap.add_argument("--stemgmd", nargs=2, metavar=("SET", "FRAMES"), help="StemGMD's mixtures and MIDI, and their .frames")
    ap.add_argument("--stemgmd-every", type=int, default=1, help="take every so many of StemGMD's mixtures")
    ap.add_argument("--stemgmd-band", nargs=2, metavar=("SET", "FRAMES"), help="StemGMD's MIDI, and the .frames of its takes under a band")
    ap.add_argument(
        "--choose",
        choices=("all", "app"),
        default="all",
        help="choose the best round on all three drums as sure as 0.5 (all), or on what the app takes of the net: the snare as sure as 0.4 and the hat as 0.5 (app; and the kick as 0.5 where it is heard through rooms)",
    )
    ap.add_argument("--rooms", type=float, default=0.0, help="the share of the looks heard through a room imitated on them")
    ap.add_argument("--small", type=float, default=0.0, help="of the rooms imitated, the share with a speaker as small as a laptop's")
    ap.add_argument("--heard", metavar="FRAMES", help="the pieces' .frames as they were heard through rooms, as --kept-rooms has those kept back")
    ap.add_argument("--heard-share", type=float, default=0.5, help="the share of the looks in a room that is taken from --heard")
    ap.add_argument("--narrow", type=float, default=0.0, help="the share with nothing above 8 kHz")
    ap.add_argument("--kept-rooms", help="the .frames of pieces kept back as heard through drawn rooms, a folder for each set: to check on beside the clean ones")
    ap.add_argument("--slakh-limit", type=int, default=None, help="take only so many Slakh tracks")
    ap.add_argument("--without", metavar="FRAMES", help="the .frames of music without drums, and of people talking")
    ap.add_argument("--without-times", type=int, default=1, help="how many times over it counts")
    ap.add_argument("--made-up-times", type=int, default=1, help="how many times over the made-up pieces count")
    ap.add_argument("--out", required=True, help="where the net goes ({seed} stands for its seed)")
    ap.add_argument("--net", default="128,64", help="the sizes of the hidden layers")
    ap.add_argument("--rounds", type=int, default=8, help="times through the looks")
    ap.add_argument("--batch", type=int, default=4096)
    ap.add_argument("--seed", default="1", help="one, or several with commas between: a net is taught with each")
    return ap


def lessons(args: argparse.Namespace) -> tuple[tuple[torch.Tensor, torch.Tensor, torch.Tensor], list[Pieces], torch.Tensor | None]:
    """The looks to teach on, laid out; the pieces kept back to check on; and
    the looks once more as they were heard through rooms, if asked for."""
    pieces, held = Pieces(), Pieces()
    if args.made_up:
        made_up(pieces, held, os.path.expanduser(args.made_up))
    if args.egmd:
        egmd(pieces, held, *map(os.path.expanduser, args.egmd))
    if args.slakh:
        slakh(pieces, held, *map(os.path.expanduser, args.slakh), args.slakh_limit)
    if args.stemgmd:
        stemgmd(pieces, held, *map(os.path.expanduser, args.stemgmd), args.stemgmd_every)
    if args.stemgmd_band:
        stemgmd(pieces, held, *map(os.path.expanduser, args.stemgmd_band), kind="stemgmd+band")
    if args.without:
        without(pieces, held, os.path.expanduser(args.without))
    for kind in sorted(set(pieces.kind)):
        n = [len(f) for f, k in zip(pieces.frames, pieces.kind) if k == kind]
        k = [len(f) for f, k in zip(held.frames, held.kind) if k == kind]
        print(f"{kind}: {len(n)} pieces, {sum(n) * PACE / 3600:.1f} hours; {len(k)} kept back, {sum(k) * PACE / 3600:.1f} hours")
    checked = [held]
    if args.kept_rooms:
        checked.append(held.through_rooms(os.path.expanduser(args.kept_rooms)))
        for kind in sorted(set(checked[1].kind)):
            k = [len(f) for f, k in zip(checked[1].frames, checked[1].kind) if k == kind]
            print(f"{kind}: {len(k)} kept back, {sum(k) * PACE / 3600:.1f} hours")
    laid = pieces.laid_out({"made up": args.made_up_times, NONE: args.without_times})
    print(f"{len(laid[2])} looks; kicks {', snares '.join(str((laid[1][:, c] == YES).sum().item()) for c in range(2))}, hats {(laid[1][:, 2] == YES).sum().item()}", flush=True)
    if not args.heard:
        return laid, checked, None
    # (The pieces themselves are laid out already, gigabytes of them: only how
    # long each is still counts.)
    pieces.frames = [np.empty((len(f), 0), np.float16) for f in pieces.frames]
    return laid, checked, pieces.laid_in_rooms(os.path.expanduser(args.heard), laid[0])


def main() -> None:
    args = options().parse_args()
    laid, checked, heard = lessons(args)
    for seed in args.seed.split(","):
        teach(args, int(seed), *laid, checked, args.out.replace("{seed}", seed), heard)


def teach(args, seed: int, frames: torch.Tensor, m: torch.Tensor, own: torch.Tensor, checked: list[Pieces], to: str, heard: torch.Tensor | None = None) -> None:
    """Teaches a net on the looks `own` of `frames`, marked `m`, and writes
    it to `to` as it was after the round that did best on the pieces kept
    back (those heard clean and, if there are any, those heard through
    rooms, which count as much)."""
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    torch.manual_seed(seed)
    torch.cuda.empty_cache()  # (what the last lesson held)
    # (The pieces on the GPU where they fit, with the order of the looks drawn
    # anew each round: picking each batch's looks out of the pieces is most
    # of the work. The order is drawn on the CPU, where drawing it takes none
    # of the room the pieces need: 2026-12-13, 90 million looks, StemGMD under
    # a band among them, ran the GPU out of memory as it drew their order.)
    assert len(frames) < 2**31
    own, clean = own.to(torch.int32), frames
    if device.type == "cuda" and frames.numel() * 2 + m.numel() + own.numel() * 8 + 1.5e9 < torch.cuda.mem_get_info()[0]:
        frames, m = frames.to(device), m.to(device)
    rooms = None
    if args.rooms or args.narrow:
        # (Heard anew before each round: the clean looks stay as they are.)
        rooms, dice = drum_rooms.Rooms(seed, device), np.random.default_rng(seed)
        rooms.small = args.small
        frames = frames.clone() if frames is clean else frames
        heard_anew(clean, frames, rooms, args.rooms, args.narrow, dice, heard, args.heard_share)

    # What each input usually reads and how far it strays, so the net is shown
    # them all on one scale.
    sample = shown(frames, own[torch.randint(len(own), (200_000,))].to(frames.device))
    mean, dev = sample.mean(0).to(device), sample.std(0).clamp(min=1e-2).to(device)

    sizes = [INPUTS] + [int(n) for n in args.net.split(",")] + [3]
    layers: list[nn.Module] = []
    for a, b in zip(sizes, sizes[1:]):
        layers += [nn.Linear(a, b), nn.ReLU()]
    net = nn.Sequential(*layers[:-1]).to(device)
    steps = args.rounds * (len(own) // args.batch)
    opt = torch.optim.AdamW(net.parameters(), lr=2e-3, weight_decay=1e-5)
    plan = torch.optim.lr_scheduler.OneCycleLR(opt, 2e-3, total_steps=steps, pct_start=0.03)
    began, best = time.time(), -1.0
    step = 0
    for round in range(args.rounds):
        net.train()
        order = at = None  # (the last round's order goes before the next is drawn)
        if rooms is not None and round:
            heard_anew(clean, frames, rooms, args.rooms, args.narrow, dice, heard, args.heard_share)
        order = own[torch.randperm(len(own), dtype=own.dtype)].to(frames.device)
        lately = []
        for k in range(len(own) // args.batch):
            at = order[k * args.batch : (k + 1) * args.batch]
            x = ((shown(frames, at).to(device, non_blocking=True)) - mean) / dev
            want = m[at].to(device)
            out = net(x)
            weight = torch.where(want == YES, DEAR, 1.0) * (want != EITHER)
            loss = (nn.functional.binary_cross_entropy_with_logits(out, (want == YES).float(), reduction="none") * weight).sum() / len(at)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            opt.step()
            plan.step()
            lately.append(loss.item())
            step += 1
        print(f"round {round + 1}  {time.time() - began:.0f} s  wrong by {np.mean(lately):.4f} a look")
        total = []
        for k, held in enumerate(checked):
            scores = check(net, held, mean, dev, device)
            chosen = [(0.4, 1), (0.5, 2)] if args.choose == "app" else [(0.5, 0), (0.5, 1), (0.5, 2)]
            if args.choose == "app" and k:
                chosen.insert(0, (0.5, 0))
            theirs = []
            for kind in sorted({k[0] for k in scores}):
                row = [f"  {kind:8}"]
                if kind.startswith(NONE):
                    print("  ".join(row + ["told a minute: " + ", ".join(f"{drum} {scores[(kind, 0.5, c)][3]:.1f}" for c, drum in enumerate(DRUMS))]))
                    continue
                for c, drum in enumerate(DRUMS):
                    r, p, f, _ = scores[(kind, 0.5, c)]
                    row.append(f"{drum} {r:3.0f}/{p:3.0f} F {f:4.1f}")
                theirs += [scores[(kind, s, c)][2] for s, c in chosen]
                best_sure = max((0.4, 0.5, 0.6), key=lambda s: sum(scores[(kind, s, c)][2] for c in range(3)))
                row.append(f"(best when {best_sure} sure: " + " ".join(f"{scores[(kind, best_sure, c)][2]:.1f}" for c in range(3)) + ")")
                print("  ".join(row))
            total.append(np.mean(theirs))
        if np.mean(total) > best:
            best = float(np.mean(total))
            with open(os.path.expanduser(to), "wb") as f:
                f.write(written(net, mean, dev))
            print(f"  written to {to} (mean F {', '.join(f'{t:.1f}' for t in total)})", flush=True)


if __name__ == "__main__":
    main()
