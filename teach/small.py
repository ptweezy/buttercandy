"""Writes a follower net again small, for the app: eight bits a weight
(`net.py`), with the check file the app's net is held against beside it.

    python teach/small.py ~/buttercandy-teach/nets/pulse.bin src/audio/pulse.bin

The teaching scripts write a net whole, which is what to keep and to go on
teaching from; this is what goes into the app, at a quarter the size. A
net of a few hundred thousand weights may as well go in whole.
"""

from __future__ import annotations

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import net as nets


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("net", help="a net as a teaching script wrote it")
    ap.add_argument("out", help="where to write it small (a .bin; its .check goes beside it)")
    ap.add_argument("--check-looks", default="~/buttercandy-teach/looks/band/pop.looks")
    args = ap.parse_args()
    net = nets.Follower.read(os.path.expanduser(args.net))
    out = os.path.expanduser(args.out)
    nets.write(net, out, nets.some_looks(os.path.expanduser(args.check_looks)), small=True)
    print(f"{out}: {os.path.getsize(out)} bytes, where whole it is {os.path.getsize(os.path.expanduser(args.net))}")


if __name__ == "__main__":
    main()
