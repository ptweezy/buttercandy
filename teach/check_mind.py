"""Writes src/audio/mind.check: some looks of a song and what the mind answers
after each chunk of them, for the app's own net to be held against
(`the_mind_answers_as_it_was_taught` in src/audio/mind.rs). Run it whenever
mind.bin is written anew:

  python teach/check_mind.py --mind src/audio/mind.bin --same src/audio/same.bin --looks ~/buttercandy-teach/looks/band/pop.looks \\
      --out src/audio/mind.check

The song should be one of the made-up ones (the file goes into the
repository). Twelve seconds of it are taken, from `--from` seconds in.
"""

from __future__ import annotations

import argparse
import os
import struct

import numpy as np
import torch

import looks as looks_of
from looks import A_SECOND
from mind import Mind
from net import Follower

ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--mind", required=True)
ap.add_argument("--looks", required=True)
ap.add_argument("--same", required=True, help="the fingerprint net's weights")
ap.add_argument("--out", required=True)
ap.add_argument("--from", dest="start", type=float, default=20.0)
ap.add_argument("--seconds", type=float, default=12.0)
args = ap.parse_args()

net = Mind.read(os.path.expanduser(args.mind), Follower.read(os.path.expanduser(args.same))).eval()
looks = looks_of.read(os.path.expanduser(args.looks))
at = int(args.start * A_SECOND)
looks = np.ascontiguousarray(looks[at : at + int(args.seconds * A_SECOND)])
with torch.no_grad():
    answers = torch.sigmoid(net(torch.from_numpy(looks)[None])[0][0]).numpy()
with open(os.path.expanduser(args.out), "wb") as f:
    f.write(b"bcmindck" + struct.pack("<II", len(looks), len(answers)))
    f.write(looks.astype("<f4").tobytes() + answers.astype("<f4").tobytes())
print(f"{len(looks)} looks, {len(answers)} chunks; the last answers: {np.round(answers[-1], 4)}")
