"""Which songs a net may be taught on, or a rule fitted on.

Two lists say which may not. `held.txt` (joined.py writes it) has the songs
of the private collection that the nets are measured with: every tenth
album. `lessons.halves` keeps back another tenth, only to check a teaching
by, so a teacher that asks no more than that teaches on most of the songs
it will be measured with. The other, a table with the columns `id` and
`reason`, has the songs of the Free Music Archive that a check of their
credits found unfit: another recording than the one credited, or a license
that does not fit. Both are asked first, whatever is to be taught on.

In doubt a song is left out, or nothing is taught at all:

- A list that is missing, empty or not such a list stops the script. So
  does a folder with some of `held.txt`'s songs but not all: the others may
  be there under other names.
- Of the private collection (the folder with `held.txt`'s songs), every
  song with the title of a listed one is left out with it, whoever plays
  it: another copy, a remix, a cover, the record a mixtape raps over. So is
  a song whose title its file's name does not tell.
- Of any other folder only the archive's songs are taught on, known by
  their numbers: those that `fma-songs.tsv` credits and the list does not
  name, but for its interviews, which are no music.

Every teacher asks `sides`, which says of each song of a set whether it
teaches, is kept to check a lesson by, or is kept to test with, the same for
every net: so a song that one net is checked by teaches no other. (OpenMIC's
ten-second clips have parts of their own, openmic.py, but none is taken that
is cut from a song on a list.) It reads its lists from one folder (`--lists`),
and stops if one of them is missing:

  held.txt        the songs the nets are measured with
  hold-out.tsv    the archive's songs found unfit
  not-music.txt   recordings of the private collection that are no music
  doubles.tsv     recordings that are there under more than one name: all of
                  them teach, or none does
  e-gmd-v1.0.0.csv  E-GMD's own list, which says what its test pieces are
                  (asked for only where E-GMD is taught on)

and `slakh-twins.tsv`, here: pieces of Slakh that are the same song as one to
check by or to test with, which are for nothing.

`stop_at_listed` is asked last, once the songs are read: whatever chose them,
nothing is taught if one of them is on a list.
"""

from __future__ import annotations

import argparse
import csv
import os
import re
import unicodedata
import zlib
from dataclasses import dataclass, field
from functools import cache

# The archive's songs, by the number their files are named for.
ARCHIVE = re.compile(r"(?:.*/)?(\d{6})\.mp3(?:\.flac)?")
TALK = {"003350", "003865", "003940", "003960", "003983", "003990", "004154"}


def title(name: str) -> str:
    """A song's title by its file's name, as letters and digits alone:
    without its number, its artist (the folder it is under), its guests and
    what stands in brackets."""

    def bare(words: str) -> str:
        return "".join(c for c in unicodedata.normalize("NFKD", words).casefold() if c.isalnum())

    artist = bare(name.split("/")[0])
    words = re.sub(r"\.\w{2,4}$", "", os.path.basename(name))
    words = re.sub(r"[(\[][^)\]]*[)\]]?", " ", re.sub(r"^\s*\d+[\s._-]+", "", words))
    parts = [bare(re.split(r"\b(?:feat|ft)\b", part, flags=re.I)[0]) for part in re.split(r"\s-\s", words)]
    return "".join(part for part in parts if part != artist)


def credited() -> set[str]:
    """The numbers of the archive's songs that are credited."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "fma-songs.tsv")) as f:
        return {f"{int(line.split(chr(9))[0]):06d}" for line in f if line[:1].isdigit()}


@dataclass
class Apart:
    """The songs to leave out: the names of those the nets are measured
    with, and the numbers of the archive's that were found unfit."""

    measured: set[str]
    unfit: set[str]


def apart(measured: str, unfit: str) -> Apart:
    """Both lists, read from their files."""

    def lines(path: str) -> list[str]:
        try:
            with open(os.path.expanduser(path)) as f:
                found = [line.strip() for line in f if line.strip()]
        except OSError as e:
            raise SystemExit(f"the songs to leave out cannot be read, so nothing is taught: {e}") from e
        if not found:
            raise SystemExit(f"{path} lists no songs to leave out, so nothing is taught")
        return found

    head, *rows = [line.split("\t")[0] for line in lines(unfit)]
    odd = [row for row in rows if not re.fullmatch(r"[0-9]{1,6}", row)]
    if head != "id" or not rows or odd:
        raise SystemExit(f"{unfit} is not a list of the archive's songs by their numbers {odd[:3]}, so nothing is taught")
    # (The list has the numbers as they are, the files with six digits.)
    return Apart(set(lines(measured)), {f"{int(row):06d}" for row in rows})


def teachable(names: list[str], root: str, lists: Apart) -> list[str]:
    """Those of the songs `names` (as their looks are named under `root`)
    that may be taught on."""
    lost = sorted(s for s in lists.measured if not os.path.exists(os.path.join(root, s + ".looks")))
    if len(lost) == len(lists.measured):
        known = credited() - TALK - lists.unfit
        return [name for name in names if (its := ARCHIVE.fullmatch(name)) and its[1] in known]
    if lost:
        raise SystemExit(f"{len(lost)} of the {len(lists.measured)} songs the nets are measured with are not under {root} {lost[:3]}, so nothing is taught")
    titles = {title(song) for song in lists.measured} | {""}
    return [name for name in names if name not in lists.measured and title(name) not in titles]


# Which songs of each set are for what.

TEACH, CHECK, TEST = SIDES = ("teach", "check", "test")
SPLITS = {"train": TEACH, "validation": CHECK, "test": TEST}
# One in so many is kept to check by.
EVERY = 10
TWINS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "slakh-twins.tsv")


@dataclass
class Lists(Apart):
    """All that says which songs may be taken."""

    """Songs of the private collection that are no music."""
    talk: set[str] = field(default_factory=set)
    """Of each set, its recordings that are there more than once: the names
    of each (the archive's without their folders)."""
    copies: dict[str, list[list[str]]] = field(default_factory=dict)
    """Pieces of Slakh (split/Track) whose song is there under another number."""
    twins: set[str] = field(default_factory=set)
    """The folder the lists are in."""
    folder: str = ""


def rows_of(path: str, head: str) -> list[list[str]]:
    """The rows of a table of two columns or more, whose first is `head`."""
    try:
        with open(os.path.expanduser(path), encoding="utf-8") as f:
            first, *rows = [line.rstrip("\n").split("\t") for line in f if line.strip()]
    except (OSError, ValueError) as e:
        raise SystemExit(f"a list of songs cannot be read, so nothing is taught: {e}") from e
    if first[0] != head or not rows or any(len(row) < 2 for row in rows):
        raise SystemExit(f"{path} is not the list it should be (a table by `{head}`), so nothing is taught")
    return rows


def twins() -> set[str]:
    """The pieces of Slakh that are for nothing."""
    return {row[0] for row in rows_of(TWINS, "piece")}


def copies(path: str) -> dict[str, list[list[str]]]:
    """Of each set, its recordings that are there under more than one name."""
    out: dict[str, list[list[str]]] = {}
    for which, names, *_ in rows_of(path, "set"):
        same = names.split(" | ")
        if len(same) < 2:
            raise SystemExit(f"{path} gives only one name for {names}, so nothing is taught")
        out.setdefault(which, []).append([os.path.basename(name) for name in same] if which == "fma" else same)
    return out


def lists(folder: str) -> Lists:
    """All the lists, from the folder they are in."""
    path = lambda name: os.path.join(os.path.expanduser(folder), name)
    both = apart(path("held.txt"), path("hold-out.tsv"))
    try:
        with open(path("not-music.txt"), encoding="utf-8") as f:
            talk = {line.rstrip("\n") for line in f if line.strip()}
    except OSError as e:
        raise SystemExit(f"the recordings that are no music cannot be read, so nothing is taught: {e}") from e
    if not talk:
        raise SystemExit(f"{path('not-music.txt')} is empty, so nothing is taught")
    return Lists(both.measured, both.unfit, talk, copies(path("doubles.tsv")), twins(), os.path.expanduser(folder))


def asks(ap: argparse.ArgumentParser) -> None:
    """Has a script ask for the lists."""
    ap.add_argument("--lists", required=True, help="the folder with held.txt, hold-out.tsv, not-music.txt and doubles.tsv (held.py)")


def tune(name: str) -> str | None:
    """The tune of an old 78 from the Great 78 Project, by the name it is
    kept under (`78_<title>_<players>_<number>`, the players sometimes
    left out), as letters alone and without its articles; None for any
    other piece."""
    base = os.path.basename(name)
    words = base[len("78_") :].split("_")
    if not base.startswith("78_") or len(words) < 2:
        return None
    title = [w for w in words[0].lower().split("-") if w not in ("the", "a", "an")]
    return "".join(c for c in "".join(title) if c.isalpha()) or None


def artist_folder(artist: str, id: str) -> str:
    """A folder name for an artist (or for the song alone, if it has none)."""
    name = re.sub(r"[^\w .,'&()+-]+", "_", artist, flags=re.UNICODE).strip(" ._")
    return name[:80] or f"unknown-{id}"


@cache
def artists() -> dict[str, str]:
    """The folder of each of the archive's songs among its artists'."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "fma-songs.tsv"), newline="", encoding="utf-8") as f:
        return {(id := row["id"].zfill(6)): artist_folder(row["artist"], id) for row in csv.DictReader(f, delimiter="\t")}


@cache
def egmd_splits(path: str) -> dict[str, str]:
    """Of E-GMD's recordings (without their endings), which of its splits
    each is in."""
    try:
        with open(path, newline="", encoding="utf-8") as f:
            return {os.path.splitext(row["audio_filename"])[0]: row["split"] for row in csv.DictReader(f)}
    except (OSError, KeyError) as e:
        raise SystemExit(f"E-GMD's own list cannot be read, so nothing is taught: {e}") from e


def set_of(root: str) -> str:
    """Which set a folder of looks holds, by its name."""
    above, name = os.path.split(os.path.normpath(os.path.expanduser(root)))
    return f"78s/{name}" if os.path.basename(above) == "78s" else name


def side_of(which: str, name: str, folder: str = "") -> str:
    """What a song of a set is for, by its name (a path from the set's
    folder of looks), if it is for anything. `folder` has E-GMD's list."""
    base = os.path.basename(name)
    one_in_ten = lambda words: CHECK if zlib.crc32(words.encode()) % EVERY == EVERY - 1 else TEACH
    if which == "aam":
        return CHECK if int(base[:4]) % EVERY == 0 else TEACH
    if which == "slakh":
        return SPLITS[name.split(os.sep)[0]]
    if which == "guitarset":
        return CHECK if base.startswith("05_") else TEACH
    if which == "e-gmd":
        split = egmd_splits(os.path.join(folder, "e-gmd-v1.0.0.csv")).get(os.path.splitext(name)[0])
        if split is None:
            raise SystemExit(f"E-GMD's own list does not have {name}, so nothing is taught")
        return SPLITS[split]
    if which == "78s/dance":
        # (One tune was often played by several bands.)
        return one_in_ten(tune(name) or base)
    # (A song goes where its album or its artist goes.)
    if which == "fma":
        return one_in_ten(artists()[ARCHIVE.fullmatch(name)[1]])
    if which in ("fma-artists", "music"):
        return one_in_ten(os.path.dirname(name))
    raise SystemExit(f"nothing says which songs of {which} may be taught on, so nothing is")


def sides(which: str, names: list[str], root: str, of: Lists, only: set[str] | None = None) -> dict[str, str]:
    """What each song of a set is for: `names` are those that are there
    (paths from `root`, their folder of looks, without `.looks`), of which
    only those in `only` are taken, if that is given. A song that is not in
    the answer is for nothing."""
    archive = which in ("fma", "fma-artists")
    if archive or which == "music":
        may = teachable(names, root, of)
        if which == "music":
            if not of.talk <= set(names):
                raise SystemExit(f"not-music.txt names what is not under {root}, so nothing is taught")
            may = [name for name in may if name not in of.talk]
        if not of.copies.get("fma" if archive else which):
            raise SystemExit(f"doubles.tsv names no recording of {which} that is there twice, so nothing is taught")
    elif which == "slakh":
        may = [name for name in names if os.path.dirname(name) not in of.twins]
    else:
        may = names
    side = {name: side_of(which, name, of.folder) for name in may if only is None or name in only}
    by = {os.path.basename(name) if archive else name: name for name in side}
    for same in of.copies.get("fma" if archive else which, []):
        teach = [by[name] for name in same if name in by and side[by[name]] == TEACH]
        if len(teach) < len(same):
            for name in teach:
                del side[name]
    return side


def stop_at_listed(which: str, teach: list[str], check: list[str], of: Lists) -> None:
    """The last gate before a lesson. Stops if one of the songs about to
    `teach` is on a list of those that may not, is of a part kept to test
    with, or is there under another name that is either, or to `check` by."""
    archive = which in ("fma", "fma-artists")
    key = os.path.basename if archive else str
    titles = {title(song) for song in of.measured}

    def out(name: str) -> bool:
        if archive:
            return key(name)[:6] in of.unfit | TALK
        if which == "music":
            return name in of.measured | of.talk or title(name) in titles
        if which == "slakh":
            return os.path.dirname(name) in of.twins or SPLITS.get(name.split(os.sep)[0]) != TEACH
        return side_of(which, name, of.folder) != TEACH

    barred = {key(name) for name in check}
    for same in of.copies.get("fma" if archive else which, []):
        if any(name in barred or out(name) for name in same):
            barred |= set(same)
    if wrong := [name for name in teach if key(name) in barred or out(name)]:
        raise SystemExit(f"{len(wrong)} songs of {which} may not teach, so nothing is taught: {sorted(wrong)[:3]}")


def looks_under(root: str) -> list[str]:
    """Every `.looks` file under `root`, as a path from it and without the
    ending, in order."""
    found = []
    for folder, _, files in os.walk(os.path.expanduser(root)):
        found += [os.path.relpath(os.path.join(folder, name), os.path.expanduser(root))[: -len(".looks")] for name in files if name.endswith(".looks")]
    return sorted(found)
