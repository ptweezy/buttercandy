"""Has Beat This! mark each song's beats and bars.

    python teach/mark_beats.py --beat-this ~/src/beat_this --checkpoint final0.ckpt \\
        --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/beats

`--sound` is a folder of `.wav` files as `write_sound` wrote them. For each,
`<name>.beats` is written under `--out`: a line per beat, "<seconds> <n>",
n being 1 on the first beat of a bar, 2, 3, ... on those after it, and 0 on
beats before the first bar found.

Beat This! (F. Foscarin, J. Schlüter and G. Widmer, ISMIR 2024) is no part
of buttercandy and is not needed to build or run it: `--beat-this` is a
checkout of https://github.com/CPJKU/beat_this, and `--checkpoint` one of
its published weights. It hears each song whole, in both directions, which
the app's own net cannot when it follows music as it plays; THIRD-PARTY.md
says what was taught from its marks.
"""
import argparse
import os
import sys
from pathlib import Path


def lines(beats, downbeats):
    down = {round(float(d), 6) for d in downbeats}
    out, count = [], 0
    for beat in beats:
        beat = float(beat)
        if round(beat, 6) in down:
            count = 1
        elif count:
            count += 1
        out.append(f"{beat:.3f} {count}\n")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--beat-this", required=True)
    parser.add_argument("--checkpoint", required=True)
    parser.add_argument("--sound", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    sys.path.append(os.path.expanduser(args.beat_this))
    import torch
    from beat_this.inference import File2Beats

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.set_num_threads(2)
    tracker = File2Beats(checkpoint_path=os.path.expanduser(args.checkpoint), device=device, float16=False, dbn=False)
    source, out = Path(os.path.expanduser(args.sound)), Path(os.path.expanduser(args.out))
    files = sorted(source.rglob("*.wav"))
    done = 0
    for path in files:
        to = out / path.relative_to(source).with_suffix(".beats")
        if to.exists():
            continue
        beats, downbeats = tracker(str(path))
        to.parent.mkdir(parents=True, exist_ok=True)
        unfinished = to.with_suffix(".part")
        unfinished.write_text("".join(lines(beats, downbeats)))
        os.replace(unfinished, to)
        done += 1
        if done % 100 == 0:
            print(f"{done} of {len(files)}", flush=True)
    print(f"{done} songs marked, {len(files) - done} were there already")


if __name__ == "__main__":
    main()
