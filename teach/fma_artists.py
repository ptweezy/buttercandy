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

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import held

teach = os.path.expanduser(sys.argv[1])
folders = held.artists()


made = {"looks": 0, "links": 0}
artists = set()
looks = os.path.join(teach, "looks", "fma")
for dir, _, files in os.walk(looks):
    for file in files:
        if not file.endswith(".looks"):
            continue
        song = file[: -len(".looks")]
        id = song.split(".")[0]
        if id not in folders:
            continue
        sound = os.path.join(teach, "links", "fma", os.path.relpath(dir, looks), song)
        if not os.path.exists(sound):
            continue
        artist = folders[id]
        artists.add(artist)
        for kind, target, name in (("looks", os.path.join(dir, file), file), ("links", sound, song)):
            to = os.path.join(teach, kind, "fma-artists", artist, name)
            if os.path.lexists(to):
                continue
            os.makedirs(os.path.dirname(to), exist_ok=True)
            os.symlink(target, to)
            made[kind] += 1
print(f"by artist: {len(artists)} artists; new links: {made['looks']} looks, {made['links']} sounds")
