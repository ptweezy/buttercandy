"""Lays the songs of the Free Music Archive out by artist, as the private
collection is laid out by album: `looks/fma-artists/<artist>/` holds a link
to each song's looks and `links/fma-artists/<artist>/` one to its sound.
The fingerprint and the mind take a folder for one artist's (or album's)
songs: those are shown together and kept back together (README.md).

    python teach/fma_artists.py ~/buttercandy-teach

The artists are read from `fma-songs.tsv`, beside this script. A song is
laid out once its looks are written (`looks/fma`) and its sound linked
(`links/fma`); run it again as more are, and only the new are linked.
"""

from __future__ import annotations

import csv
import os
import re
import sys

teach = os.path.expanduser(sys.argv[1])
by_id = {}
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "fma-songs.tsv"), newline="", encoding="utf-8") as f:
    for row in csv.DictReader(f, delimiter="\t"):
        by_id[row["id"].zfill(6)] = row["artist"]


def folder(artist: str, id: str) -> str:
    """A folder name for an artist (or for the song alone, if it has none)."""
    name = re.sub(r"[^\w .,'&()+-]+", "_", artist, flags=re.UNICODE).strip(" ._")
    return name[:80] or f"unknown-{id}"


made = {"looks": 0, "links": 0}
artists = set()
looks = os.path.join(teach, "looks", "fma")
for dir, _, files in os.walk(looks):
    for file in files:
        if not file.endswith(".looks"):
            continue
        song = file[: -len(".looks")]
        id = song.split(".")[0]
        if id not in by_id:
            continue
        sound = os.path.join(teach, "links", "fma", os.path.relpath(dir, looks), song)
        if not os.path.exists(sound):
            continue
        artist = folder(by_id[id], id)
        artists.add(artist)
        for kind, target, name in (("looks", os.path.join(dir, file), file), ("links", sound, song)):
            to = os.path.join(teach, kind, "fma-artists", artist, name)
            if os.path.lexists(to):
                continue
            os.makedirs(os.path.dirname(to), exist_ok=True)
            os.symlink(target, to)
            made[kind] += 1
print(f"by artist: {len(artists)} artists; new links: {made['looks']} looks, {made['links']} sounds")
