"""A net that follows the looks: for every look of the music as it plays, a
few answers about it, from that look and the dozen seconds before it.
src/audio/net.rs runs the same net in the app, number for number: what is
changed here must be changed there.

It is a stack of filters along time, each seeing only what has sounded
(never what is to come), each reaching twice as far back as the one before.
Run over a whole stream at once here, and one look at a time in the app,
it answers the same.

Several of the app's nets are of this one make, each with its own weights
and its own answers: whether this is still the song of a few seconds ago
(teach_same.py), who is playing (teach_who.py), the chord and the key
(teach_chords.py), where the beat and the bar fall (teach_pulse.py).
"""

from __future__ import annotations

import struct

import numpy as np
import torch
from torch import nn

from looks import A_SECOND, BANDS, CLASSES, EARLY, FLUX, HITS, NOTES, SEMIS, WIDTH
from mind import Evened, slowly

MAGIC = b"bcnet001"
# The same net written small: each filter's weights (and the answers') as
# whole numbers of eight bits, with one scale to each of its outputs.
# Measured on the pulse net, that changes none of its scores, and the file
# is a quarter the size.
SMALL = b"bcnet002"
# A net that hears what comes after a look as well as what came before it
# (`centered`), written whole and small.
CENTERED = b"bcnet003"
CENTERED_SMALL = b"bcnet004"

# What the net is shown of a look: the bands, the notes and the new sound,
# each against how loud the music is just now, and two numbers of how loud
# that is. (Not the hits or the measures: see mind.py.) A net may be shown
# more: the single notes (`semis`), and the new sound of the look's first
# half (`early`); which, is told by how many numbers its first filter takes.
SHOWN = HITS + 2
HALVES = WIDTH - EARLY
# How far below the level of the moment sound still counts (log10 of
# power), and how little power counts as silence.
DEPTH = 5.0
SILENT = 1e-8
# How fast the level of the moment and the usual level follow the music:
# the share of the way each goes toward a look's power (half a second, and
# eight seconds).
NOW = 1.0 - float(np.exp(-1.0 / (0.5 * A_SECOND)))
USUAL = 1.0 - float(np.exp(-1.0 / (8.0 * A_SECOND)))
# The filters: how many looks each weighs, and how far apart they lie.
# Together they reach 255 looks back: twelve seconds and three quarters.
REACH = ((3, 1), (3, 2), (3, 4), (3, 8), (3, 16), (3, 32), (3, 64))


def shown(looks: torch.Tensor, semis: bool = False, early: bool = False) -> torch.Tensor:
    """Looks [streams, looks, WIDTH] as the net is shown them,
    [streams, looks, SHOWN and more]. (The levels begin at the first
    look's own.)"""
    power = looks[..., :BANDS].sum(-1, keepdim=True)
    now = torch.log10(slowly(power, NOW, None) + 1e-10)
    usual = torch.log10(slowly(power, USUAL, None) + 1e-10)
    floor = 10.0 ** (now - DEPTH)
    at = lambda x: ((torch.log10(x + floor) - now).clamp(-DEPTH, 1.5) + 2.5) / 1.5
    loud = (now - usual).clamp(-3.0, 3.0) / 3.0
    parts = [at(looks[..., :BANDS]), at(looks[..., CLASSES:HITS] ** 2), loud, (power > SILENT).float()]
    if semis:
        parts.append(at(looks[..., SEMIS:EARLY] ** 2))
    if early:
        parts.append(at(looks[..., EARLY:WIDTH] ** 2))
    return torch.cat(parts, -1)


class Follower(nn.Module):
    """`outs` answers a look. `plain` is the net as the app has it, read
    back from its weights: with nothing left to even out.

    A `centered` net hears as far after a look as before it: each filter
    is centered on its middle look, not its newest, and passes that one
    on. It is run as any other, one look at a time, but its answers come
    `delay` looks late: what it answers at a look is of the look that
    many before it."""

    def __init__(
        self,
        outs: int,
        wide: int = 64,
        reach=REACH,
        plain: bool = False,
        semis: bool = False,
        early: bool = False,
        centered: bool = False,
    ):
        super().__init__()
        self.reach = tuple(reach)
        self.semis, self.early, self.centered = semis, early, centered
        sizes = [SHOWN + NOTES * semis + HALVES * early] + [wide] * len(self.reach)
        self.filters = nn.ModuleList(
            Evened(nn.Conv1d(a, b, k, dilation=d), plain) for (k, d), a, b in zip(self.reach, sizes, sizes[1:])
        )
        # (Only while it is taught: some of what a filter made of the music
        # is kept from the next, so that it leans on no one thing.)
        self.forget = nn.Dropout(0.1)
        self.answer = nn.Linear(wide, outs)

    def forward(self, looks: torch.Tensor) -> torch.Tensor:
        """What it answers at each look, [streams, looks, outs] (before any
        squashing). Before the first look there was nothing."""
        x = shown(looks, self.semis, self.early).transpose(1, 2)
        for (k, d), layer in zip(self.reach, self.filters):
            y = torch.relu(layer(nn.functional.pad(x, ((k - 1) * d, 0))))
            # (Where a filter's output is as wide as its input, the input
            # is passed on beside it: the look it is centered on.)
            if y.shape[1] == x.shape[1]:
                back = self.back(k, d)
                x = self.forget(y) + (nn.functional.pad(x, (back, 0))[..., : x.shape[-1]] if back else x)
            else:
                x = self.forget(y)
        return self.answer(x.transpose(1, 2))

    def back(self, k: int, d: int) -> int:
        """How many looks before its newest a filter is centered on."""
        return (k - 1) // 2 * d if self.centered else 0

    @property
    def delay(self) -> int:
        """How many looks late its answers come."""
        return sum(self.back(k, d) for k, d in self.reach)

    def rows(self) -> list[torch.Tensor]:
        """The weights, in the order they are written in."""
        rows = []
        for layer in self.filters:
            rows += layer.rows()
        return rows + [self.answer.weight.detach(), self.answer.bias.detach()]

    def written(self, small: bool = False) -> bytes:
        """The weights as src/audio/net.rs reads them: the magic, how many
        filters and how far apart each one's looks lie, how many rows of
        numbers, then each row's shape and its numbers. Written `small`,
        a row of weights is one scale for each of its outputs and then
        its numbers in eight bits each, to be multiplied by their scale
        (a row of biases is written as ever)."""
        magic = ((MAGIC, SMALL), (CENTERED, CENTERED_SMALL))[self.centered][small]
        out = magic + struct.pack("<I", len(self.reach))
        out += struct.pack(f"<{len(self.reach)}I", *(d for _, d in self.reach))
        rows = self.rows()
        out += struct.pack("<I", len(rows))
        for row in rows:
            row = row.float().cpu().numpy()
            out += struct.pack("<I", row.ndim) + struct.pack(f"<{row.ndim}I", *row.shape)
            if small and row.ndim > 1:
                flat = row.reshape(row.shape[0], -1)
                scale = np.maximum(np.abs(flat).max(axis=1, keepdims=True), 1e-12) / 127.0
                out += scale.astype("<f4").tobytes() + np.rint(flat / scale).astype(np.int8).tobytes()
            else:
                out += row.astype("<f4").tobytes()
        return out

    @classmethod
    def read(cls, path: str) -> "Follower":
        """The net whose weights were written to `path`."""
        with open(path, "rb") as f:
            data = f.read()
        assert data[:8] in (MAGIC, SMALL, CENTERED, CENTERED_SMALL), f"{path}: not such a net"
        small = data[:8] in (SMALL, CENTERED_SMALL)
        centered = data[:8] in (CENTERED, CENTERED_SMALL)
        (filters,) = struct.unpack_from("<I", data, 8)
        apart = struct.unpack_from(f"<{filters}I", data, 12)
        at = 12 + 4 * filters
        (count,) = struct.unpack_from("<I", data, at)
        at += 4
        rows = []
        for _ in range(count):
            (dims,) = struct.unpack_from("<I", data, at)
            shape = struct.unpack_from(f"<{dims}I", data, at + 4)
            at += 4 + 4 * dims
            n = int(np.prod(shape))
            if small and dims > 1:
                scale = np.frombuffer(data, "<f4", shape[0], at).reshape(-1, 1)
                at += 4 * shape[0]
                row = np.frombuffer(data, np.int8, n, at).reshape(shape[0], -1).astype(np.float32) * scale
                rows.append(torch.from_numpy(row.reshape(shape).copy()))
                at += n
            else:
                rows.append(torch.from_numpy(np.frombuffer(data, "<f4", n, at).reshape(shape).copy()))
                at += 4 * n
        more = rows[0].shape[1] - SHOWN
        assert more in (0, NOTES, HALVES, NOTES + HALVES), f"{path}: a first filter of {rows[0].shape[1]} numbers"
        net = cls(
            rows[-1].shape[0],
            rows[0].shape[0],
            [(rows[2 * i].shape[2], d) for i, d in enumerate(apart)],
            plain=True,
            semis=more >= NOTES,
            early=more in (HALVES, NOTES + HALVES),
            centered=centered,
        )
        with torch.no_grad():
            for mine, row in zip(net.rows(), rows):
                assert mine.shape == row.shape, f"{path}: a row of {tuple(row.shape)}, {tuple(mine.shape)} expected"
                mine.copy_(row)
        return net


def check(net: Follower, looks: np.ndarray) -> bytes:
    """Some looks and what `net` answers at each of them, for the app's own
    net to be held against (the tests in src/audio/net.rs and beside each
    net there). To be written whenever the weights are."""
    net = net.eval().cpu()
    with torch.no_grad():
        answers = net(torch.from_numpy(looks.copy())[None])[0].numpy()
    out = b"bcnetchk" + struct.pack("<II", len(looks), answers.shape[1])
    return out + looks.astype("<f4").tobytes() + answers.astype("<f4").tobytes()


def write(net: Follower, path: str, looks: np.ndarray, small: bool = False) -> None:
    """The weights to `path`, and the check file beside them (`.bin` to
    `.check`): of a net read back from what was written, so that what the
    app is held against is what it is given."""
    with open(path, "wb") as f:
        f.write(net.written(small))
    again = Follower.read(path)
    with open(path[: -len(".bin")] + ".check", "wb") as f:
        f.write(check(again, looks))


def some_looks(path: str, start: float = 20.0, seconds: float = 16.0) -> np.ndarray:
    """A stretch of one song's looks, to check a net against."""
    import looks as looks_of

    looks = looks_of.read(path)
    at = int(start * A_SECOND)
    return np.ascontiguousarray(looks[at : at + int(seconds * A_SECOND)])
