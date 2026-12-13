"""Has Demucs take each song apart into its drums, its bass, its singing and
the rest, and writes down how loud each is at every look.

    python teach/mark_stems.py --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/stems

`--sound` is a folder of `.wav` files as `write_sound` wrote them (the app's
own decoding of each song, so that a look and a mark are of the same
moment). For each, `<name>.stems.npy` is written under `--out`: one row per
look (twenty a second), holding the level in decibels of the drums, the
bass, the rest, the singing and the whole song. `--keep` also keeps the
parts themselves (mono, 22050 hertz, FLAC), for marks made from one part
alone: the pitch a voice sings, where the drums are struck.

Demucs is no part of buttercandy and is not needed to build or run it:
`pip install demucs soundfile` into an environment of its own. It is
A. Défossez's Hybrid Transformer Demucs (`htdemucs`); THIRD-PARTY.md says
what was taught from its marks.
"""
import argparse
import os
from pathlib import Path

import numpy as np
import soundfile
import torch

A_SECOND = 20  # looks a second (looks.py)


def levels(parts, rate):
    """[looks, parts] decibels: each part's level over each look's stretch."""
    hop = rate // A_SECOND
    looks = parts.shape[-1] // hop
    power = parts[..., : looks * hop].reshape(parts.shape[0], looks, hop).pow(2).mean(-1)
    return (10 * torch.log10(power + 1e-10)).T


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--sound", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--keep", default="", help="parts to keep as sound, e.g. vocals,drums,bass")
    args = parser.parse_args()
    from demucs.apply import apply_model
    from demucs.pretrained import get_model
    import julius

    device = "cuda" if torch.cuda.is_available() else "cpu"
    torch.set_num_threads(2)
    model = get_model("htdemucs").to(device)
    names = list(model.sources)
    order = [names.index(n) for n in ("drums", "bass", "other", "vocals")]
    keep = [k for k in args.keep.split(",") if k]
    source, out = Path(os.path.expanduser(args.sound)), Path(os.path.expanduser(args.out))
    files = sorted(source.rglob("*.wav"))
    done = 0
    for path in files:
        to = out / path.relative_to(source).with_suffix(".stems.npy")
        if to.exists():
            continue
        sound, rate = soundfile.read(str(path), dtype="float32", always_2d=True)
        if rate != model.samplerate or sound.shape[0] < rate:
            print(f"{path}: at {rate} hertz, or under a second long; left out")
            continue
        mix = torch.from_numpy(sound.T.copy()).to(device)
        if mix.shape[0] == 1:
            mix = mix.repeat(2, 1)
        # (As Demucs's own command does: evened to the song's level, and back.)
        ref = mix.mean(0)
        mean, std = ref.mean(), ref.std().clamp(min=1e-5)
        with torch.no_grad():
            parts = apply_model(model, ((mix - mean) / std)[None], device=device, shifts=0, split=True, overlap=0.25)[0]
        parts = (parts * std + mean)[order].mean(1)
        marks = torch.cat([levels(parts, rate), levels(mix.mean(0)[None], rate)], 1)
        to.parent.mkdir(parents=True, exist_ok=True)
        for name in keep:
            part = julius.resample_frac(parts[("drums", "bass", "other", "vocals").index(name)], rate, 22050)
            kept = to.with_name(to.name.replace(".stems.npy", f".{name}.flac"))
            soundfile.write(str(kept), part.clamp(-1, 1).cpu().numpy(), 22050, subtype="PCM_16", format="FLAC")
        unfinished = to.with_suffix(".part")
        with open(unfinished, "wb") as f:
            np.save(f, marks.cpu().numpy().astype(np.float16))
        os.replace(unfinished, to)
        done += 1
        if done % 25 == 0:
            print(f"{done} of {len(files)}", flush=True)
    print(f"{done} songs taken apart, {len(files) - done} were there already or left out")


if __name__ == "__main__":
    main()
