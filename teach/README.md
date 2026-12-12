# Teaching buttercandy's nets

The app hears music with a few small nets. It only runs them: they are
taught here, with PyTorch, and what comes out is a file of weights that is
built into the app. Nothing in this folder is needed to build or run
buttercandy.

| Net | Runs in | Taught by | Weights |
| --- | --- | --- | --- |
| The mind: another song has begun, this one is ending, how far through it is, what it is about to do, who is playing | `src/audio/mind.rs` | `teach_mind.py` | `src/audio/mind.bin` |
| The drum net: a kick, a snare or a hi-hat was struck | `src/audio/drums.rs` | `teach_drums.py` (`teach_the_drums` in `src/audio/train.rs` teaches it on the made-up kits alone, with no Python) | `src/audio/drums.bin` |

## How the mind is taught

1. **The app's own analyzer writes out what it hears.** A net must be
   taught on exactly what it will be shown in the app, so the songs are
   heard by the analyzer itself (an on-demand test) and written as
   `.looks` files: the music summed up twenty times a second
   (`src/audio/looks.rs`, `src/audio/teach.rs`).

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_TO=~/buttercandy-teach/looks/music cargo test --release --locked write_looks -- --ignored --nocapture
   ```

   It skips songs already written, so run it again when the folder grows.

2. **Songs are joined as sound.** Every tenth album is kept back from the
   teaching. `joined.py` lists those songs, and `write_joined_looks` plays
   each into another in every way a song follows a song, through one
   analyzer that goes on listening, as it does in the app: the teaching is
   checked against these.

   ```bash
   python teach/joined.py --looks ~/buttercandy-teach/looks/music --out ~/buttercandy-teach/held.txt
   ```

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_LIST=~/buttercandy-teach/held.txt BUTTERCANDY_TO=~/buttercandy-teach/looks/joined cargo test --release --locked write_joined_looks -- --ignored --nocapture
   ```

   The songs taught on are joined as sound too: `write_mixed_looks` writes
   three-minute streams of them following each other in ways picked at
   random, and the net is taught on these beside the songs laid end to end
   as looks.

   ```bash
   python teach/joined.py --looks ~/buttercandy-teach/looks/music --taught --out ~/buttercandy-teach/taught.txt
   ```

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_LIST=~/buttercandy-teach/taught.txt BUTTERCANDY_TO=~/buttercandy-teach/looks/mixed cargo test --release --locked write_mixed_looks -- --ignored --nocapture
   ```

3. **The script teaches on the looks** and writes the weights. As it goes
   it is checked on the kept-back songs joined as sound, and the net that
   tells those best is the one written. With it the script says how sure
   the app has to ask that net to be ("as the app would ask"): that number
   goes into `SURE` in `src/audio/mind.rs`.

   ```bash
   python teach/teach_mind.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --joined ~/buttercandy-teach/looks/joined --mixed ~/buttercandy-teach/looks/mixed --out src/audio/mind.bin
   ```

4. **The app's net is held against the script's net.** `mind.rs` and
   `mind.py` are two tellings of one net. Write the check file whenever the
   weights change; a unit test fails if the two no longer answer alike.

   ```bash
   python teach/check_mind.py --mind src/audio/mind.bin --looks ~/buttercandy-teach/looks/band/pop.looks --out src/audio/mind.check
   ```

   (`write_band_looks`, beside `write_looks`, writes the made-up songs that
   check file is cut from.)

5. **Measure on recordings that taught nothing.** `song_changes`
   (`src/audio/changes.rs`) hears marked recordings as the app would and
   says how many changes of song were told, how soon, and how many were
   told that were not there.

## How the drum net is taught

1. **The made-up kits are written out with their marks.** The project
   draws kits and pieces at random (`src/audio/kit.rs`); the last two
   hundred are kept back to check on.

   ```bash
   BUTTERCANDY_TO=~/buttercandy-teach/frames/kit BUTTERCANDY_CLIPS=2600 cargo test --release --locked write_made_up_lessons -- --ignored --nocapture
   ```

2. **The analyzer writes what the net is shown of the recordings.** E-GMD
   is people playing a kit, Slakh2100 whole pieces of music; both come with
   the MIDI of every hit, which is where the marks are read from.

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 BUTTERCANDY_TO=~/buttercandy-teach/frames/e-gmd BUTTERCANDY_EVERY=16 cargo test --release --locked write_drum_frames -- --ignored --nocapture
   ```

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/slakh/slakh2100_flac_redux BUTTERCANDY_TO=~/buttercandy-teach/frames/slakh BUTTERCANDY_ONLY=mix.flac cargo test --release --locked write_drum_frames -- --ignored --nocapture
   ```

3. **The script teaches on all three** and writes the weights. After each
   round it is checked on the pieces kept back of each kind, and the best
   round's net is the one written.

   ```bash
   python teach/teach_drums.py --made-up ~/buttercandy-teach/frames/kit --egmd ~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 ~/buttercandy-teach/frames/e-gmd --slakh ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/frames/slakh --out src/audio/drums.bin
   ```

4. **Measure on recordings that taught nothing.** `real_drums` scores the
   net on kits recorded and marked by hand, alone and under a whole band;
   `real_beats` and `scoreboard` say whether the beat still holds, since
   the grid leans on the drums it is told of.

## Where the truth comes from

Nothing is marked by hand.

- **Another song, an ending, how far through.** Whether two stretches of
  music are the same song, and how long a song has left to run, is known
  of any music kept in files. `streams.py` lays songs one after another in
  the ways music follows music (played on, faded, skipped, cut) and in the
  ways one song is heard out of order (sought through, paused), and the
  truth comes with them.
- **What the music is about to do.** `hindsight.py` reads it off each song
  once the whole of it is known: where it grew far louder or its kick came
  back, where it fell away, where it went over to another part. The net is
  asked to say so a few seconds before.
- **Who is playing.** Slakh2100 is whole pieces of music rendered from
  MIDI, with every part's notes kept. `slakh.py` writes, beside each
  piece's looks, which kinds of instrument are sounding when.

## What was learned the hard way

- **Show the net nothing that remembers.** A look also holds the hardest
  hits and a few measures of the sound, and the net is not shown them:
  they are weighed against what the analyzer heard before, so they read
  one way in a song heard from its start and another after a leap. A net
  shown them learned to spot a fresh analyzer, which told it of every new
  song in the teaching and of few in the app.
- **Check on sound, not on looks.** Songs laid end to end as looks are not
  quite what the analyzer hears when one song runs into another. The net
  that did best on looks was not the one that did best on sound.
- **A leap is heard as a burst.** Where the music leaps, the analyzer hears
  all of the new sound as new at once. Looks laid end to end have no such
  burst, so `streams.py` puts one in at every leap, as large as the
  analyzer would make it.
- **Even out what the filters make.** Without it the first layers' outputs
  ran away within a hundred steps and nothing was learned. The evening out
  is folded into the weights when they are written, so the app does none.
- **Keep sixteen-bit floats to the filters.** With them in the memory the
  teaching came to nothing at once.
- **The first sound is a song beginning.** Counting it as one took the
  songs told where none began down by more than half.
- **A fade is not yet a song.** Taught only fades with the next song
  coming in under them, the net told of a song wherever music faded out,
  with nothing after it: at the end of every clip that fades. Songs that
  fade to nothing, with the next one long in coming or never coming, took
  that away, and with it most of the songs told where none is.
- **Sure for two chunks running.** A song is told when the net has been
  sure of one twice in a row. That costs half a second and takes away a
  third of the songs told where none is.
- **Judge a net where it will be used.** How wrong the answers are, summed
  over a stream, does not say which net tells songs best. Each net is
  asked how sure it has to be to tell of no more than one song in fifty
  minutes where none is, and judged by the changes it tells at that.
- **More songs would not help yet.** The net tells no more of the changes
  between songs it was taught on than between songs kept back from it. It
  is short of something to go by, not of songs.
- **Count a hop as the analyzer does.** At 44.1 kHz a hop is 220.5 samples,
  which the analyzer takes as 221 and Python's `round` as 220. With the
  marks half a sample a hop adrift, the drum net learned nothing from the
  whole of Slakh.
- **A hat struck with a snare.** In kits as they are played a hi-hat mostly
  falls with the snare and cannot be heard under it, so a net taught on
  them tells a hat with a lone snare more readily. Not asking for the hat
  there cost more hats than it saved, and the bar's first beat with them.

## What teaches, and what only measures

- **Taught on:** a private collection of songs, which stays where it is:
  only the weights learned from it are here. Sets under licenses that
  allow it are named in `THIRD-PARTY.md`.
- **Only measured on:** the recordings named in `THIRD-PARTY.md` under
  "measured against". Nothing is taught on them, and the scripts here
  never read them.

## What you need

Python 3.11 or newer with `torch` and `numpy`; a GPU makes it minutes
rather than hours.
