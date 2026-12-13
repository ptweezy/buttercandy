"""The mind: a small net that is shown the looks of the music as it plays and
says what it makes of the song. src/audio/mind.rs runs the same net in the
app, number for number: what is changed here must be changed there.

Twice a second it looks at the last second of looks (a "chunk"), together
with the rhythm of the last eight seconds. What it makes of that it holds
against what it has made of the last few seconds and of the last half
minute (a song sounds like itself, and like no other), and so it does
with the song's fingerprint: what another net, taught to tell any two
songs apart (teach_same.py), makes of the same chunk. From all it has seen
so far it answers:

  0  another song has just begun
  1  the song ends within 5 seconds
  2  ... within 10 seconds
  3  ... within 20 seconds
  4  how far through the song the music is (0..1)
  5  within a few seconds the music lifts: grows far louder, or its kick
     comes back
  6  ... falls away
  7  ... goes over to another part
  8  drums are playing
  9  ... a bass, 10 a guitar, 11 keys, 12 strings, 13 winds, 14 a synth
"""

from __future__ import annotations

import struct

import numpy as np
import torch
from torch import nn

from looks import BANDS, CLASSES, FLUX, HITS, MEASURES, WIDTH
from streams import ANSWERS, CHUNK, EVERY

MAGIC = b"bcmind02"

# How far below a chunk's own level sound still counts (log10 of power), and
# how loud counts as sound at all.
DEPTH = 5.0
SOUND = -8.0
# How fast the usual level follows the music up and down, per chunk.
UP = 1.0 - float(np.exp(-0.5 / 5.0))
DOWN = 1.0 - float(np.exp(-0.5 / 20.0))
# The rhythm: how alike the new sound of the last `SPAN` looks is to itself
# a little later, for each of `LAGS` delays from `LAG` looks up (0.15 s to
# 2.1 s: a beat, at any tempo, and a bar of most).
SPAN = 160
LAG, LAGS = 3, 40
# What has been made of the music lately, and for longer: how much of the
# way each goes toward what is made of a chunk (4 s and 30 s).
LATELY = 1.0 - float(np.exp(-0.5 / 4.0))
LONGER = 1.0 - float(np.exp(-0.5 / 30.0))


def slowly(seen: torch.Tensor, rate: float, start: torch.Tensor | None) -> torch.Tensor:
    """What `seen` [streams, chunks, wide] has been on the whole up to each
    chunk: an average that goes `rate` of the way toward each chunk in turn,
    from `start` (or from the first chunk itself)."""
    keep = 1.0 - rate
    now = (seen[:, 0] if start is None else start).double()
    out = []
    # (In stretches, so that the powers of `keep` stay within reach.)
    for part in seen.double().split(256, 1):
        k = torch.arange(1, part.shape[1] + 1, dtype=torch.float64, device=seen.device)
        total = torch.cumsum(part * (rate * keep**-k)[None, :, None], 1)
        part = (now[:, None, :] + total) * (keep**k)[None, :, None]
        now = part[:, -1]
        out.append(part)
    return torch.cat(out, 1).to(seen.dtype)


class Evened(nn.Module):
    """A layer whose outputs are evened out while it is taught: each brought
    to the same middle and spread over the pieces it is shown at once, so
    that no layer's numbers run away from the next one's. Once taught, the
    evening is a plain scaling of the layer's own weights, and is written
    into them: the app's net knows nothing of it."""

    def __init__(self, layer: nn.Module, plain: bool):
        super().__init__()
        self.layer = layer
        outs = layer.weight.shape[0]
        many = nn.BatchNorm2d if isinstance(layer, nn.Conv2d) else nn.BatchNorm1d
        self.even = nn.Identity() if plain else many(outs)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return self.even(self.layer(x))

    def rows(self) -> list[torch.Tensor]:
        """The layer's weights and its bias, with the evening written in."""
        w, b = self.layer.weight.detach(), self.layer.bias.detach()
        if isinstance(self.even, nn.Identity):
            return [w, b]
        e = self.even
        scale = e.weight.detach() / torch.sqrt(e.running_var + e.eps)
        return [w * scale.reshape(-1, *[1] * (w.ndim - 1)), (b - e.running_mean) * scale + e.bias.detach()]


class Mind(nn.Module):
    """`plain` is the net as the app has it, read back from its weights:
    with nothing left to even out."""

    def __init__(self, wide: int = 96, memory: int = 128, plain: bool = False, same: nn.Module | None = None):
        super().__init__()
        # The fingerprint net (net.py's, as teach_same.py taught it): the
        # mind is taught what to make of its fingerprints, and it is left
        # as it is.
        self.same = same
        self.print = 0
        if same is not None:
            same.requires_grad_(False)
            self.print = same.answer.out_features

        def conv(a: int, b: int) -> Evened:
            return Evened(nn.Conv2d(a, b, 3, padding=1), plain)

        # The spectrum of a chunk: 20 looks by 64 bands.
        self.spec = nn.ModuleList([conv(1, 16), conv(16, 32), conv(32, 48), conv(48, 64)])
        self.spec_out = Evened(nn.Linear(64 * (BANDS // 8), wide), plain)
        # The rest of it: the notes and the new sound, look by look. (Not
        # the hits or the measures, though a look holds them: those are
        # weighed against what the analyzer heard before, so they are not
        # the same after a leap in the music as in a song heard from its
        # start, and a net shown them learns to tell the two apart by that.)
        self.rest = Evened(nn.Conv1d(HITS - BANDS, 32, 5, padding=2), plain)
        self.rest_out = Evened(nn.Linear(64, 32), plain)
        self.rhythm = Evened(nn.Linear(LAGS, 24), plain)
        self.chunk = Evened(nn.Linear(wide + 32 + 3 + 24, wide), plain)
        # What is made of a chunk, against the last seconds and half minute.
        # (And the fingerprint against the same: itself, the two
        # differences, and how alike each two of the three are.)
        self.against = Evened(nn.Linear(3 * wide + (3 * self.print + 3 if same is not None else 0), wide), plain)
        # (Only while it is taught: some of what it made of a chunk is kept
        # from it, so that it leans on no one thing.)
        self.forget = nn.Dropout(0.25)
        self.memory = nn.GRU(wide, memory, batch_first=True)
        self.answer = nn.Linear(memory, ANSWERS)

    def train(self, mode: bool = True):
        super().train(mode)
        if self.same is not None:
            self.same.eval()
        return self

    def printed(self, looks: torch.Tensor, before: torch.Tensor | None) -> torch.Tensor:
        """The fingerprint of each chunk, [streams, chunks, numbers]: what
        the fingerprint net makes of each look (brought to a length of
        one), averaged over the chunk. `before` is the looks that came
        just before these, where the stream goes on from another."""
        with torch.no_grad(), torch.autocast(looks.device.type, enabled=False):
            heard = looks.float() if before is None else torch.cat([before.float(), looks.float()], 1)
            made = nn.functional.normalize(self.same(heard), dim=-1)
            if before is not None:
                made = made[:, before.shape[1] :]
            return made.unfold(1, CHUNK, EVERY).mean(-1)

    def shown(self, looks: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
        """Looks [streams, looks, WIDTH] as the net is shown them: each
        chunk's spectrum [streams, chunks, CHUNK, BANDS], the rest of it
        [streams, chunks, HITS - BANDS, CHUNK], three numbers of how loud
        it is [streams, chunks, 3], and the rhythm of the looks up to it
        [streams, chunks, LAGS]. (Before the first look there was nothing.)"""
        chunks = looks.unfold(1, CHUNK, EVERY).permute(0, 1, 3, 2)
        power = chunks[..., :BANDS]
        level = torch.log10(power.sum(-1).mean(-1) + 1e-10)
        floor = 10.0 ** (level - DEPTH)
        at = lambda x: (torch.log10(x + floor[..., None, None]) - level[..., None, None]).clamp(-DEPTH, 1.5)
        spec = (at(power) + 2.5) / 1.5
        rest = ((at(chunks[..., CLASSES:HITS] ** 2) + 2.5) / 1.5).transpose(2, 3)
        # The usual level: follows the music up within seconds, down slowly.
        usual = torch.zeros_like(level)
        now = torch.full_like(level[:, 0], float("nan"))
        for c in range(level.shape[1]):
            here = level[:, c]
            heard = here > SOUND
            rate = torch.where(here > now, UP, DOWN)
            moved = torch.where(now.isnan(), here, now + rate * (here - now))
            now = torch.where(heard, moved, now)
            usual[:, c] = now
        usual = torch.where(usual.isnan(), level, usual)
        before = torch.cat([level[:, :1], level[:, :-1]], 1)
        loud = torch.stack(
            [(level - usual).clamp(-6, 2) / 2.0, (level - before).clamp(-3, 3), (level > SOUND).float()],
            -1,
        )
        # The rhythm: the new sound of all five bands together, look by look
        # (its root, so that the loudest hits are not all there is), and how
        # alike it is to itself each of `LAGS` delays later.
        new = looks[..., FLUX:HITS].sum(-1).clamp(min=0).sqrt()
        new = nn.functional.pad(new, (SPAN - CHUNK, 0)).unfold(1, SPAN, EVERY)
        new = new - new.mean(-1, keepdim=True)
        power = torch.fft.rfft(new, 256).abs() ** 2
        rhythm = torch.fft.irfft(power, 256)[..., LAG : LAG + LAGS] / ((new * new).sum(-1, keepdim=True) + 1e-9)
        return spec, rest, loud, rhythm

    def seen(self, spec: torch.Tensor, rest: torch.Tensor, loud: torch.Tensor, rhythm: torch.Tensor) -> torch.Tensor:
        """What is made of each chunk, [chunks in all, wide]."""
        x = spec.reshape(-1, 1, CHUNK, BANDS)
        pools = [(1, 2), (2, 2), (2, 2), None]
        for conv, pool in zip(self.spec, pools):
            x = torch.relu(conv(x))
            if pool:
                x = nn.functional.max_pool2d(x, pool)
        x = torch.relu(self.spec_out(x.mean(2).flatten(1)))
        r = torch.relu(self.rest(rest.reshape(-1, HITS - BANDS, CHUNK)))
        r = torch.relu(self.rest_out(torch.cat([r.mean(-1), r.amax(-1)], -1)))
        b = torch.relu(self.rhythm(rhythm.reshape(-1, LAGS)))
        # (Kept within -1..1: it is averaged over half a minute, and what is
        # averaged must not be able to run away.)
        return torch.tanh(self.chunk(torch.cat([x, r, loud.reshape(-1, 3), b], -1)))

    def forward(self, looks: torch.Tensor, state: torch.Tensor | None = None, before: torch.Tensor | None = None):
        """What it answers after each chunk, [streams, chunks, ANSWERS]
        (before the squashing to 0..1), and what it remembers at the end:
        the memory, and what it has made of the music lately and for
        longer (and the same of its fingerprint). `before`: see `printed`."""
        prints = self.printed(looks, before) if self.same is not None else None
        spec, rest, loud, rhythm = self.shown(looks)
        streams, chunks = spec.shape[:2]
        # (The filters may be run at half precision, where the teaching asks
        # for it: they are most of the work. Not what follows them, whose
        # sums over a whole stream need all of it.)
        seen = self.seen(spec, rest, loud, rhythm).reshape(streams, chunks, -1).float()
        with torch.autocast(looks.device.type, enabled=False):
            return self.remembered(seen, state, prints)

    def remembered(self, seen: torch.Tensor, state: torch.Tensor | None, prints: torch.Tensor | None = None):
        """The answers after each chunk, from what was made of each."""
        wide, held = seen.shape[-1], self.memory.hidden_size
        marked, late, long = self.print, None, None
        if state is None:
            memory, lately, longer = None, None, None
        else:
            # (A stream with nothing remembered is heard afresh: what it has
            # made of the music so far is what it makes of the first chunk.)
            fresh = (state == 0).all(-1, keepdim=True)
            memory = state[:, :held].contiguous()[None]
            lately = torch.where(fresh, seen[:, 0], state[:, held : held + wide])
            longer = torch.where(fresh, seen[:, 0], state[:, held + wide : held + 2 * wide])
            if marked:
                late = torch.where(fresh, prints[:, 0], state[:, held + 2 * wide : held + 2 * wide + marked])
                long = torch.where(fresh, prints[:, 0], state[:, held + 2 * wide + marked :])
        lately, longer = slowly(seen, LATELY, lately), slowly(seen, LONGER, longer)
        parts = [seen, seen - longer, lately - longer]
        if marked:
            late, long = slowly(prints, LATELY, late), slowly(prints, LONGER, long)
            alike = lambda a, b: (a * b).sum(-1, keepdim=True)
            parts += [prints, prints - long, late - long, alike(prints, long), alike(prints, late), alike(late, long)]
        seen = torch.cat(parts, -1)
        seen = self.forget(torch.relu(self.against(seen.flatten(0, 1)))).reshape(seen.shape[0], seen.shape[1], -1)
        out, memory = self.memory(seen, memory)
        state = torch.cat([memory[0], lately[:, -1], longer[:, -1]] + ([late[:, -1], long[:, -1]] if marked else []), -1)
        return self.answer(self.forget(out)), state

    def rows(self) -> list[torch.Tensor]:
        """The weights, in the order they are written in."""
        rows = []
        for layer in [*self.spec, self.spec_out, self.rest, self.rest_out, self.rhythm, self.chunk, self.against]:
            rows += layer.rows()
        m = self.memory
        rows += [m.weight_ih_l0.detach(), m.bias_ih_l0.detach(), m.weight_hh_l0.detach(), m.bias_hh_l0.detach()]
        rows += [self.answer.weight.detach(), self.answer.bias.detach()]
        return rows

    @classmethod
    def read(cls, path: str, same: nn.Module | None = None) -> "Mind":
        """The net whose weights were written to `path` (with the
        fingerprint net it was taught beside)."""
        net = cls(plain=True, same=same)
        with open(path, "rb") as f:
            data = f.read()
        assert data[:8] == MAGIC, f"{path}: not a mind"
        (count,) = struct.unpack_from("<I", data, 8)
        at = 12
        rows = net.rows()
        assert count == len(rows)
        with torch.no_grad():
            for row in rows:
                (dims,) = struct.unpack_from("<I", data, at)
                shape = struct.unpack_from(f"<{dims}I", data, at + 4)
                at += 4 + 4 * dims
                assert shape == tuple(row.shape), f"{path}: a row of {shape}, {tuple(row.shape)} expected"
                n = int(np.prod(shape))
                row.copy_(torch.from_numpy(np.frombuffer(data, "<f4", n, at).reshape(shape).copy()))
                at += 4 * n
        return net

    def written(self) -> bytes:
        """The weights as src/audio/mind.rs reads them: the magic, how many
        rows of numbers, then each row's shape and its numbers."""
        rows = self.rows()
        out = MAGIC + struct.pack("<I", len(rows))
        for row in rows:
            row = row.float().cpu().numpy()
            out += struct.pack("<I", row.ndim) + struct.pack(f"<{row.ndim}I", *row.shape)
            out += row.astype("<f4").tobytes()
        return out
