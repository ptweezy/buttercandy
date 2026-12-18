"""Songs joined as sound and heard as the app hears them. The mind's
teaching is checked against some (`write_joined_looks` in
src/audio/teach.rs writes them, from the songs kept back from the
teaching), and others are taught on, beside the songs laid end to end as
looks (`write_mixed_looks`, from the songs taught on).

  python teach/joined.py --looks ~/buttercandy-teach/looks/music --lists <lists> --side check --out <list>
  python teach/joined.py --looks ~/buttercandy-teach/looks/music --lists <lists> --side teach --out <list>

write the lists of songs for the two to join, as held.py has them. (Before
there are any lists, `--measure` makes the first, `held.txt`: every tenth
album of the private collection, to measure the nets with. It is made once,
and never written again: a net may have been taught on what another division
would keep back.)
"""

from __future__ import annotations

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import held
import looks as looks_of
from looks import A_SECOND, WHO
from streams import Stream

WAYS = ("plays on", "faded", "skipped", "cut", "sought", "paused")


def read(root: str) -> dict[str, list[Stream]]:
    """The joined streams under `root`, way by way: their looks, where the
    song changes and where the same song goes on. (The first sound of each
    is a song beginning too.)"""
    out: dict[str, list[Stream]] = {}
    for way in WAYS:
        folder = os.path.join(root, way.replace(" ", "-"))
        if not os.path.isdir(folder):
            continue
        for name in sorted(os.listdir(folder)):
            if not name.endswith(".looks"):
                continue
            looks = looks_of.read(os.path.join(folder, name))
            n = len(looks)
            s = Stream(looks, np.zeros(n, np.int32), np.zeros(n, np.float32), np.zeros(n, np.float32), [(0, 0)])
            with open(os.path.join(folder, name[:-6] + ".at")) as f:
                for line in f:
                    kind, at = line.split()
                    at = int(float(at) * A_SECOND)
                    if kind == "change":
                        # (A fade is marked at its middle, and may well be
                        # told a little before that.)
                        at -= A_SECOND if way == "faded" else 0
                        s.changes.append((at, at))
                    else:
                        s.seeks.append(at)
            out.setdefault(way, []).append(s)
    return out


def read_mixed(root: str) -> list[Stream]:
    """The streams joined as sound to teach on: their looks, where a song
    takes over (at once, or from a fade's beginning to its middle), and
    where the same song goes on. Nothing else is known of them: not how
    far through its song each look is, nor what comes next."""
    out = []
    for name in sorted(os.listdir(root)):
        if not name.endswith(".looks"):
            continue
        looks = looks_of.read(os.path.join(root, name))
        n = len(looks)
        s = Stream(looks, np.zeros(n, np.int32), np.zeros(n, np.float32), np.zeros(n, np.float32), [(0, 0)])
        s.ahead = np.full((n, 3), np.inf, np.float32)
        s.known = np.zeros(n, np.float32)
        s.who = np.full((n, WHO), -1, np.int8)
        s.only_songs = True
        with open(os.path.join(root, name[:-6] + ".at")) as f:
            for line in f:
                kind, *at = line.split()
                at = [int(float(t) * A_SECOND) for t in at]
                if kind == "change":
                    s.changes.append((at[0], at[0]))
                elif kind == "fade":
                    s.changes.append(((at[0] + at[1]) // 2, at[0]))
                else:
                    s.seeks.append(at[0])
        s.changes.sort()
        out.append(s)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--looks", required=True, help="the folder of .looks files the teaching is given")
    ap.add_argument("--out", required=True, help="where to write the list of songs")
    ap.add_argument("--side", choices=(held.TEACH, held.CHECK), help="list the songs to teach on, or those kept back to check by")
    ap.add_argument("--lists", help="the folder with the lists of songs to leave out (held.py), for --side")
    ap.add_argument("--measure", action="store_true", help="list every tenth album, to measure the nets with (held.txt)")
    args = ap.parse_args()
    if bool(args.side) == args.measure or bool(args.side) != bool(args.lists):
        ap.error("either --side with --lists, or --measure")
    if args.measure:
        listed = [s.name[: -len(".looks")] for s in looks_of.halves(looks_of.folder(os.path.expanduser(args.looks)))[1]]
    else:
        listed = [s.name[: -len(".looks")] for s in looks_of.gathered(args.looks, held.lists(args.lists))[args.side == held.CHECK]]
    # (The songs to measure with are settled once: never written over.)
    with open(os.path.expanduser(args.out), "x" if args.measure else "w") as f:
        f.writelines(name + "\n" for name in listed)
    print(f"{len(listed)} songs written to {args.out}")


if __name__ == "__main__":
    main()
