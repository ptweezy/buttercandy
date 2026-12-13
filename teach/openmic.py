"""OpenMIC-2018: twenty thousand ten-second clips of real recordings, of
which people have marked whether each of twenty instruments (the singing
voice among them) is heard. (By Eric Humphrey, Simon Durand and Brian
McFee; the set is under CC BY 4.0, see THIRD-PARTY.md.)

Each clip is from a recording under a license of its own, named in the
set's metadata: some ask for no more than that the artist be named, or for
nothing at all (`asks_little`); most also forbid commercial use or works
made from the recording, or ask for the same license of whatever is made.
The nets are taught on clips of every license, outside the set's own test
half, which is only ever measured on; every tenth of the others is kept
back to choose a net by (`kept`).
"""

from __future__ import annotations

import csv
import os
from dataclasses import dataclass

import numpy as np

# The instruments, in the set's own order (its class-map.json).
CLASSES = (
    "accordion", "banjo", "bass", "cello", "clarinet", "cymbals", "drums", "flute", "guitar", "mallet_percussion",
    "mandolin", "organ", "piano", "saxophone", "synthesizer", "trombone", "trumpet", "ukulele", "violin", "voice",
)  # fmt: skip
VOICE = CLASSES.index("voice")
# Which of them each kind of instrument that Slakh knows (slakh.py's WHO)
# may be: drums, bass, guitar, keys, strings, winds, synth.
KINDS = (
    ("cymbals", "drums"),
    ("bass",),
    ("guitar", "banjo", "mandolin", "ukulele"),
    ("piano", "organ", "accordion", "mallet_percussion"),
    ("violin", "cello"),
    ("flute", "clarinet", "saxophone", "trumpet", "trombone"),
    ("synthesizer",),
)


def asks_little(license_url: str) -> bool:
    """Whether this license asks for no more than naming the artist:
    Creative Commons Attribution alone (of any version or country), CC0,
    or public domain."""
    path = license_url.lower().split("creativecommons.org/", 1)[-1].strip("/").split("/")
    return path[:2] == ["licenses", "by"] or path[:1] == ["publicdomain"] or path[:2] == ["licenses", "publicdomain"]


@dataclass
class Clip:
    key: str
    """Of each instrument: 1 heard, 0 not heard, -1 not marked."""
    marks: np.ndarray
    """Whether its license asks for no more than naming the artist."""
    asks_little: bool
    """Whether it is of the set's own test half; and, if not, whether it
    is kept back to choose a net by."""
    test: bool
    kept: bool


def clips(data: str) -> list[Clip]:
    """Every clip of the set unpacked at `data`, in order of name."""
    licenses = {}
    with open(os.path.join(data, "openmic-2018-metadata.csv"), newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            licenses[row["sample_key"]] = row["license_url"]
    marks = {key: np.full(len(CLASSES), -1, np.int8) for key in licenses}
    with open(os.path.join(data, "openmic-2018-aggregated-labels.csv"), newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            marks[row["sample_key"]][CLASSES.index(row["instrument"])] = float(row["relevance"]) >= 0.5
    with open(os.path.join(data, "partitions", "split01_test.csv"), encoding="utf-8") as f:
        test = {line.strip() for line in f}
    out, others = [], 0
    for key in sorted(licenses):
        others += key not in test
        out.append(Clip(key, marks[key], asks_little(licenses[key]), key in test, key not in test and others % 10 == 0))
    return out
