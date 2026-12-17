"""What a room makes of the drum net's looks, imitated on the looks
themselves, for lessons that should hear drums as a microphone does
(teach_drums.py, `--rooms`).

A look (src/audio/drums.rs) is the loudness of some bands against the
loudest the sound has lately been, five milliseconds after the last one. So
the power in each band can be had back from it, but for the piece's own
level, and what a speaker, a room and a microphone do to it can be done to
that: a curve with the low end gone, what rings on from the walls, a floor of
noise and what a microphone does against it, a limiter and a gain control.
Then the looks are taken anew of what comes of it. The ranges are the
simulator's own for teaching (`Condition::draw` in src/audio/capture.rs);
none of the rooms that are measured in is among them.

It is done on the graphics card, anew for every round of a lesson, where
hearing the same hours through the simulator and the analyzer would take a
machine a night and hundreds of gigabytes.
"""

from __future__ import annotations

import math

import numpy as np
import torch

# As src/audio/drums.rs has them.
PACE = 0.005
SHORT, LONG, NOISE, LOW = 21, 8, 5, 4
SHORT_HZ = (35, 70, 110, 160, 220, 300, 400, 510, 640, 800, 1000, 1270, 1600, 2000, 2500, 3200, 4000, 5000, 6400, 8000, 10000, 12700)
LONG_HZ = (30, 42, 55, 70, 90, 115, 150, 190, 250)
NOISE_HZ = (300, 800, 2000, 4500, 8000, 12700)
LOW_HZ = (150, 300, 800, 2000, 4500)
GAIN = 1000.0
# The loudest of late fades, and the slow look follows, this much a look.
FADES, FOLLOWS = PACE / 3.0, 1.0 - math.exp(-PACE / 0.4)
# How many looks back the sound is that the new is weighed against, and what
# share of a band's power a steady noise brings anew by its own flicker, over
# that long (in the short look and in the long one).
SINCE, LOW_SINCE = 4, 6
FLICKERS, LOW_FLICKERS = 0.215, 0.08
# How like noise such a flicker looks, and a burst after a room at the most.
# (Measured on what the simulator's drawn rooms make of the same pieces: less
# than noise would that is as loud all over a band.)
FLICKER, LOW_FLICKER, BURST = 0.17, 0.16, 0.785
LEAST = 0.003
# How long each look is (the short one and the long one), in looks, and how
# long a stretch is heard before what is kept of it.
LENGTHS = (4, 17)
LEAD = 400
# From which band of the short look and of the noise on a sound has nothing
# that was cut off above 8 kHz.
NARROW, NARROW_NOISE = 19, 4


def shares(of: tuple, among: tuple) -> np.ndarray:
    """How much of each band of `among` lies in each of `of`."""
    out = np.zeros((len(of) - 1, len(among) - 1), np.float32)
    for i, (lo, hi) in enumerate(zip(of, of[1:])):
        for j, (a, b) in enumerate(zip(among, among[1:])):
            out[i, j] = max(0.0, min(hi, b) - max(lo, a)) / (b - a)
    return out


def spills(edges: tuple, bin_hz: float) -> np.ndarray:
    """How much of the power in each band a look sees in each of the others,
    beside what it sees of it where it belongs: [seen in, of]. (A look is too
    short to part two low bands cleanly. While both are there it does not
    show; where a speaker leaves nothing of the one, it does.)"""
    bins = np.arange(1, int(edges[-1] / bin_hz) + 3)
    lo, hi = np.array(edges[:-1])[:, None] / bin_hz + 0.5, np.array(edges[1:])[:, None] / bin_hz + 0.5
    share = np.clip(np.minimum(hi, bins + 1.0) - np.maximum(lo, bins), 0.0, 1.0)
    seen = np.zeros((len(edges) - 1, len(edges) - 1))
    for j, (a, b) in enumerate(zip(edges, edges[1:])):
        x = bins[:, None] - np.linspace(a, b, 41)[None] / bin_hz + 1e-6
        window = np.sinc(x) / (1.0 - x * x)
        seen[:, j] = (share @ window**2).mean(1)
    seen /= np.diag(seen)
    return (seen - np.eye(len(seen))).astype(np.float32)


class Rooms:
    """Draws rooms and imitates them, on one device."""

    # The share of the speakers that are small ones (a laptop's, a little
    # box's) beyond those the simulator draws: with nothing to speak of under
    # 150 to 320 Hz. A real laptop that heard itself (2026-12-16) had 21 dB
    # less at 100 Hz and 31 dB less at 62 Hz than in the middle.
    small = 0.0

    def __init__(self, seed: int, device: torch.device | str = "cpu"):
        self.device = torch.device(device)
        self.dice = torch.Generator(self.device).manual_seed(seed)
        # Five places in each band, to know how much of it a curve leaves.
        edges = [np.array(SHORT_HZ, np.float32), np.array(LONG_HZ, np.float32)]
        inside = [np.stack([e[:-1] * (e[1:] / e[:-1]) ** p for p in (0.1, 0.3, 0.5, 0.7, 0.9)], 1) for e in edges]
        self.hz = torch.tensor(np.concatenate(inside), device=self.device)
        wide = np.concatenate([np.diff(e) for e in edges])
        self.wide = torch.tensor(wide, device=self.device)
        self.middle = self.hz[:, 2]
        # How far the power of a noise strays in each band (the natural log
        # of it): the fewer waves of it a look holds, the more.
        waves = wide * np.repeat([0.014, 0.057], [SHORT, LONG])
        self.strays = torch.tensor(1.28 / np.sqrt(np.maximum(waves, 1.0)), dtype=torch.float32, device=self.device)
        self.noise_of = torch.tensor(shares(NOISE_HZ, SHORT_HZ), device=self.device)
        self.low_of = torch.tensor(shares(LOW_HZ, SHORT_HZ), device=self.device)
        spilt = np.zeros((SHORT + LONG, SHORT + LONG), np.float32)
        spilt[:SHORT, :SHORT], spilt[SHORT:, SHORT:] = spills(SHORT_HZ, 46.0), spills(LONG_HZ, 11.5)
        self.spilt = torch.tensor(spilt, device=self.device)
        self.windows = [torch.hann_window(n + 2, periodic=False, device=self.device)[1:-1] for n in LENGTHS]

    # ---- the dice

    def any(self, n: int, lo: float, hi: float) -> torch.Tensor:
        return lo + (hi - lo) * torch.rand(n, generator=self.dice, device=self.device)

    def many(self, n: int, lo: float, hi: float) -> torch.Tensor:
        """As likely in one octave as in another."""
        return torch.exp(self.any(n, math.log(lo), math.log(hi)))

    def some(self, n: int, share: float) -> torch.Tensor:
        return torch.rand(n, generator=self.dice, device=self.device) < share

    def curve(self, n: int, which: str) -> torch.Tensor:
        """How much of each band's power a drawn speaker (or microphone)
        leaves, [n, bands]."""
        hz = self.hz[None]
        db = torch.zeros((n, *self.hz.shape), device=self.device)

        def passes(at: torch.Tensor, order: torch.Tensor, low: bool) -> None:
            nonlocal db
            ratio = hz / at[:, None, None] if low else at[:, None, None] / hz
            db = db - 10.0 * torch.log10(1.0 + ratio ** (2 * order[:, None, None]))

        two_or_four = lambda: torch.where(self.some(n, 0.5), 2.0, 4.0)
        two = torch.full((n,), 2.0, device=self.device)
        if which == "speaker":
            small = self.some(n, self.small)
            passes(torch.where(small, self.many(n, 150, 320), self.many(n, 40, 250)), torch.where(small, 4.0, two_or_four()), False)
            passes(self.many(n, 9000, 20000), two, True)
            peaks = (3, 100, 8000, 6.0)
        else:
            passes(self.many(n, 50, 200), two, False)
            passes(self.many(n, 8500, 18000), two_or_four(), True)
            peaks = (2, 1000, 6000, 4.0)
        for _ in range(peaks[0]):
            at, by, octaves = self.many(n, peaks[1], peaks[2]), self.any(n, -peaks[3], peaks[3]), self.any(n, 0.3, 1.0)
            by = torch.where(self.some(n, 0.5), by, 0.0)
            db = db + by[:, None, None] * torch.exp(-0.5 * (torch.log2(hz / at[:, None, None]) / octaves[:, None, None]) ** 2)
        return (10.0 ** (db / 10)).mean(2)

    def colored(self, power: torch.Tensor, curve: torch.Tensor) -> torch.Tensor:
        """What is seen of the power [n, bands, looks] once a `curve` [n,
        bands] has been through it: of each band what the curve leaves of it,
        and what the others spill into it as the curve leaves them."""
        through = self.spilt * (curve[:, None] - curve[:, :, None]) + torch.diag_embed(curve)
        return torch.maximum(through @ power, 0.1 * curve[..., None] * power)

    def ringing(self, n: int, looks: int) -> torch.Tensor:
        """The power that comes so many looks after the direct sound (which
        counts one), in each band, for `n` drawn rooms: [n, bands, looks]."""
        size = [self.any(n, 2.5, 8.0), self.any(n, 2.5, 7.0), self.any(n, 2.3, 3.5)]
        mid, beams, far = self.any(n, 0.2, 0.8), self.any(n, 1.0, 5.0), self.any(n, 1.0, 6.0)
        # (No farther than there is room for.)
        far = torch.minimum(far, 0.65 * torch.sqrt(size[0] ** 2 + size[1] ** 2))
        critical = 0.057 * torch.sqrt(beams * size[0] * size[1] * size[2] / mid)
        loud = (far / critical) ** 2
        # How long each band rings, leaning as rooms do.
        octaves = torch.stack([self.any(n, 1.0, 1.5), self.any(n, 1.0, 1.25), self.any(n, 0.9, 1.1), torch.ones(n, device=self.device), self.any(n, 0.9, 1.1), self.any(n, 0.7, 1.0)], 1)
        place = torch.log2(self.middle / 125.0).clamp(0.0, 4.999)
        at, part = place.long(), place - place.floor()
        rings = mid[:, None] * (octaves[:, at] * (1 - part) + octaves[:, at + 1] * part)
        stays = torch.exp(-13.816 * PACE / rings)
        k = torch.arange(looks, device=self.device)
        tail = loud[:, None, None] * (rings / mid[:, None] * (1 - stays))[..., None] * stays[..., None] ** k
        # (The first reflections come one by one, some strong and some weak,
        # and none at once.)
        first = torch.exp(0.6 * torch.randn((n, 1, 6), generator=self.dice, device=self.device))
        tail[..., :6] *= first
        tail[..., 0] *= 0.3
        return tail

    def flicker(self, like: torch.Tensor, strength: torch.Tensor) -> torch.Tensor:
        """Noise's own rise and fall about its mean power, [n, bands, looks]."""
        n, _, looks = like.shape
        out = []
        for (lo, hi), window in zip(((0, SHORT), (SHORT, SHORT + LONG)), self.windows):
            z = torch.randn((n * (hi - lo), 1, looks + len(window) - 1), generator=self.dice, device=self.device)
            z = torch.nn.functional.conv1d(z, (window / window.norm())[None, None])
            out.append(z.view(n, hi - lo, looks))
        strays = self.strays[None, :, None] * strength[:, None, None]
        return torch.exp(torch.cat(out, 1) * strays - 0.5 * strays**2)

    # ---- what is done to the looks

    def power(self, looks: torch.Tensor) -> torch.Tensor:
        """The power in the bands of the short look and of the long one,
        against the loudest the piece has: [n, bands, looks], of looks
        [n, looks, numbers]. (A look says how loud a band is against the
        loudest of late. That fades by a known step from one look to the
        next, until a sound is louder: those are taken to be as loud as each
        other.)"""
        bands = torch.cat([looks[..., :SHORT], looks[..., 2 * SHORT : 2 * SHORT + LONG]], 2).transpose(1, 2).float()
        against = torch.expm1(bands) / GAIN
        whole = against[:, :SHORT].square().sum(1).sqrt()
        at = torch.arange(looks.shape[1], device=looks.device)
        last = torch.where(whole > 0.99, at, -1).cummax(1).values
        fell = torch.where(last >= 0, (at - last) * FADES, 0.0)
        return (against * torch.exp(-fell)[:, None]).square()

    @staticmethod
    def rung(power: torch.Tensor, tail: torch.Tensor) -> torch.Tensor:
        """`power` followed by its `tail` (both [n, bands, looks])."""
        n = power.shape[2] + tail.shape[2]
        n = 2 ** math.ceil(math.log2(n))
        return torch.fft.irfft(torch.fft.rfft(power, n) * torch.fft.rfft(tail, n), n)[..., : power.shape[2]].clamp(min=0.0)

    def squeezed(self, level: torch.Tensor) -> torch.Tensor:
        """What a speaker's limiter or compressor leaves of the power, look
        by look, of sound so loud (power, [n, looks]); most draws have one."""
        n, looks = level.shape
        mean = level.mean(1, keepdim=True).clamp(min=1e-9)
        edge, ratio = self.any(n, -8.0, 8.0)[:, None], self.many(n, 2.0, 20.0)[:, None]
        falls = 10.0 * PACE / math.log(10.0) / self.any(n, 0.05, 0.3)[:, None] * 2.0
        db = 10.0 * torch.log10(level / mean + 1e-9)
        at = torch.arange(looks, device=level.device)
        follow = (db + falls * at).cummax(1).values - falls * at
        over = (follow - edge).clamp(min=0.0) * (1.0 - 1.0 / ratio)
        return torch.where(self.some(n, 0.6)[:, None], 10.0 ** (-over / 10), 1.0)

    def evened(self, level: torch.Tensor) -> torch.Tensor:
        """What a gain control makes of the power, look by look, of sound so
        loud (power, [n, looks]); half the draws have one."""
        n, looks = level.shape
        has = self.some(n, 0.5).cpu().numpy()
        of = lambda x: x.cpu().numpy()[has]
        rises, falls = of(self.many(n, 0.005, 0.1)), of(self.many(n, 0.4, 6.0))
        rises, falls = 1.0 - 10.0 ** (-PACE / rises), 1.0 - 10.0 ** (-PACE / falls)
        aim, least, most = of(self.any(n, -8.0, 26.0)), of(self.any(n, -20.0, -6.0)), of(self.any(n, 12.0, 36.0))
        out = np.zeros((looks, n), np.float32)
        if has.any():
            mean = level.mean(1, keepdim=True).clamp(min=1e-9)
            db = (10.0 * torch.log10(level / mean + 1e-6)).T.cpu().numpy()[:, has]
            # (Begun as it stands after a while of this sound.)
            sensed, gains = np.maximum(db[:LEAD].mean(0), -20.0), np.empty_like(db)
            for i, now in enumerate(db):
                gains[i] = aim - sensed
                sensed = sensed + (now - sensed) * np.where(now > sensed, rises, falls)
            # (A look holds what came over its whole length.)
            gains = np.clip(gains, least, most)
            gains[2:] = (gains[2:] + gains[1:-1] + gains[:-2]) / 3.0
            out[:, has] = gains
        return 10.0 ** (torch.from_numpy(out.T).to(level.device) / 10)

    def cleaned(self, power: torch.Tensor) -> torch.Tensor:
        """What is left of the power [n, bands, looks] once a microphone has
        taken the steady part of it for noise and lowered it; one draw in
        four has that."""
        n = power.shape[0]
        k = torch.arange(60, device=power.device)
        smooth = self.rung(power, (0.1 * 0.9**k).expand(n, power.shape[1], -1)) + 1e-12
        # (The least of the last second and a half is taken for the noise.)
        least = -torch.nn.functional.max_pool1d(torch.nn.functional.pad(-smooth, (299, 0), value=-1e9), 300, 1)
        over, most = self.any(n, 1.0, 2.2)[:, None, None], self.any(n, 6.0, 20.0)[:, None, None]
        left = torch.maximum(1.0 - over * least / smooth, 10.0 ** (-most / 20)).square()
        return torch.where(self.some(n, 0.25)[:, None, None], left, 1.0)

    def new_sound(self, power: torch.Tensor, steady: torch.Tensor, loud: torch.Tensor, clean: tuple, tail: torch.Tensor) -> torch.Tensor:
        """How like noise the new sound is in each of its bands: of a burst
        as it was, spread by the room (`clean`: the looks' own numbers, and
        the new power they were weighed from), and of what flickers."""
        out = []
        for of, since, flickers, looks_so, (was, new), low in (
            (self.noise_of, SINCE, FLICKERS, FLICKER, clean[0], False),
            (self.low_of, LOW_SINCE, LOW_FLICKERS, LOW_FLICKER, clean[1], True),
        ):
            own = torch.einsum("jb,nbk->njk", of / of.sum(1, keepdim=True), tail[:, :SHORT])
            own[..., 0] += 1.0
            like = self.rung(was.clamp(max=BURST) * new, own) / self.rung(new, own).clamp(min=1e-12)
            now = power[:, :SHORT]
            if low:
                now = torch.nn.functional.avg_pool1d(torch.nn.functional.pad(now, (8, 0)), 9, 1)
            root = now.clamp(min=0.0).sqrt()
            rise = torch.zeros_like(root)
            rise[..., since:] = (root[..., since:] - root[..., :-since]).clamp(min=0.0)
            burst = torch.einsum("jb,nbt->njt", of, rise.square())
            flicker = flickers * torch.einsum("jb,nbt->njt", of, steady[:, :SHORT])
            a, b = (like.clamp(0.0, BURST) * burst).sqrt(), (looks_so * flicker).sqrt()
            noise = (a + b).square() / (burst + flicker + 2.0 * a * b).clamp(min=1e-12)
            noise = (noise * torch.exp(0.2 * torch.randn(noise.shape, generator=self.dice, device=noise.device))).clamp(max=1.0)
            out.append(torch.where((burst + flicker).sqrt() > LEAST * loud[:, None], noise, 0.0))
        return torch.cat(out, 1)

    def looked_at(self, power: torch.Tensor, noise: torch.Tensor) -> torch.Tensor:
        """The looks [n, looks, numbers] taken of some power [n, bands,
        looks], and of how like noise the new sound is."""
        looks = power.shape[2]
        loud = self.loud(power)
        seen = torch.log1p(GAIN * power.sqrt() / loud[:, None])
        k = torch.arange(600, device=power.device)
        slow = self.rung(seen[:, :SHORT], (FOLLOWS * (1.0 - FOLLOWS) ** k).expand(power.shape[0], SHORT, -1))
        return torch.cat([seen[:, :SHORT], slow, seen[:, SHORT:], noise], 1).transpose(1, 2)

    @staticmethod
    def loud(power: torch.Tensor) -> torch.Tensor:
        """The loudest the whole sound has lately been, look by look."""
        whole = 0.5 * torch.log(power[:, :SHORT].sum(1).clamp(min=1e-12))
        at = torch.arange(power.shape[2], device=power.device) * FADES
        return torch.exp((whole + at).cummax(1).values - at)

    @torch.no_grad()
    def imitated(self, looks: torch.Tensor, narrow: torch.Tensor | None = None) -> torch.Tensor:
        """Clean looks [n, looks, numbers], each stretch as it would be seen
        through a speaker, a room and a microphone of its own; `narrow` says
        which have nothing above 8 kHz left. The first `LEAD` looks of a
        stretch are only there to lead in."""
        n, long = looks.shape[:2]
        clean = self.power(looks)
        bands = looks[..., 2 * SHORT + LONG :].transpose(1, 2).float()
        # The new sound each number of `bands` was weighed from.
        root = clean[:, :SHORT].sqrt()
        new = []
        for of, since in ((self.noise_of, SINCE), (self.low_of, LOW_SINCE)):
            rise = torch.zeros_like(root)
            rise[..., since:] = (root[..., since:] - root[..., :-since]).clamp(min=0.0)
            new.append(torch.einsum("jb,nbt->njt", of, rise.square()))
        speaker, mic = self.curve(n, "speaker"), self.curve(n, "microphone")
        played = self.colored(clean, speaker)
        played = played * self.squeezed(played[:, :SHORT].sum(1))[:, None]
        # The room. (What rings is noise that the room makes of a burst, and
        # none of a note that holds: somewhere between.)
        tail = self.ringing(n, 200)
        late = self.rung(played, tail)
        heard = played + late * self.flicker(late, self.any(n, 0.4, 1.0))
        # What else sounds: a hiss or a rumble, so far under the music.
        mean = (heard[:, :SHORT].sum(1).mean(1) + 1e-9)[:, None]
        lean = self.wide * 10.0 ** (torch.log2(self.middle / 500.0) * self.any(n, -6.0, 0.5)[:, None] / 10)
        under = torch.where(self.some(n, 0.45), self.any(n, 10.0, 40.0), self.any(n, 20.0, 60.0))
        floor = lean / lean[:, :SHORT].sum(1, keepdim=True) * mean * 10.0 ** (-under[:, None] / 10)
        noise = floor[..., None] * self.flicker(late, torch.ones(n, device=looks.device))
        heard, steady = self.colored(heard + noise, mic), self.colored(late + noise, mic)
        if narrow is not None:
            heard[narrow, NARROW:SHORT] = 0.0
            steady[narrow, NARROW:SHORT] = 0.0
        left = self.cleaned(heard)
        left = left * self.evened((heard * left)[:, :SHORT].sum(1))[:, None]
        heard, steady = heard * left, steady * left
        like = self.new_sound(heard, steady, self.loud(heard), ((bands[:, :NOISE], new[0]), (bands[:, NOISE:], new[1])), tail)
        if narrow is not None:
            like[narrow, NARROW_NOISE] = 0.0
        return self.looked_at(heard, like)

    @torch.no_grad()
    def narrowed(self, looks: torch.Tensor) -> torch.Tensor:
        """Looks with nothing in them from above 8 kHz."""
        power = self.power(looks)
        power[:, NARROW:SHORT] = 0.0
        noise = looks[..., 2 * SHORT + LONG :].transpose(1, 2).float()
        noise[:, NARROW_NOISE] = 0.0
        return self.looked_at(power, noise)
