"""Teaches the mind (mind.py) on songs written out by the app's analyzer, and
writes the weights the app reads (src/audio/mind.bin).

  python teach/teach_mind.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh \\
      --out src/audio/mind.bin

Every tenth album is kept back: the teaching is checked on songs it never saw,
and the best of those checks is the net that is written.
"""

from __future__ import annotations

import argparse
import dataclasses
import functools
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
import torch

import held
import joined
import lessons
import looks as looks_of
import rooms
from looks import A_SECOND, BANDS, WHO, Song
import net as nets
from mind import Mind
from hindsight import NEXT
from streams import CHUNK, EVERY, SILENT, SOON, SOON_PAST, Stream, gained, marks, played, stream

WAYS = ("plays on", "faded", "skipped", "cut", "sought", "paused")
# How sure the app asks the mind to be of another song, and for how many
# chunks running (src/audio/mind.rs).
SURE = 0.98
HOLD = 2
WHO_NAMES = ("drums", "bass", "guitar", "keys", "strings", "winds", "synth")


# How many looks of the stream before the fingerprint net is let hear first
# (more than it reaches back over).
TAIL = 8 * A_SECOND


def whole(song: Song, rng: np.random.Generator, most: int = 400 * A_SECOND) -> Stream:
    """A song from its beginning to its end, and nothing else."""
    piece = gained(song.looks[song.first : min(song.last, song.first + most)], rng.uniform(-15, 3))
    n = len(piece)
    at = np.arange(n)
    left = (song.last - song.first - at) / A_SECOND
    # (Cut off where it is longer than `most`: from there on, no knowing.)
    known = np.where(song.last - song.first > n, (n - at) / A_SECOND, 1e9).astype(np.float32)
    ahead = song.ahead[song.first : song.first + n]
    who = np.full((n, WHO), -1, np.int8) if song.who is None else song.who[song.first : song.first + n]
    return Stream(piece, np.zeros(n, np.int32), at / A_SECOND, left, [(0, 0)], ahead=ahead, known=known, who=who)


def batch(streams: list[Stream], device) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    x = torch.from_numpy(np.stack([s.looks for s in streams])).to(device)
    want, count = zip(*(marks(s) for s in streams))
    return x, torch.from_numpy(np.stack(want)).to(device), torch.from_numpy(np.stack(count)).to(device)


def wrong(out: torch.Tensor, want: torch.Tensor, count: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
    """How wrong the answers are: in all, and answer by answer."""
    bce = torch.nn.functional.binary_cross_entropy_with_logits
    # A change of song is rare, and missing one costs more than the rest.
    heavy = torch.tensor([4.0, 2.0, 2.0, 2.0, 1.0, 2.0, 2.0, 2.0] + [1.0] * WHO, device=out.device)
    each = bce(out, want, weight=count, pos_weight=heavy, reduction="none")
    through = 4.0 * count[..., 4] * (torch.sigmoid(out[..., 4]) - want[..., 4]) ** 2
    each = torch.cat([each[..., :4], through[..., None], each[..., 5:]], -1)
    each = each.sum((0, 1)) / count.sum((0, 1)).clamp(min=1)
    # (What the music does next is the least sure of them, and counts for
    # less, so that the rest is not bent to it; who is playing is seven
    # answers, and together they count for about one.)
    return each[:5].sum() + 0.5 * each[5:8].sum() + 0.2 * each[8:].sum(), each


def tells(sure: np.ndarray, least: float, apart: float = 8.0, hold: int = HOLD, sounds: np.ndarray | None = None) -> list[float]:
    """When a song is told, given how sure of one the mind is after each
    chunk: where it has been `least` sure for `hold` chunks running (each
    with sound at its end, where `sounds` says which have), and not again
    until it has been half as sure and `apart` seconds have gone by (as
    `Mind::see` in src/audio/mind.rs)."""
    out, armed, run = [], True, 0
    for c, p in enumerate(sure):
        at = (c * EVERY + CHUNK) / A_SECOND
        run = run + 1 if p >= least and (sounds is None or sounds[c]) else 0
        if armed and run >= hold and (not out or at - out[-1] >= apart):
            out.append(at)
            armed = False
        elif p < 0.5 * least:
            armed = True
    return out


@torch.no_grad()
def answers(net: Mind, streams: list[Stream], device) -> list[np.ndarray]:
    """What the mind answers after each chunk of each stream (0..1)."""
    out = []
    by_length: dict[int, list[int]] = {}
    for i, s in enumerate(streams):
        by_length.setdefault(len(s.looks), []).append(i)
    found: dict[int, np.ndarray] = {}
    for same in by_length.values():
        for k in range(0, len(same), 32):
            part = same[k : k + 32]
            x = torch.from_numpy(np.stack([streams[i].looks for i in part])).to(device)
            y = torch.sigmoid(net(x)[0]).float().cpu().numpy()
            for i, row in zip(part, y):
                found[i] = row
    for i in range(len(streams)):
        out.append(found[i])
    return out


def told(streams: list[Stream], said: list[np.ndarray], least: float) -> dict:
    """Of the changes in `streams`, how many were told and how long after;
    how many songs were told where none began; how many at a seek."""
    after, changes, stray, at_seek, seeks, minutes = [], 0, 0, 0, 0, 0.0
    for s, y in zip(streams, said):
        at = [c / A_SECOND for c, _ in s.changes]
        sought = [c / A_SECOND for c in s.seeks]
        found = [None] * len(at)
        sounds = s.looks[np.arange(len(y)) * EVERY + CHUNK - 1, :BANDS].sum(1) > SILENT
        for t in tells(y[:, 0], least, sounds=sounds):
            near = [i for i, a in enumerate(at) if a - 0.25 <= t < a + 10.0]
            if near:
                found[near[0]] = found[near[0]] if found[near[0]] is not None else t - at[near[0]]
            elif any(a - 1.0 <= t < a + 10.0 for a in sought):
                at_seek += 1
            else:
                stray += 1
        # (The stream's own beginning is told too, but is no change to count.)
        after += [f for f, a in zip(found, at) if f is not None and a > 0]
        changes += sum(a > 0 for a in at)
        seeks, minutes = seeks + len(sought), minutes + len(s.looks) / A_SECOND / 60
    return dict(
        changes=changes,
        told=len(after) / max(changes, 1),
        after=float(np.median(after)) if after else 0.0,
        stray=stray,
        minutes=minutes,
        at_seek=at_seek / max(seeks, 1),
    )


def ending(streams: list[Stream], said: list[np.ndarray]) -> dict:
    """How well a song's ending is told, on whole songs: of the songs, how
    many are said to be ending (half sure of ten seconds left) somewhere in
    their last ten seconds, and how much of the rest of the music is said to
    be; and how far out the place in the song is, on average."""
    caught, songs, false, rest, off = 0, 0, 0.0, 0.0, []
    for s, y in zip(streams, said):
        end = np.arange(len(y)) * EVERY + CHUNK - 1
        left, into = s.left[end], s.into[end]
        last = left <= 10.0
        songs += 1
        caught += bool((y[last, 2] >= 0.5).any())
        early = left > 20.0
        false += float((y[early, 2] >= 0.5).sum())
        rest += float(early.sum())
        off.append(np.abs(y[:, 4] - into / np.maximum(into + left, 1.0)).mean())
    return dict(caught=caught / max(songs, 1), false=false / max(rest, 1), off=float(np.mean(off)))


def coming(streams: list[Stream], said: list[np.ndarray]) -> list[dict]:
    """How well what the music does next is told, on whole songs, for a
    lift, a fall and another part: of the times it did, how many were told
    in the seconds before (half sure); how much of the time it was said
    with nothing of the kind near; and how much of the time one is near."""
    out = []
    for i in range(3):
        told, there, false, rest, near, all_ = 0, 0, 0.0, 0.0, 0.0, 0.0
        for s, y in zip(streams, said):
            end = np.arange(len(y)) * EVERY + CHUNK - 1
            ahead = s.ahead[:, i]
            # (An event is where the seconds to the next one jump back up.)
            events = np.flatnonzero((ahead[:-1] <= 1.5 / A_SECOND) & (ahead[1:] > ahead[:-1])) + 1
            sure = y[:, 5 + i] >= 0.5
            for e in events:
                before = (end < e) & (end >= e - SOON * A_SECOND)
                if before.any():
                    there += 1
                    told += bool(sure[before].any())
            a, k = ahead[end], s.known[end]
            far = (a > SOON_PAST) & ((a <= k) | (k >= SOON_PAST))
            false += float(sure[far].sum())
            rest += float(far.sum())
            near += float((a <= SOON).sum())
            all_ += len(a)
        out.append(dict(told=told / max(there, 1), false=false / max(rest, 1), near=near / max(all_, 1), there=there))
    return out


def playing(streams: list[Stream], said: list[np.ndarray]) -> list[tuple[float, float, float]]:
    """How well it is told who is playing, kind by kind, on whole songs
    where that is known: of the chunks a kind plays in, how many are told
    (half sure); of the chunks it does not play in, how many are told all
    the same; and how much of the time it plays (saying so always would be
    right that often)."""
    hit, there, told, counted = np.zeros(WHO), np.zeros(WHO), np.zeros(WHO), np.zeros(WHO)
    for s, y in zip(streams, said):
        want, count = marks(s)
        sure = (y[:, 8:] >= 0.5) & (count[:, 8:] > 0)
        yes = (want[:, 8:] > 0) & (count[:, 8:] > 0)
        hit, there, told = hit + (sure & yes).sum(0), there + yes.sum(0), told + sure.sum(0)
        counted += (count[:, 8:] > 0).sum(0)
    return [
        (h / max(t, 1), (s - h) / max(c - t, 1), t / max(c, 1))
        for h, t, s, c in zip(hit, there, told, counted)
    ]


def as_the_app(net: Mind, real: dict[str, list[Stream]], away: list[Stream], stray_most: float, device) -> tuple[float, str]:
    """How good the net is where the app would use it: as unsure as it may
    be asked to be while telling of no more than `stray_most` songs a minute
    where none is. (And how many songs that only fade away it takes for
    another.)"""
    said = {way: answers(net, streams, device) for way, streams in real.items()}
    for least in np.arange(0.5, 0.99, 0.02):
        good, bad, stray, minutes = [], [], 0, 0.0
        for way in real:
            t = told(real[way], said[way], float(least))
            stray, minutes = stray + t["stray"], minutes + t["minutes"]
            (bad if way in ("sought", "paused") else good).append(t["at_seek"] if way in ("sought", "paused") else t["told"])
        if stray / max(minutes, 1e-9) <= stray_most:
            break
    t = told(away, answers(net, away, device), float(least))
    gone = t["stray"] / len(away)
    return float(np.mean(good) - np.mean(bad) - gone), (
        f"{least:.2f} sure, changes told {100 * np.mean(good):.0f}%"
        f" ({', '.join(f'{100 * g:.0f}' for g in good)}), leaps within a song taken for one {100 * np.mean(bad):.0f}%,"
        f" a song fading away taken for one {100 * gone:.0f}%, none there {stray / max(minutes, 1e-9):.3f}/min"
    )


def in_a_room(s: Stream, n: int) -> Stream:
    """A stream as a room would give it, the `n`th always the same."""
    return dataclasses.replace(s, looks=rooms.imitated(s.looks[None], np.random.default_rng(n))[0])


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", nargs="+", required=True, help="folders of .looks files")
    ap.add_argument("--out", required=True, help="where to write the weights")
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--streams", type=int, default=32, help="streams to a step")
    ap.add_argument("--seconds", type=int, default=180, help="how long a stream is")
    ap.add_argument("--check", type=int, default=250, help="steps between checks")
    ap.add_argument("--limit", type=int, default=None, help="take only so many songs of each folder")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--least", type=float, nargs="+", default=[0.5, 0.7, 0.9])
    ap.add_argument("--joined", help="folder of songs joined as sound (joined.py): the best net is the one that tells those best")
    ap.add_argument("--mixed", nargs="+", help="folders of streams joined as sound to teach on (write_mixed_looks)")
    ap.add_argument("--of-mixed", type=float, default=0.3, help="how many of the streams taught on are those")
    ap.add_argument("--same", help="the fingerprint net's weights (teach_same.py): the mind is taught with it beside it")
    ap.add_argument("--stray", type=float, default=0.02, help="songs a minute the net may tell of where none is, when it is judged")
    ap.add_argument("--workers", type=int, default=1, help="threads that make lessons ready, each its share of the streams")
    held.asks(ap)
    rooms.asks(ap)
    args = ap.parse_args()
    if args.drawn:
        ap.error("no drawn rooms here: the room would change with each song (--rooms alone imitates one that stays)")

    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    torch.manual_seed(args.seed)
    check, pools, back, lists = [], [], [], held.lists(args.lists)
    for root in args.looks:
        a, b = looks_of.gathered(root, lists, args.limit)
        hours = sum(len(s.looks) for s in a + b) / A_SECOND / 3600
        known = sum(s.who is not None for s in a + b)
        print(f"  {hours:.1f} hours; who is playing known of {known}")
        check, pools, back = check + b, pools + [a], back + [b]
    # A stream is of one folder's songs: seven in ten of the first folder's
    # (the music the app is to hear), the rest of the others'. (Songs of
    # two folders in one stream would be told apart by where they are from.)
    def pool(rng: np.random.Generator) -> list[Song]:
        if len(pools) == 1 or rng.random() < 0.7:
            return pools[0]
        return pools[1 + rng.integers(len(pools) - 1)]

    # What the teaching is checked on, the same every time.
    rng = np.random.default_rng(1000)
    length = args.seconds * A_SECOND
    mixed = [stream(back[0], rng, length) for _ in range(64)]
    mixed += [stream(b, rng, length) for b in back[1:] for _ in range(16)]
    by_way = {way: [stream(back[0], rng, length, way) for _ in range(96)] for way in WAYS}
    # (A song faded out to nothing, and nothing after it.)
    away = [stream(back[0], rng, length, "fades away") for _ in range(192)]
    # (Whole songs, from all the folders alike.)
    alone = [whole(s, rng) for s in back[0][:200]]
    # (And whole songs of which it is known who is playing.)
    known = [whole(s, rng) for s in check if s.who is not None][:120]

    real = joined.read(os.path.expanduser(args.joined)) if args.joined else {}
    for way, streams in real.items():
        print(f"joined as sound, {way}: {len(streams)} streams")

    real_rooms, away_rooms = {}, []
    if args.rooms:
        real_rooms = {way: [in_a_room(s, n) for n, s in enumerate(streams)] for way, streams in real.items()}
        away_rooms = [in_a_room(s, n) for n, s in enumerate(away)]

    bank = [s for folder in args.mixed or [] for s in joined.read_mixed(os.path.expanduser(folder))]
    bank = [s for s in bank if len(s.looks) >= length]
    if bank:
        print(f"joined as sound, to teach on: {len(bank)} streams, {sum(len(s.changes) - 1 for s in bank)} changes of song, {sum(len(s.seeks) for s in bank)} leaps within one")

    same = nets.Follower.read(os.path.expanduser(args.same)) if args.same else None
    net = Mind(same=same).to(device)
    print(f"{sum(p.numel() for p in net.parameters())} numbers in the net")
    opt = torch.optim.AdamW([p for p in net.parameters() if p.requires_grad], lr=2e-3, weight_decay=1e-2)
    plan = torch.optim.lr_scheduler.OneCycleLR(opt, 2e-3, total_steps=args.steps, pct_start=0.05)
    best, began, lately, remembered, untaken, tails = None, time.time(), [], None, 0, None
    # The room each stream is heard in (or none), and whether by a device that
    # has nothing above 8 kHz.
    room_of: list[rooms.Room | None] = [None] * args.streams
    narrow_of = np.zeros(args.streams, bool)

    def made(of: np.ndarray, rng: np.random.Generator):
        """The streams `of` (by number) of a lesson, what is to be said of
        each and how much that counts, and which go on from the lesson
        before."""
        streams = []
        for _ in of:
            # Some of them joined as sound, as the app hears songs follow each
            # other, and played as any stream is.
            if bank and rng.random() < args.of_mixed:
                s = bank[rng.integers(len(bank))]
                streams.append(dataclasses.replace(s, looks=played(s.looks[:length], rng)))
            else:
                streams.append(stream(pool(rng), rng, length, alter=True))
        # (What is to be said goes by the streams as they were, for in a room
        # it is never silent.)
        want, count = (np.stack(rows) for rows in zip(*(marks(s) for s in streams)))
        x = np.stack([s.looks for s in streams])
        # In the app the music never stops being heard, for hours. So most
        # streams are heard with what the mind remembered of the stream
        # before in mind: their first song then follows another, cut off. And
        # they are heard in the same room: another room is not another song.
        on = rng.random(len(of)) < 0.75
        for i, goes_on in zip(of, on):
            if not goes_on:
                room_of[i] = rooms.Room(length, rng) if rng.random() < args.rooms else None
                narrow_of[i] = rng.random() < args.narrow
            elif room_of[i] is not None:
                room_of[i] = room_of[i].later(rng, goes_on=True)
        some = [k for k, i in enumerate(of) if room_of[i] is not None]
        if some:
            x[some] = rooms.imitated(x[some], rng, rooms=[room_of[of[k]] for k in some])
        if narrow_of[of].any():
            x[narrow_of[of]] = rooms.narrowed(x[narrow_of[of]])
        return x, want, count, on

    # (A stream goes on from the lesson before, so one thread makes all its
    # lessons, with those of a few others.)
    shares = [of for of in np.array_split(np.arange(args.streams), args.workers) if len(of)]
    ready = [lessons.Ready(functools.partial(made, of), 1000 * args.seed + k, 1) for k, of in enumerate(shares)]
    for step in range(1, args.steps + 1):
        net.train()
        x, want, count, on = (np.concatenate(rows) for rows in zip(*[share() for share in ready]))
        x, want, count = (torch.from_numpy(rows).to(device) for rows in (x, want, count))
        on = on if remembered is not None else np.zeros(args.streams, bool)
        state = None
        if remembered is not None:
            # (A stream heard afresh has nothing remembered: all noughts.)
            state = remembered * torch.from_numpy(on).to(device)[:, None]
            # (And the fingerprint net hears the end of the stream before
            # first, as it would have; of a stream heard afresh, nothing.)
            tails = tails * torch.from_numpy(on).to(device)[:, None, None]
        with torch.autocast(device.type, dtype=torch.bfloat16, enabled=device.type == "cuda"):
            out, state = net(x, state, tails)
        remembered, tails = state.detach().float(), x[:, -TAIL:]
        loss, _ = wrong(out.float(), want, count)
        opt.zero_grad(set_to_none=True)
        loss.backward()
        steep = torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
        # (A step that came out as no number at all is left untaken.)
        if torch.isfinite(steep):
            opt.step()
            lately.append(loss.item())
        else:
            untaken += 1
            remembered = None
        plan.step()
        if step % args.check and step != args.steps:
            continue

        net.eval()
        with torch.no_grad():
            parts = []
            for k in range(0, len(mixed), 32):
                x, want, count = batch(mixed[k : k + 32], device)
                parts.append(wrong(net(x)[0].float(), want, count)[1])
            each = torch.stack(parts).mean(0).cpu().numpy()
        said = {way: answers(net, streams, device) for way, streams in by_way.items()}
        said_alone = answers(net, alone, device)
        print(
            f"step {step}  {time.time() - began:.0f} s  taught {np.mean(lately):.4f}  checked {each[:5].sum():.4f}"
            f"  (change {each[0]:.4f}, ending {each[1]:.4f} {each[2]:.4f} {each[3]:.4f}, through {each[4]:.4f},"
            f" next {each[5]:.4f} {each[6]:.4f} {each[7]:.4f}, who {each[8:].mean():.4f})"
            + (f"  {untaken} steps untaken" if untaken else "")
        )
        lately = []
        for least in args.least:
            row = [f"  {least:.1f} sure:"]
            stray, minutes = 0, 0.0
            for way in WAYS:
                t = told(by_way[way], said[way], least)
                stray, minutes = stray + t["stray"], minutes + t["minutes"]
                if way in ("sought", "paused"):
                    row.append(f"told when {way} {100 * t['at_seek']:.0f}%")
                else:
                    row.append(f"{way} {100 * t['told']:.0f}% {t['after']:.1f} s")
            t = told(alone, said_alone, least)
            row.append(f"| none there: alone {t['stray'] / max(t['minutes'], 1e-9):.3f}/min, between {stray / max(minutes, 1e-9):.3f}/min")
            print(" ".join(row[:1]) + " " + ", ".join(row[1:]))
        e = ending(alone, said_alone)
        print(
            f"  ending told in {100 * e['caught']:.0f}% of songs, said of {100 * e['false']:.1f}% of the rest;"
            f" place in the song off by {100 * e['off']:.0f}%"
        )
        print(
            "  coming: "
            + "; ".join(
                f"{name} told ahead {100 * c['told']:.0f}% of {c['there']}, said of {100 * c['false']:.1f}% of the rest"
                f" ({100 * c['near']:.0f}% of the time one is near)"
                for name, c in zip(NEXT, coming(alone, said_alone))
            )
        )
        who = playing(known, answers(net, known, device)) if known else []
        if any(r > 0 for r, _, _ in who):
            print("  playing: " + ", ".join(f"{name} {100 * r:.0f}/{100 * f:.0f}/{100 * b:.0f}" for name, (r, f, b) in zip(WHO_NAMES, who)) + "  (told where it plays / told where it does not / plays, % of the time)")
        # How well it tells songs joined as sound, heard as the app hears:
        # the changes told, less the leaps within a song taken for one and
        # the songs told where none is (at SURE, as the app asks).
        score = -float(each[:5].sum())
        if real:
            said_real = {way: answers(net, streams, device) for way, streams in real.items()}
            for least in args.least:
                row, good, bad, stray, minutes = [f"  joined as sound, {least:.1f} sure:"], [], [], 0, 0.0
                for way in real:
                    t = told(real[way], said_real[way], least)
                    stray, minutes = stray + t["stray"], minutes + t["minutes"]
                    if way in ("sought", "paused"):
                        row.append(f"told when {way} {100 * t['at_seek']:.0f}%")
                        bad.append(t["at_seek"])
                    else:
                        row.append(f"{way} {100 * t['told']:.0f}% {t['after']:.1f} s")
                        good.append(t["told"])
                row.append(f"| none there {stray / max(minutes, 1e-9):.3f}/min")
                print(row[0] + " " + ", ".join(row[1:]))
            # The net is judged where the app would use it; and where rooms
            # are taught with, on the same streams through rooms too.
            score, said_of = as_the_app(net, real, away, args.stray, device)
            print(f"  as the app would ask: {said_of}")
            if real_rooms:
                theirs, said_of = as_the_app(net, real_rooms, away_rooms, args.stray, device)
                print(f"  as the app would ask, through rooms: {said_of}")
                score = (score + theirs) / 2
        if best is None or score > best:
            best = score
            with open(os.path.expanduser(args.out), "wb") as f:
                f.write(net.written())
            torch.save(net.state_dict(), os.path.expanduser(args.out) + ".pt")
            print(f"  written to {args.out}", flush=True)
    for share in ready:
        share.done()


if __name__ == "__main__":
    main()
