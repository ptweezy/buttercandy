"""Has All-In-One mark each song's parts.

    python teach/mark_parts.py --sound ~/buttercandy-teach/sound/music \\
        --out ~/buttercandy-teach/marks/parts --work ~/buttercandy-teach/marks/_parts-work

`--sound` is a folder of `.wav` files as `write_sound` wrote them. For each,
`<name>.parts` is written under `--out`: a line per part of the song,
"<from> <to> <kind>", in seconds, the kind being one of start, end, intro,
outro, break, bridge, inst, solo, verse and chorus.

All-In-One (T. Kim and J. Nam, "All-In-One metrical and functional
structure analysis with neighborhood attentions on demixed audio", WASPAA
2023) is no part of buttercandy and is not needed to build or run it: this
script wants its package (`allin1`, https://github.com/mir-aidj/all-in-one)
where it runs. It takes each song apart into four stems first and hears
the whole of it at once, which the app's own net cannot when it follows
music as it plays; THIRD-PARTY.md says what was taught from its marks.

It names what it makes after each file's name alone, and songs of one name
are common (two albums' "Intro"), so the songs are given to it a few at a
time (`--batch`) under numbers, in `--work`, where the stems it makes are
kept only until a batch is done.
"""
import argparse
import os
import shutil
import time
import wave
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--sound", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--model", default="harmonix-all")
    parser.add_argument("--batch", type=int, default=16)
    parser.add_argument("--share", type=int, nargs=2, default=[0, 1], help="mark only every n-th song, from the k-th: k n")
    parser.add_argument("--tries", type=int, default=3, help="how often a song is tried alone (a minute apart) before it is left")
    parser.add_argument("--longest", type=float, default=900.0, help="songs longer than this are left out, in seconds")
    args = parser.parse_args()
    try:
        # (Its attention's exact kernels: the quick ones round coarsely.)
        import natten

        natten.disable_gemm_na()
    except (ImportError, AttributeError):
        pass
    import allin1
    import torch

    device = "cuda" if torch.cuda.is_available() else "cpu"
    source, out, work = (Path(os.path.expanduser(p)) for p in (args.sound, args.out, args.work))
    work = work / f"{args.share[0]}-of-{args.share[1]}"
    files = sorted(source.rglob("*.wav"))[args.share[0] :: args.share[1]]
    todo = [path for path in files if not (out / path.relative_to(source).with_suffix(".parts")).exists()]
    print(f"{len(files)} songs, {len(files) - len(todo)} marked already", flush=True)
    # (All-In-One weighs every moment of a song against every other: a
    # recording much longer than a song wants more memory than there is.)
    longest = []
    for path in todo:
        with wave.open(str(path)) as sound:
            if sound.getnframes() / sound.getframerate() > args.longest:
                longest.append(path)
    todo = [path for path in todo if path not in longest]
    for path in longest:
        print(f"left out, longer than {args.longest:.0f} s: {path.name}", flush=True)

    def marked(batch: list[Path], fresh: bool) -> bool:
        """Have it mark `batch` (anew, or going on from what a try that
        failed left), and write the marks out."""
        if fresh:
            shutil.rmtree(work, ignore_errors=True)
        (work / "in").mkdir(parents=True, exist_ok=True)
        links = []
        for path in batch:
            # (A hard link, or a copy: it follows a symbolic one back to
            # the song's own name.)
            link = work / "in" / f"{todo.index(path):05d}.wav"
            if not link.exists():
                try:
                    os.link(path, link)
                except OSError:
                    shutil.copyfile(path, link)
            links.append(link)
        try:
            found = allin1.analyze(
                links,
                model=args.model,
                device=device,
                demix_dir=work / "demix",
                spec_dir=work / "spec",
                keep_byproducts=True,
                multiprocess=False,
            )
        except Exception as error:
            print(f"{len(batch)} from {batch[0].name} failed: {str(error)[:200]}", flush=True)
            if device == "cuda":
                torch.cuda.empty_cache()
            return False
        found = found if isinstance(found, list) else [found]
        for path, result in zip(batch, found):
            to = out / path.relative_to(source).with_suffix(".parts")
            to.parent.mkdir(parents=True, exist_ok=True)
            unfinished = to.with_suffix(".unfinished")
            unfinished.write_text("".join(f"{s.start:.2f} {s.end:.2f} {s.label}\n" for s in result.segments))
            os.replace(unfinished, to)
        return True

    # A batch may fail for want of memory on a graphics card that is
    # shared: it is tried again a minute later, and then song by song, so
    # that one song does not keep the rest from being marked.
    for at in range(0, len(todo), args.batch):
        batch = todo[at : at + args.batch]
        if not marked(batch, True):
            time.sleep(60)
            if not marked(batch, False):
                for path in batch:
                    for _ in range(args.tries):
                        if marked([path], False):
                            break
                        time.sleep(60)
                    else:
                        print(f"left unmarked: {path.name}", flush=True)
        print(f"{min(at + args.batch, len(todo))} of {len(todo)}", flush=True)
    shutil.rmtree(work, ignore_errors=True)
    print("all marked")


if __name__ == "__main__":
    main()
