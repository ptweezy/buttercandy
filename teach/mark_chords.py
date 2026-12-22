"""Has the BTC chord net mark each song's chords.

    python teach/mark_chords.py --btc ~/src/BTC-ISMIR19 \\
        --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/chords

`--sound` is a folder of `.wav` files as `write_sound` wrote them. For each,
`<name>.npy` is written under `--out`: one row per frame of 10/108 seconds,
of how likely each of BTC's 25 chords is there (C, C minor, C sharp, C sharp
minor, ... B, B minor, none). One that is there already is left alone.
`--part 1 --parts 4` does only every fourth file, from the second, so that
several can run side by side.

BTC (J. Park, K. Choi, S. Jeon, D. Kim and J. Park, "A Bi-Directional
Transformer for Musical Chord Recognition", ISMIR 2019) is no part of
buttercandy and is not needed to build or run it: `--btc` is a checkout of
https://github.com/jayg996/BTC-ISMIR19, whose features, model and weights
(`run_config.yaml`, `test/btc_model.pt`) are used as they are. It hears
each song in both directions, ten seconds at a time, which the app's own
net cannot when it follows music as it plays; THIRD-PARTY.md says what was
taught from its marks. It needs `librosa`, `pyyaml` and `torch`.
"""
import argparse
import os
import sys
from pathlib import Path


def padded_features(path, config, librosa, np):
    """BTC's features of a song its own code cannot take: one shorter than
    the ten seconds it hears at a time, or whose last piece is too short
    to hear. It is heard as BTC hears any song, with silence after it
    (at least a second of last piece); the rows past its end tell nothing."""
    sound, rate = librosa.load(str(path), sr=config.mp3["song_hz"], mono=True)
    piece = int(config.mp3["song_hz"] * config.mp3["inst_len"])
    want = len(sound)
    if want <= piece:
        want = piece + rate
    elif (want - 1) % piece + 1 < rate:
        want += rate - ((want - 1) % piece + 1)
    sound = np.pad(sound, (0, want - len(sound)))
    parts, at = [], 0
    while len(sound) > at + piece:
        parts.append(sound[at : at + piece])
        at += piece
    parts.append(sound[at:])
    feature = np.concatenate(
        [
            librosa.cqt(
                part,
                sr=rate,
                n_bins=config.feature["n_bins"],
                bins_per_octave=config.feature["bins_per_octave"],
                hop_length=config.feature["hop_length"],
            )
            for part in parts
        ],
        axis=1,
    )
    return np.log(np.abs(feature) + 1e-6)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--btc", required=True, help="a checkout of BTC-ISMIR19")
    parser.add_argument("--sound", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--part", type=int, default=0)
    parser.add_argument("--parts", type=int, default=1)
    args = parser.parse_args()
    repo, source, out = (Path(os.path.expanduser(p)) for p in (args.btc, args.sound, args.out))
    sys.path.append(str(repo))
    import numpy as np
    import torch
    import yaml

    # (BTC's code is from 2019: it asks for NumPy's old name for a float,
    # and reads its settings in a way PyYAML no longer allows. The same
    # settings are read here, safely.)
    np.float = float
    import librosa
    from btc_model import BTC_model, HParams
    from utils.mir_eval_modules import audio_file_to_features

    torch.set_num_threads(2)
    with open(repo / "run_config.yaml") as f:
        config = HParams(**yaml.safe_load(f))
    model = BTC_model(config=config.model).eval()
    checkpoint = torch.load(str(repo / "test" / "btc_model.pt"), map_location="cpu", weights_only=False)
    mean, std = checkpoint["mean"], checkpoint["std"]
    model.load_state_dict(checkpoint["model"])
    steps = config.model["timestep"]
    files = sorted(source.rglob("*.wav"))[args.part :: args.parts]
    done = 0
    for path in files:
        to = out / path.relative_to(source).with_suffix(".npy")
        if to.exists():
            continue
        try:
            feature, _, _ = audio_file_to_features(str(path), config)
        except (librosa.util.exceptions.ParameterError, UnboundLocalError):
            feature = padded_features(path, config, librosa, np)
        feature = (feature.T - mean) / std
        frames = feature.shape[0]
        feature = np.pad(feature, ((0, (-frames) % steps), (0, 0)))
        with torch.no_grad():
            x = torch.tensor(feature, dtype=torch.float32).reshape(-1, steps, feature.shape[1])
            hidden, _ = model.self_attn_layers(x)
            likely = torch.softmax(model.output_layer.output_projection(hidden), -1)
        likely = likely.reshape(-1, likely.shape[-1])[:frames].numpy().astype(np.float16)
        to.parent.mkdir(parents=True, exist_ok=True)
        # (Under another name until it is whole: a run cut short leaves
        # nothing that looks finished.)
        unfinished = to.with_suffix(".part")
        with open(unfinished, "wb") as f:
            np.save(f, likely)
        os.replace(unfinished, to)
        done += 1
        if done % 25 == 0:
            print(f"{done} of {len(files)}", flush=True)
    print(f"{done} songs marked, {len(files) - done} were there already")


if __name__ == "__main__":
    main()
