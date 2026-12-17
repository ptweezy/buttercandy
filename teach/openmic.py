"""OpenMIC-2018: twenty thousand ten-second clips of real recordings, of
which people have marked whether each of twenty instruments (the singing
voice among them) is heard. (By Eric Humphrey, Simon Durand and Brian
McFee; the set is under CC BY 4.0, see THIRD-PARTY.md.)

Each clip is from a recording under a license of its own, named in the
set's metadata: some ask for no more than that the artist be named, or for
nothing at all (`asks_little`); most also forbid commercial use or works
made from the recording, or ask for the same license of whatever is made.
About one in ten allows both commercial use and works made from it
(`Clip.open`). teach_who.py teaches on clips of every license, or with
`--open` on those alone, and always outside the quarter of the set that its
makers keep for testing, which is only ever measured on; every tenth of the
others is kept back to choose a net by (`kept`).

Run by itself it writes the list that names every clip a net was taught on
or chosen by, with its artist, title, license and page:

  python teach/openmic.py --openmic ~/buttercandy-teach/openmic/openmic-2018 --to teach/openmic-clips.tsv
"""

from __future__ import annotations

import argparse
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


def is_open(row: dict[str, str]) -> bool:
    """Whether a clip's license (its row of the set's metadata) allows
    commercial use and works made from the recording: it asks little, or for
    the same license of those works.

    Not so where it is doubtful that the artist chose it. Of the songs that
    were put up without an album before 11 March 2015 the archive lists 96 in
    100 as Attribution 4.0, of those in albums about one in 100, and most of
    the files themselves say otherwise."""
    license = row["license_url"].lower().split("creativecommons.org/", 1)[-1].strip("/")
    if license == "licenses/by/4.0" and not row["album_id"].strip():
        month, day, year = (int(n) for n in row["track_date_created"].split()[0].split("/"))
        if (year, month, day) < (2015, 3, 11):
            return False
    return asks_little(license) or license.split("/")[:2] == ["licenses", "by-sa"]


@dataclass
class Clip:
    key: str
    """Of each instrument: 1 heard, 0 not heard, -1 not marked."""
    marks: np.ndarray
    """Whether its license allows commercial use and works made from it."""
    open: bool
    """Whether it is of the part the set's makers keep for testing; and, if
    not, whether it is kept back to choose a net by."""
    test: bool
    kept: bool

    @property
    def song(self) -> str:
        """The number of the archive's song it is cut from."""
        return self.key.split("_")[0]


def clips(data: str) -> list[Clip]:
    """Every clip of the set unpacked at `data`, in order of name."""
    with open(os.path.join(data, "openmic-2018-metadata.csv"), newline="", encoding="utf-8") as f:
        may = {row["sample_key"]: is_open(row) for row in csv.DictReader(f)}
    marks = {key: np.full(len(CLASSES), -1, np.int8) for key in may}
    with open(os.path.join(data, "openmic-2018-aggregated-labels.csv"), newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            marks[row["sample_key"]][CLASSES.index(row["instrument"])] = float(row["relevance"]) >= 0.5
    with open(os.path.join(data, "partitions", "split01_test.csv"), encoding="utf-8") as f:
        test = {line.strip() for line in f}
    out, others = [], 0
    for key in sorted(may):
        others += key not in test
        out.append(Clip(key, marks[key], may[key], key in test, key not in test and others % 10 == 0))
    return out


def credit(data: str, to: str) -> None:
    """The list of every clip outside the test part, as the set itself names
    it: whose it is, what it is called, its license and its page."""
    used = {clip.key for clip in clips(data) if not clip.test}
    with open(os.path.join(data, "openmic-2018-metadata.csv"), newline="", encoding="utf-8") as f:
        rows = [
            [" ".join((row[name] or "").split()) for name in ("sample_key", "artist_name", "track_title", "license_url", "track_url")]
            for row in csv.DictReader(f)
            if row["sample_key"] in used
        ]
    with open(to, "w", encoding="utf-8", newline="\n") as f:
        f.write("clip\tartist\ttitle\tlicense\tpage\n")
        f.writelines("\t".join(row) + "\n" for row in sorted(rows))
    print(f"{len(rows)} clips, {sum(not row[4] for row in rows)} of them without a page")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--openmic", required=True, help="the set, unpacked")
    ap.add_argument("--to", required=True, help="the list to write")
    args = ap.parse_args()
    credit(os.path.expanduser(args.openmic), os.path.expanduser(args.to))
