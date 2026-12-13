# Teaching buttercandy's nets

The app hears music with a few small nets. It only runs them: they are
taught here, with PyTorch, and what comes out is a file of weights that is
built into the app. Nothing in this folder is needed to build or run
buttercandy.

| Net | Runs in | Taught by | Weights |
| --- | --- | --- | --- |
| The mind: another song has begun, this one is ending, how far through it is, what it is about to do, who is playing | `src/audio/mind.rs` | `teach_mind.py` | `src/audio/mind.bin` |
| The drum net: a kick, a snare or a hi-hat was struck | `src/audio/drums.rs` | `teach_drums.py` (`teach_the_drums` in `src/audio/train.rs` teaches it on the made-up kits alone, with no Python) | `src/audio/drums.bin` |
| The fingerprint: a handful of numbers that are alike anywhere in one song and unlike in another; the mind weighs them | `src/audio/net.rs` (run by `mind.rs`) | `teach_same.py` | `src/audio/same.bin` |
| The pulse: where in the beat and the bar the music is, and how fast it goes; the grid weighs its word on how fast the beat goes, where the beats fall and which of them begins the bar | `src/audio/net.rs` (run by `analysis.rs`) | `teach_pulse.py` | `src/audio/pulse.bin` |
| The harmony: the notes sounding, the bass note, the chord and the key; the chords weigh its word | `src/audio/net.rs` (run by `analysis.rs`) | `teach_chords.py` | `src/audio/chords.bin` |
| Who is heard: whether somebody sings, and which of twenty instruments play; the ear readout shows the singing | `src/audio/who.rs` | `teach_who.py` | `src/audio/who.bin` |
| The form: where the song went over to another part, that it is about to, and which kind of part is playing (a verse, a chorus...); the song's form weighs its word | `src/audio/net.rs` (run by `analysis.rs`) | `teach_form.py` | `src/audio/form.bin` |

The last five are one make of net, a follower (`net.py`, `src/audio/net.rs`):
a stack of filters along time that answers at every look, from that look
and the seconds before it.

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

## How the follower nets are taught

Each is taught on the same `.looks` files as the mind, by a script that
writes the weights and, beside them, a check file (`same.check` and so
on): some looks of a made-up song and what the script's net answered at
each. `the_nets_answer_as_they_were_taught` in `src/audio/net.rs` holds the
app's net to it.

```bash
python teach/teach_same.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --steps 12000 --wide 96 --out src/audio/same.bin
python teach/truth.py ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/looks/slakh
python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --out src/audio/pulse.bin
python teach/teach_chords.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --out src/audio/chords.bin
```

The pulse and the harmony are taught on two kinds of music at once
(`--shares` says how often on each): Slakh's pieces, where the truth is
exact but the sound is rendered, and real recordings that other nets have
marked, where the sound is real and the truth is only as good as those
nets. See "Recordings marked by other nets" below.

- **The fingerprint** is shown a few stretches from each of some songs,
  and what it makes of each is pulled toward the same song's other
  stretches and away from every other song's. Songs of one folder (an
  artist's, an album's) are shown together as often as not: those are the
  hardest to tell apart and the ones most often played in a row. The mind
  is then taught again with the fingerprint beside it (`teach_mind.py
  --same`, and `check_mind.py --same`): the fingerprint changes, the mind
  must be taught anew.
- **The pulse** answers with a point on a circle for the beat and another
  for the bar (once round is one beat, or one bar), so that a net unsure
  of itself answers near the middle, and with one of forty tempos. Each
  stretch is played faster or slower than written (`--paces`), so that
  every tempo is heard, and pieces in three may be taught on more often
  than their share (`--threes`): there are few of them.
- **The harmony** hears each stretch a few notes higher or lower than
  written, so that every key is heard as often as any other.
- **Who is heard** is taught three ways at once: on OpenMIC's clips, each
  marked as a whole for a few instruments, two of them often laid over
  each other; on Slakh's pieces, where it is known which kinds play when;
  and on real songs taken apart (`--songs`), where it is known when the
  voice, the drums and the bass are heard.

  ```bash
  BUTTERCANDY_FROM=~/buttercandy-teach/openmic/openmic-2018/audio BUTTERCANDY_TO=~/buttercandy-teach/looks/openmic cargo test --release --locked write_looks -- --ignored --nocapture
  python teach/teach_who.py --openmic ~/buttercandy-teach/openmic/openmic-2018 --clips ~/buttercandy-teach/looks/openmic --looks ~/buttercandy-teach/looks/slakh --songs ~/buttercandy-teach/looks/music --out ~/buttercandy-teach/nets/who.bin
  ```

- **The form** is taught on real songs alone, whose parts another net
  marked (see "Recordings marked by other nets" below). It answers four
  things at every look: how long ago the song last went over to another
  part, in half seconds up to eight; how soon it will again; which of
  seven kinds of part is playing; and a few numbers that are pulled
  toward the same song's other parts of that kind and away from its parts
  of other kinds. A part is known by what came before it, so each stretch
  is ninety seconds long, and nothing is asked of its first thirty unless
  it begins where the song does (with a little silence before it, as the
  app hears a song begin).

  ```bash
  python teach/teach_form.py --looks ~/buttercandy-teach/looks/music --wide 128 --further --deep --semis --steps 10000 --check 500 --average 0.999 --out ~/buttercandy-teach/nets/form.bin
  ```

  With `--average`, what is checked and kept is the net's weights
  averaged over the steps before (see below).

A net can be made wider (`--wide`), its stack of filters laid twice over
(`--deep`), and shown more of each look: the single notes (`--semis`) and
the new sound of each look's first half (`--early`). A wide net is large
whole, so it is written small for the app (`small.py`): eight bits a
weight, a quarter the size, and no worse by any score here.

```bash
python teach/small.py ~/buttercandy-teach/nets/pulse.bin src/audio/pulse.bin
```

The nets in the app were taught wide and long, which takes some hours on
one graphics card (each keeps the best of itself as it goes, by the songs
kept back):

```bash
python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --steps 150000 --wide 256 --deep --semis --early --paces 0.6 1.7 --threes 4 --check 5000 --rate 1.5e-3 --out ~/buttercandy-teach/nets/pulse.bin
python teach/teach_chords.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --steps 100000 --wide 256 --deep --semis --check 5000 --rate 1.5e-3 --out ~/buttercandy-teach/nets/chords.bin
python teach/teach_who.py --openmic ~/buttercandy-teach/openmic/openmic-2018 --clips ~/buttercandy-teach/looks/openmic --looks ~/buttercandy-teach/looks/slakh --songs ~/buttercandy-teach/looks/music --steps 120000 --wide 192 --deep --semis --check 3000 --rate 1.5e-3 --out ~/buttercandy-teach/nets/who.bin
```

## Recordings marked by other nets

Nobody has marked the beats, the chords or the parts of a private
collection of songs, and rendered MIDI does not sound like a record. So the songs are
marked by nets that others have published, which hear a whole song at
once, in both directions, at leisure: the app's nets, which must follow
music as it plays, are then taught to say the same from the past alone.
None of those nets is part of buttercandy or needed to build or run it,
and only what they said of the songs is used.

1. **The songs are written out as the app decodes them**, so that the
   marking nets hear exactly what the looks were made from.

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_TO=~/buttercandy-teach/sound/music cargo test --release --locked write_sound -- --ignored --nocapture
   ```

2. **Each net marks them.** Beat This! marks the beats and the bars, BTC
   the chords, Demucs takes each song apart into its drums, its bass, its
   singing and the rest, and All-In-One marks where each part of the song
   begins and which kind it is (a verse, a chorus...). Each script says
   at its top where its net comes from and what it needs.

   ```bash
   python teach/mark_beats.py --beat-this ~/src/beat_this --checkpoint final0.ckpt --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/beats
   python teach/mark_chords.py --btc ~/src/BTC-ISMIR19 --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/chords
   python teach/mark_stems.py --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/stems
   python teach/mark_parts.py --sound ~/buttercandy-teach/sound/music --out ~/buttercandy-teach/marks/parts --work ~/buttercandy-teach/marks/_parts-work
   ```

3. **The marks are written beside the looks**, in the same files Slakh's
   truth is (`.pulse`, `.notes`, and `.parts` for the levels of the four
   parts), with what a marking net did not say left as unknown: BTC tells
   a chord, and neither which notes sound nor the bass note. The song's
   form has a file of its own (`.form`): the kind of part each look is
   in, and how long since and until the song goes over to another.

   ```bash
   python teach/marks.py --looks ~/buttercandy-teach/looks/music --beats ~/buttercandy-teach/marks/beats --chords ~/buttercandy-teach/marks/chords --stems ~/buttercandy-teach/marks/stems --parts ~/buttercandy-teach/marks/parts
   ```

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
- **The same song or another.** Known of any two stretches of music kept
  in files: `teach_same.py` needs nothing else.
- **The beat, the bar, the notes, the chord, the key.** From Slakh's MIDI
  again: `truth.py` writes, beside each piece's looks, where its beats
  and bars fall by the MIDI's own tempos and time signatures, which notes
  sound, the triad that best fits each beat's notes, and the key whose
  scale best fits the whole piece's.
- **Real instruments and a voice.** OpenMIC-2018's clips of real
  recordings are marked by people for a few instruments each
  (`openmic.py`). Every clip is under its own license, and clips of every
  license are taught on; the set's own test half is only measured on.
- **Real recordings.** The beats, bars and chords of the songs taught on,
  and where in them a voice sings and the drums and the bass play, are
  as other nets marked them ("Recordings marked by other nets").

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
- **Rendered music is not enough.** A pulse net taught on Slakh alone
  found far fewer of the beats of real recordings than one also taught on
  real songs as another net had marked them, though those marks are not
  always right and Slakh's are.
- **A chord wants the single notes.** Twelve pitch classes say which notes
  sound and not how high or low each is. Shown the notes one by one, the
  harmony net was better after a twentieth of its teaching than the last
  one was at the end of its own.
- **A net says fast music is slow, if it has heard none.** Taught on songs
  played up to a third faster than written, the pulse net named the
  fastest dances at half their speed nine times in ten.
- **Weigh a net's beats as the music went, not as it stands.** The grid
  first asked the net where in the beat the music is now. Where the net
  counted every other beat, that pushed the grid off beats it had right.
  Laying the grid's comb over what the net said at each moment of the
  last few seconds needs no agreement on the tempo.
- **One mark for a whole clip teaches little about a moment.** The who net
  tells singing well, taught where in real songs a voice is heard. Its
  kinds of instrument, taught mostly from clips marked as a whole, tell
  the drums and the bass no better than the mind does.
- **Eight bits a weight is enough.** Rounding a net's weights to 255
  levels, each filter output by its own scale, changed none of its scores.
- **A stretch played faster does not teach fast music.** Taught on
  stretches played up to 1.7 times as fast, the pulse net still named the
  fastest dances at half their speed, and more often the longer it was
  taught. It needs music that is fast as it was played.
- **Ask a net where, not how fast.** Where the pulse net has the beats
  and the first of each bar helps the tracker that hears a file whole.
  Counting at the level nearest the tempo the net names made it worse,
  and the beats to a bar its answers imply are right less often than the
  grid's own count.
- **Average the weights when the songs are few.** Taught on some eight
  hundred songs, the form net was best on the songs kept back after a few
  thousand steps, then learned the songs by heart: taught three times as
  long, or on three times the songs, it was no better on songs it had
  never heard. Checking and keeping its weights averaged over the steps
  before raised every score on those, where more weight decay and more
  forgetting did not.
- **Know a part again by its sound.** Numbers the form net was taught to
  make alike for parts of a kind told parts apart no better than the
  sound itself: how loud each band is against the others and which notes
  of the scale sound, each held against the song on the whole. And once
  a whole song is known, gathering its stretches into parts all at once
  tells far more of them rightly than taking them one by one as they come.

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
