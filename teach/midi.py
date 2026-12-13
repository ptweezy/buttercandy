"""Reads a MIDI file's notes, and where its beats and bars fall: enough of
the format for the sets the nets are taught on (their drum hits and notes
are written down as MIDI)."""

from __future__ import annotations

import struct
from dataclasses import dataclass


@dataclass
class Note:
    """When it is struck and let go (seconds), its pitch, how hard (0..1),
    and its channel (9 is the drums, in general MIDI)."""

    on: float
    off: float
    pitch: int
    hard: float
    channel: int
    track: int


def _number(data: bytes, at: int) -> tuple[int, int]:
    """A number of variable length at `at`, and where what follows it is."""
    value = 0
    while True:
        byte = data[at]
        at += 1
        value = (value << 7) | (byte & 0x7F)
        if not byte & 0x80:
            return value, at


def _read(path: str) -> tuple[int, list[tuple[int, int, tuple]]]:
    """How many ticks the file counts to a quarter note, and its events in
    order of time, as (ticks, kind, ...): 0 a tempo (microseconds to a
    quarter), 1 a note let go, 2 a note struck, 3 a time signature (so
    many of which note to the bar)."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] != b"MThd":
        raise ValueError(f"{path}: not a MIDI file")
    _, tracks, division = struct.unpack(">HHH", data[8:14])
    if division & 0x8000:
        raise ValueError(f"{path}: timed in frames, not beats")
    at = 14
    # Each track's events as (ticks, kind, ...), then all of them in order of
    # time: the tempo changes of one track time the notes of the others.
    events: list[tuple[int, int, tuple]] = []
    for track in range(tracks):
        if data[at : at + 4] != b"MTrk":
            break
        (length,) = struct.unpack(">I", data[at + 4 : at + 8])
        at += 8
        end, ticks, status = at + length, 0, 0
        while at < end:
            delta, at = _number(data, at)
            ticks += delta
            if data[at] & 0x80:
                status = data[at]
                at += 1
            if status == 0xFF:
                kind = data[at]
                size, at = _number(data, at + 1)
                if kind == 0x51:
                    events.append((ticks, 0, (int.from_bytes(data[at : at + 3], "big"),)))
                elif kind == 0x58:
                    events.append((ticks, 3, (data[at], 1 << data[at + 1])))
                at += size
            elif status in (0xF0, 0xF7):
                size, at = _number(data, at)
                at += size
            else:
                kind, channel = status & 0xF0, status & 0x0F
                size = 1 if kind in (0xC0, 0xD0) else 2
                if kind == 0x90 and data[at + 1] > 0:
                    events.append((ticks, 2, (track, channel, data[at], data[at + 1] / 127.0)))
                elif kind == 0x80 or kind == 0x90:
                    events.append((ticks, 1, (track, channel, data[at])))
                at += size
        at = end
    events.sort(key=lambda e: (e[0], e[1]))
    return division, events


def notes(path: str) -> list[Note]:
    """Every note of the file, in the order they are struck."""
    division, events = _read(path)
    out: list[Note] = []
    sounding: dict[tuple[int, int, int], Note] = {}
    seconds, last, beat = 0.0, 0, 500_000
    for ticks, kind, rest in events:
        seconds += (ticks - last) * beat / division / 1e6
        last = ticks
        if kind == 0:
            beat = rest[0]
        elif kind == 2:
            track, channel, pitch, hard = rest
            note = Note(seconds, seconds, pitch, hard, channel, track)
            sounding[(track, channel, pitch)] = note
            out.append(note)
        elif kind == 1 and (note := sounding.pop(rest, None)) is not None:
            note.off = seconds
    for note in sounding.values():
        note.off = max(note.off, seconds)
    return out


def beats(path: str) -> list[tuple[float, int, int]]:
    """Where the file's beats fall, by the tempos and time signatures
    written in it: for each, when (seconds), which beat of its bar it is
    (0 for the first) and how many beats its bar has. A bar of six, nine
    or twelve eighths is counted in beats of three of them, as it is felt;
    a new time signature begins a bar."""
    division, events = _read(path)
    if not events:
        return []
    end = events[-1][0]
    signs = [(ticks, rest) for ticks, kind, rest in events if kind == 3]
    if not signs or signs[0][0] > 0:
        signs.insert(0, (0, (4, 4)))
    at: list[tuple[float, int, int]] = []
    for (start, (many, of)), until in zip(signs, [s[0] for s in signs[1:]] + [end + 1]):
        step, count = division * 4.0 / of, many
        if of == 8 and many >= 6 and many % 3 == 0:
            step, count = 3 * step, many // 3
        n = 0
        while start + n * step < until:
            at.append((start + n * step, n % count, count))
            n += 1
    # (Ticks to seconds: by the tempos up to each.)
    tempos = [(0, 500_000)] + [(ticks, rest[0]) for ticks, kind, rest in events if kind == 0]
    out, seconds, i = [], 0.0, 0
    for ticks, beat, count in at:
        while i + 1 < len(tempos) and tempos[i + 1][0] <= ticks:
            seconds += (tempos[i + 1][0] - tempos[i][0]) * tempos[i][1] / division / 1e6
            i += 1
        out.append((seconds + (ticks - tempos[i][0]) * tempos[i][1] / division / 1e6, beat, count))
    return out
