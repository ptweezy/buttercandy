# Teaching buttercandy's nets

The app hears music with a few small nets. It only runs them: they are
taught here, with PyTorch, and what comes out is a file of weights that is
built into the app. Nothing in this folder is needed to build or run
buttercandy.

| Net | Runs in | Taught by | Weights |
| --- | --- | --- | --- |
| The mind: another song has begun, this one is ending, how far through it is, what it is about to do, who is playing | `src/audio/mind.rs` | `teach_mind.py` | `src/audio/mind.bin` |
| The drum net: a kick, a snare or a hi-hat was struck | `src/audio/drums.rs` | `teach_drums.py` (`teach_the_drums` in `src/audio/train.rs` teaches it on the made-up kits alone, with no Python) | `src/audio/drums.bin`; for microphones `src/audio/drums-mic.bin` and `src/audio/drums-rooms.bin` |
| The fingerprint: a handful of numbers that are alike anywhere in one song and unlike in another; the mind weighs them | `src/audio/net.rs` (run by `mind.rs`) | `teach_same.py` | `src/audio/same.bin` |
| The pulse: where in the beat and the bar the music is, and how fast it goes; the grid weighs its word on how fast the beat goes, where the beats fall and which of them begins the bar, and shows the net's own beat until it has hold of the music | `src/audio/net.rs` (run by `analysis.rs`) | `teach_pulse.py` | `src/audio/pulse.bin` |
| The pulse heard whole: where the beats and the bars fall and how fast the beat goes, from the nineteen seconds either side of each moment; a file's beats and bars are laid by its word, which counts for four times the other pulse net's, and at the tempo it names | `src/audio/net.rs` (run by `whole.rs`) | `teach_pulse.py --centered` | `src/audio/whole.bin` |
| The harmony: the notes sounding, the bass note, the chord and the key; the chords weigh its word | `src/audio/net.rs` (run by `analysis.rs`) | `teach_chords.py` | `src/audio/chords.bin` |
| Who is heard: whether somebody sings, and which of twenty instruments play; the ear readout shows the singing | `src/audio/who.rs` | `teach_who.py` | `src/audio/who.bin` |
| The form: where the song went over to another part, that it is about to, and which kind of part is playing (a verse, a chorus...); the song's form weighs its word | `src/audio/net.rs` (run by `analysis.rs`) | `teach_form.py` | `src/audio/form.bin` |
| The parts of a song heard whole: where it goes over to another part, and which kind of part each moment is in, from the nineteen seconds either side of it; a file's parts are told by it once it has been heard through | `src/audio/net.rs` (run by `parts.rs`) | `teach_parts.py` | `src/audio/parts.bin` |

The last seven are one make of net, a follower (`net.py`, `src/audio/net.rs`):
a stack of filters along time that answers at every look, from that look
and the seconds before it. The pulse heard whole and the parts net hear
as far after each look as before it (`centered`): they are run on music
heard ahead of its playing, and answer as many looks late.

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

2. **Songs are joined as sound.** One song in ten is kept back from the
   teaching ("Which songs teach", below). `joined.py` lists those songs,
   and `write_joined_looks` plays each into another in every way a song
   follows a song, through one analyzer that goes on listening, as it does
   in the app: the teaching is checked against these.

   ```bash
   python teach/joined.py --looks ~/buttercandy-teach/looks/music --lists <lists> --side check --out ~/buttercandy-teach/music-check.txt
   ```

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_LIST=~/buttercandy-teach/music-check.txt BUTTERCANDY_TO=~/buttercandy-teach/looks-streams/joined cargo test --release --locked write_joined_looks -- --ignored --nocapture
   ```

   The songs taught on are joined as sound too: `write_mixed_looks` writes
   three-minute streams of them following each other in ways picked at
   random, and the net is taught on these beside the songs laid end to end
   as looks.

   The songs of the Free Music Archive (see "Recordings marked by other
   nets") are taught on as well, laid out by artist as the collection is
   by album (`fma_artists.py`), and joined into streams the same way.

   ```bash
   python teach/fma_artists.py ~/buttercandy-teach
   python teach/joined.py --looks ~/buttercandy-teach/looks/fma-artists --lists <lists> --side teach --out ~/buttercandy-teach/fma-teach.txt
   python teach/joined.py --looks ~/buttercandy-teach/looks/music --lists <lists> --side teach --out ~/buttercandy-teach/music-teach.txt
   ```

   ```bash
   BUTTERCANDY_FROM=~/buttercandy-teach/links/fma-artists BUTTERCANDY_LIST=~/buttercandy-teach/fma-teach.txt BUTTERCANDY_TO=~/buttercandy-teach/looks-streams/fma BUTTERCANDY_STREAMS=1500 cargo test --release --locked write_mixed_looks -- --ignored --nocapture
   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_LIST=~/buttercandy-teach/music-teach.txt BUTTERCANDY_TO=~/buttercandy-teach/looks-streams/music BUTTERCANDY_STREAMS=1200 cargo test --release --locked write_mixed_looks -- --ignored --nocapture
   ```

3. **The script teaches on the looks** and writes the weights. As it goes
   it is checked on the kept-back songs joined as sound, and the net that
   tells those best is the one written. With it the script says how sure
   the app has to ask that net to be ("as the app would ask"). That is a
   first guess for `SURE` in `src/audio/mind.rs`: set it where the net,
   heard by the app (step 5), tells of no more songs where none is than
   the net before it did.

   ```bash
   python teach/teach_mind.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh ~/buttercandy-teach/looks/fma-artists --joined ~/buttercandy-teach/looks-streams/joined --mixed ~/buttercandy-teach/looks-streams/music ~/buttercandy-teach/looks-streams/fma --same src/audio/same.bin --steps 6000 --rooms 0.5 --narrow 0.1 --lists <lists> --out src/audio/mind.bin
   ```

4. **The app's net is held against the script's net.** `mind.rs` and
   `mind.py` are two tellings of one net. Write the check file whenever the
   weights change; a unit test fails if the two no longer answer alike.

   ```bash
   python teach/check_mind.py --mind src/audio/mind.bin --same src/audio/same.bin --looks ~/buttercandy-teach/looks/band/pop.looks --out src/audio/mind.check
   ```

   (`write_band_looks`, beside `write_looks`, writes the made-up songs that
   check file is cut from.)

5. **Measure on recordings that taught nothing.** `song_changes`
   (`src/audio/changes.rs`) hears marked recordings as the app would and
   says how many changes of song were told, how soon, and how many were
   told that were not there.

## Which songs teach

`held.py` says it of every song, for every net alike: it teaches, or it is
kept back to check a teaching by (and to choose the best net by), or to test
with, or it is for nothing. So a song that one net is checked by teaches no
other. (OpenMIC's ten-second clips have parts of their own, but none is taken
that is cut from a song on a list.) The teaching scripts ask it, and stop if
one of its lists is missing; `--lists` names the folder they are in:

| List | What it leaves out |
| --- | --- |
| `held.txt` | the songs of the private collection the nets are measured with, and every song with the title of one |
| `hold-out.tsv` | songs of the Free Music Archive whose license or credit is in doubt |
| `not-music.txt` | recordings of the private collection that are no music |
| `doubles.tsv` | recordings that are there under more than one name: either all teach, or none does |
| `e-gmd-v1.0.0.csv` | E-GMD's own list: its test recordings never teach |

An album, an artist of the archive or the tune of an old record goes to one
side whole. Slakh2100 keeps its own split, but for 319 pieces that are the
same song as another one, under another number and with other instruments
(`slakh-twins.tsv`): those are for nothing.

## Music heard through a room

Most of the time the app hears a capture: what the speakers play, or what a
microphone makes of it. The scripts whose nets hear live (`teach_pulse.py`,
`teach_chords.py`, `teach_who.py`, `teach_form.py`, `teach_same.py` and
`teach_mind.py`) can have their nets taught so (`rooms.py`):

- `--rooms 0.5` hears half the stretches through a room imitated on their
  looks, another one each time: a speaker's and a microphone's curve, echo,
  noise, and half the time a gain control.
- `--drawn <folder>` takes the looks of the same song heard through a room
  that the simulator drew for it (`write_looks` with
  `BUTTERCANDY_CAPTURE=draw`), where there are any. The folder must hold a
  file `CHECKED`, and each set in it the simulator's stamp.
- `--narrow 0.1` leaves nothing above 8 kHz in a tenth of all stretches, as a
  headset does while it is also the microphone.

The net is then chosen by the songs kept back as they are and through rooms,
both counting alike. Two nets must not learn to tell rooms apart where they
are to tell songs apart: the fingerprint hears all the songs of a step
through one room, and the mind's room stays for as long as its memory does.
Neither takes drawn rooms, of which each song has its own.

The nets in the app that hear live were taught with `--rooms 0.5 --narrow
0.1`, the two that hear a file whole on clean sound alone. Next to the nets
before them, taught on none, they gain where a microphone hears (a new song
is told far more often there, and singing is heard where there is none less
often), and hear clean sound about as well.

## How the follower nets are taught

Each is taught on the same `.looks` files as the mind, by a script that
writes the weights and, beside them, a check file (`same.check` and so
on): some looks of a made-up song and what the script's net answered at
each. `the_nets_answer_as_they_were_taught` in `src/audio/net.rs` holds the
app's net to it.

```bash
python teach/teach_same.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh ~/buttercandy-teach/looks/fma-artists --steps 16000 --rooms 0.5 --narrow 0.1 --lists <lists> --out src/audio/same.bin
python teach/truth.py ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/looks/slakh
python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --lists <lists> --out src/audio/pulse.bin
python teach/teach_chords.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh --shares 2 1 --lists <lists> --out src/audio/chords.bin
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
  python teach/teach_who.py --openmic ~/buttercandy-teach/openmic/openmic-2018 --clips ~/buttercandy-teach/looks/openmic --looks ~/buttercandy-teach/looks/slakh --songs ~/buttercandy-teach/looks/music --lists <lists> --out ~/buttercandy-teach/nets/who.bin
  ```

  No clip teaches that is cut from a song on the lists ("Which songs
  teach", above). With `--open`, only those do whose license allows
  commercial use and works made from them: 1,158 of 13,337, of some
  instruments fewer than thirty.

- **The form** is taught on real songs alone (the private collection,
  and songs of the Free Music Archive), whose parts another net marked
  (see "Recordings marked by other nets" below). It answers four
  things at every look: how long ago the song last went over to another
  part, in half seconds up to eight; how soon it will again; which of
  seven kinds of part is playing; and a few numbers that are pulled
  toward the same song's other parts of that kind and away from its parts
  of other kinds. A part is known by what came before it, so each stretch
  is ninety seconds long, and nothing is asked of its first thirty unless
  it begins where the song does (with a little silence before it, as the
  app hears a song begin).

  ```bash
  python teach/teach_form.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/fma --wide 128 --further --deep --semis --steps 12000 --check 500 --average 0.999 --rooms 0.5 --narrow 0.1 --lists <lists> --out ~/buttercandy-teach/nets/form.bin
  ```

- **The parts** are taught on the same marks as the form, by a net that
  hears a song whole: each filter is centered on its middle look, so the
  net hears nineteen seconds either side of each. It is asked whether the
  song goes over to another part at each look, as a bump that falls away
  a second or so either side of the change (so that a net a look or two
  out is not told it is wrong); which kind of part the look is in; and
  the same pulled numbers as the form. Every song has silence laid
  before and after it, which is what a beginning and an end sound like.

  ```bash
  python teach/teach_parts.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/fma --wide 128 --further --deep --semis --steps 16000 --check 500 --average 0.999 --lists <lists> --out ~/buttercandy-teach/nets/parts.bin
  python teach/small.py ~/buttercandy-teach/nets/parts.bin src/audio/parts.bin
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
python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh ~/buttercandy-teach/looks/e-gmd ~/buttercandy-teach/looks/fma ~/buttercandy-teach/looks/78s/dance --shares 2 1 0.5 3 1 --steps 60000 --wide 256 --deep --semis --early --paces 0.6 1.7 --threes 4 --check 5000 --rate 1.5e-3 --rooms 0.5 --narrow 0.1 --lists <lists> --out ~/buttercandy-teach/nets/pulse.bin
python teach/teach_pulse.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh ~/buttercandy-teach/looks/e-gmd ~/buttercandy-teach/looks/fma ~/buttercandy-teach/looks/78s/dance ~/buttercandy-teach/looks/aam --shares 2 1 0.5 3 1 1 --centered --further --deep --steps 40000 --wide 320 --semis --early --paces 0.6 1.7 --threes 4 --check 2500 --rate 1.5e-3 --lists <lists> --out ~/buttercandy-teach/nets/whole.bin
python teach/teach_chords.py --looks ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/slakh ~/buttercandy-teach/looks/fma --shares 2 1 3 --steps 70000 --wide 256 --deep --semis --check 5000 --rate 1.5e-3 --rooms 0.5 --narrow 0.1 --lists <lists> --out ~/buttercandy-teach/nets/chords.bin
python teach/teach_who.py --openmic ~/buttercandy-teach/openmic/openmic-2018 --clips ~/buttercandy-teach/looks/openmic --looks ~/buttercandy-teach/looks/slakh --songs ~/buttercandy-teach/looks/music ~/buttercandy-teach/looks/fma --steps 60000 --wide 192 --deep --semis --check 3000 --rate 1.5e-3 --rooms 0.5 --narrow 0.1 --lists <lists> --out ~/buttercandy-teach/nets/who.bin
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

The songs of the Free Music Archive named in `THIRD-PARTY.md` (each one
listed in `fma-songs.tsv`) are written out, marked and given their marks
the same way, from `~/buttercandy-teach/fma/audio` into `sound/fma`,
`marks/*/fma` and `looks/fma`, and taught on beside the private
collection. So are the old records of dance music named there, from
`~/buttercandy-teach/78s/audio` into `sound/78s/dance`, `marks/*/78s` and
`looks/78s/dance`, for the pulse.

AAM's pieces (named there too) need no marking net: their makers wrote
down every beat, with its place in the bar and its chord, and the key of
each part. Their mixes are written out as looks, from
`~/buttercandy-teach/aam/mixes` into `looks/aam` (`write_looks`, as
above), and `aam.py` writes the beats and bars, and each look's chord
and key, beside them from those notes; the pulse that hears a file whole
is taught on them.

```bash
python teach/aam.py ~/buttercandy-teach/aam/annotations ~/buttercandy-teach/looks/aam
```

Where the harmony is going is weighed by two tables rather than a net:
how likely the chord is to change on the coming beat, and which chord is
likely to come next in the key. `pull_tables.py` counts them from BTC's
chords and Beat This!'s beats of the Free Music Archive's songs and the
private collection's (less those held back) and writes
`src/audio/pull_tables.rs`; it says at its top how a change is counted. The
songs that must not teach are named in a list (`--hold-out`), without which
it does not run.

```bash
python teach/pull_tables.py --teach ~/buttercandy-teach --hold-out hold-out.tsv
```

The key is followed by four more: how much of the time each chord sounds in a
key, in songs as they are, which borrow a chord from outside it now and then,
and in songs that keep to the scale; which other key the parts of a song lean to
while it stays in its own; and which it goes to when it does change.
`key_tables.py` counts them from the same chords, from the parts All-In-One
marked in the same songs, and from the chords and keys AAM's makers wrote down
(their songs whose number ends in 0 are kept back, to measure by), and writes
`src/audio/key_tables.rs`.

```bash
python teach/key_tables.py --teach ~/buttercandy-teach --hold-out hold-out.tsv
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

   StemGMD is the same drumming as E-GMD's, played through ten acoustic
   kits and kept as stems. `stemgmd_pull.py` reads its archive once, as it
   comes down, sums each take's stems into one mixture and keeps the MIDI
   beside them. `stemgmd_band.py` lays every sixth of the mixtures under the
   rest of a Slakh2100 piece of the same split, the drums 2 to 12 dB under
   the rest. StemGMD's test takes teach nothing.

   ```bash
   python teach/stemgmd_pull.py --to ~/buttercandy-teach/stemgmd
   python teach/stemgmd_band.py --stemgmd ~/buttercandy-teach/stemgmd --slakh ~/buttercandy-teach/slakh/slakh2100_flac_redux --to ~/buttercandy-teach/stemgmd-band
   BUTTERCANDY_FROM=~/buttercandy-teach/stemgmd/mix BUTTERCANDY_TO=~/buttercandy-teach/frames/stemgmd cargo test --release --locked write_drum_frames -- --ignored --nocapture
   BUTTERCANDY_FROM=~/buttercandy-teach/stemgmd-band/mix BUTTERCANDY_TO=~/buttercandy-teach/frames/stemgmd-band cargo test --release --locked write_drum_frames -- --ignored --nocapture
   ```

3. **The script teaches on all of them** and writes the weights: the
   made-up pieces counted twice, every third StemGMD mixture alone, and the
   ones under a band. After each round it is checked on the pieces kept
   back of each kind, and the best round's net is the one written, judged
   as the app takes the net (`--choose app`: a snare as sure as 0.4, a
   hi-hat as 0.5).

   ```bash
   python teach/teach_drums.py --made-up ~/buttercandy-teach/frames/kit --made-up-times 2 --egmd ~/buttercandy-teach/e-gmd/e-gmd-v1.0.0 ~/buttercandy-teach/frames/e-gmd --slakh ~/buttercandy-teach/slakh/slakh2100_flac_redux ~/buttercandy-teach/frames/slakh --stemgmd ~/buttercandy-teach/stemgmd ~/buttercandy-teach/frames/stemgmd --stemgmd-every 3 --stemgmd-band ~/buttercandy-teach/stemgmd ~/buttercandy-teach/frames/stemgmd-band --choose app --seed 3 --out src/audio/drums.bin
   ```

   The net in `drums.bin` is the third of three taught this way, one for
   each seed. On the recordings of step 4 the three are within about a
   point of each other. The other two each broke one unit test that leans
   on the drums: one heard a plucked bass as a kick, the other heard hats
   that are not high onsets. So the tests had a hand in which net was
   kept.

4. **Measure on recordings that taught nothing.** `real_drums` scores the
   net on kits recorded and marked by hand, alone and under a whole band;
   `real_beats` and `scoreboard` say whether the beat still holds, since
   the grid leans on the drums it is told of.

### What is no drum

Every set above has drums in it, and a net that has heard nothing else
takes a plucked string or a spoken word for a snare or a hat, some fifty
times a minute. `without_drums.py` writes 14 hours of music without drums
and of people talking; `--without` teaches on them as well, and says after
every round how many drums a minute it makes up in those kept back.

```bash
python teach/without_drums.py --teach ~/buttercandy-teach --to ~/buttercandy-teach/without-drums
```

```bash
BUTTERCANDY_FROM=~/buttercandy-teach/without-drums BUTTERCANDY_TO=~/buttercandy-teach/frames/without-drums cargo test --release --locked write_drum_frames -- --ignored --nocapture
```

The rest is as in step 3, with
`--without ~/buttercandy-teach/frames/without-drums --without-times 2 --narrow 0.1 --choose all`
in the place of `--choose app`. A net taught so hears the drums as well as
the one in `drums.bin` and makes up next to none, so less can be asked of
it: its faint words over a few looks are put together (`Tally` in
`src/audio/drums.rs`), and the kicks' as well, with their own detector for
a second witness (wherever that hears them it is left to itself, as
today). `BUTTERCANDY_NET_FILE` names the net and
`BUTTERCANDY_DRUMS=gathered-anew` has it heard like that;
`BUTTERCANDY_DRUMS=gathered` alone does the same with the net in
`drums.bin`, by a rule of its own.

### Through a loudspeaker and a room

Music mostly reaches the app through a loudspeaker, a room and a
microphone, which take the low end from the kicks and the top from the hats
and blur what is left. The net in `drums.bin` was never taught that. It can
be:

- `--rooms` hears a share of the looks through a speaker, a room and a
  microphone imitated on the looks themselves (`drum_rooms.py`), others in
  every round, `--small` of them through a speaker as small as a laptop's,
  and `--narrow` a share of all looks with nothing above 8 kHz.
  `--kept-rooms` checks every round on pieces heard that way too.
- `--heard` takes a share of those (`--heard-share`) from the same pieces
  as the simulator (`src/audio/capture.rs`) played them, each through a
  room drawn for it: a net taught on imitated rooms alone does some ten
  points better in those than in the simulator's. `BUTTERCANDY_LIST` names
  the pieces, each with the rate it was heard at before, so that the marks
  fit both; the rooms drawn have nothing in common with the conditions the
  measures hear.

  ```bash
  BUTTERCANDY_CAPTURE=draw BUTTERCANDY_FROM=~/buttercandy-teach/slakh/slakh2100_flac_redux BUTTERCANDY_LIST=slakh.list BUTTERCANDY_TO=~/buttercandy-teach/frames-heard/slakh cargo test --release --locked write_drum_frames -- --ignored --nocapture
  ```

- Every third of those pieces, and every second of those without drums
  (which go to `no-drums`), was heard with `BUTTERCANDY_CAPTURE=draw-loud`
  instead: the same room, its microphone driven to its limit. The clicks of
  what it cuts off are like drums in every band, and a net that has hardly
  met them hears drums in a loud crowd.

```bash
python teach/teach_drums.py ... --choose app --rooms 0.9 --heard ~/buttercandy-teach/frames-heard --heard-share 0.5 --small 0.3 --narrow 0.1 --without ~/buttercandy-teach/frames/without-drums --without-times 2 --kept-rooms ~/buttercandy-teach/frames-heard-kept --seed 2 --out ~/buttercandy-teach/nets/drums-rooms.bin
```

In a room the net no longer says to the look when a drum was struck: it
says a little of several, so its word is gathered too.

Such a net is for microphones alone: where the sound is clean, one that was
not taught in rooms hears electronic music better. Through a microphone
both are asked, and the mean of their words is taken: they seldom make up
the same drum. `BUTTERCANDY_ROOM_NET` names the one to hear with beside the
other whenever a microphone listens (`Analysis::heard_by`), or both of them
with a comma between, where clean sound is to keep the net it has.
`real_drums` with `BUTTERCANDY_CAPTURE=living` (or any other condition) says
how much of the drums is heard, and `hits_without_drums` what is told of
them where there are none.

The app has both, for microphones alone: `drums-mic.bin` is the last of
three taught as under "What is no drum", one for each seed, and
`drums-rooms.bin` the second of three taught as here. Clean sound keeps
`drums.bin`. On the half of the recordings that nothing was chosen on, the
first of these hears the drums better there too, but finds fewer of the
snares under a whole band (F 67.7 for 70.3). `BUTTERCANDY_ROOM_NET=` with
nothing after it has a microphone heard as clean sound is.

## How the hold of the beat is fitted

The beat grid says how likely its count is to be in step with the music
(`Grid::hold`), however plain the beat is just then. That takes no net,
only some thirty numbers in `src/audio/grid.rs` (`BELIEF`): how often a
count is lost and found, and what each thing a look says for or against it
is worth. `hold.py` fits them to songs whose beats are known. The grid goes
by it where it carries the bars to twice or half the tempo; the presets are
not given it yet (`HOLD_KNOWN`).

1. **The grid writes out what every look said of its count**, and whether
   the count was right there. `songs.tsv` in a folder of its own names the
   songs, one to a line: the set it is of, the sound file, and the file of
   its beats (a time first on each line, as `mark_beats.py` writes them),
   with tabs between. They should be songs the pulse net was not taught
   on: its word on those it was is better than it is on music it meets.

   ```bash
   BUTTERCANDY_LESSONS=~/buttercandy-teach/hold cargo test --release --locked audio::trials::grid::hold_lessons -- --exact --ignored --nocapture
   ```

2. **The script fits the numbers** and prints them as `grid.rs` has them.
   It first fits each half of the songs and judges it on the other.

   ```bash
   python teach/hold.py ~/buttercandy-teach/hold/looks.tsv --was src/audio/grid.rs --out ~/buttercandy-teach/hold/belief.txt
   ```

3. **Measure on recordings that taught nothing.** `grid_holds` says how
   often the count is let go of while it is right, and gone by while it is
   wrong. With `BUTTERCANDY_BELIEF` naming the file written, it can be run
   before the numbers are built in.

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
  and bars fall by the tempos and time signatures its parts were played by
  (the piece's own file has others in 11 of 1,710), which notes sound, the
  triad that best fits each beat's notes, and the key whose scale best fits
  the whole piece's.
- **Real instruments and a voice.** OpenMIC-2018's clips of real
  recordings are marked by people for a few instruments each
  (`openmic.py`). Every clip is under its own license, and clips of every
  license are taught on, nine in ten of which rule out commercial use,
  altered versions, or both; the quarter of the set that its makers keep
  for testing is only measured on. `openmic-clips.tsv` names every clip
  used, and `openmic.py` run by itself writes it anew.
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
- **Choose how sure in the app.** Taught with the songs of the Free Music
  Archive, the mind asked to be 0.88 sure; heard by the app at that, it
  told of a song where none is twice as often as the net before it. What
  the script checks on is looks; the app hears sound. Set the sureness
  where the app, on marked recordings, tells as few songs where none is
  as before: at 0.96 this net then told more of every kind of change.
- **More songs would not help yet.** The net tells no more of the changes
  between songs it was taught on than between songs kept back from it. It
  is short of something to go by, not of songs.
- **Count a hop as the analyzer does.** At 44.1 kHz a hop is 220.5 samples,
  which the analyzer takes as 221 and Python's `round` as 220. With the
  marks half a sample a hop adrift, the drum net learned nothing from the
  whole of Slakh.
- **Drums alone do not teach drums under a band.** StemGMD's mixtures, as
  they are, taught the drum net kits played alone better, hi-hats most,
  and drums under a whole band no better. Other takes of it laid under
  the rest of a Slakh piece did, for every seed taught. A net twice as wide
  learned nothing more.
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
- **A net may grow sparing with what it tells.** Taught on more songs
  taken apart, the who net told singing from none better, but was over
  half sure of it in less of what is sung (81% against 95%). A lean added
  to its answer for the voice (`VOICE_LEAN` in `src/audio/who.rs`),
  chosen on half the RWC songs to show as little singing where nobody
  sings as before, showed more of the singing on the other half.
- **Eight bits a weight is enough.** Rounding a net's weights to 255
  levels, each filter output by its own scale, changed none of its scores.
- **A stretch played faster does not teach fast music.** Taught on
  stretches played up to 1.7 times as fast, the pulse net still named the
  fastest dances at half their speed, and more often the longer it was
  taught. It needs music that is fast as it was played.
- **Ask a net that hears only the past where, not how fast.** Where the
  pulse net has the beats and the first of each bar helps the tracker
  that hears a file whole. Counting at the level nearest the tempo it
  names made that tracker worse, and the beats to a bar its answers imply
  are right less often than the grid's own count. A net that hears as far
  after each moment as before it names the tempo right more often than
  the song's own signs do: counting at its level, and its word weighed
  four times as much, laid more beats and bars right.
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
- **Lay the silence the net was taught with.** The parts net was taught
  with twenty seconds of silence before every song. Heard without it, as
  the app first did, it named the kind of part rightly three or four
  points less often.
- **The whole song did not tell the kind of part better.** Most of the
  parts net's wrong kinds are verses taken for choruses, above all the
  verse that leads up to one. Giving every stretch of one part the same
  kind, or leaning toward the kinds a song has most of, made it worse;
  how loud a stretch is against the whole song tells a chorus from a
  verse, but added little to what the net says already.
- **Lean to a verse.** What did help: wherever the parts net is torn
  between a verse and a chorus, holding the verse a little likelier than
  it says (`LEAN` in `parts.rs`). The kind was then right three or four
  points more often, on both halves of the RWC songs.
- **Other people's songs help the form a little.** Taught on 3,850 songs
  of the Free Music Archive besides the private collection, the parts net
  told the changes of part and the kind of part about a point more often
  on the RWC songs, and the form net named the kind of part three points
  more often as the music plays.
- **Drums played fast do not teach fast music.** Taught on E-GMD's
  drummers as well, with every performance of 150 beats a minute or more
  played through ten kits (`egmd_pulse.py`), the pulse net still named
  the fastest dances at half their speed.
- **Song starts did not teach the beat sooner.** With a quarter of its
  stretches begun where a piece does (`--starts`: after nothing, after a
  silence, or after the end of another piece), the pulse net counted
  hardly more of the beats in a song's first ten seconds, and named two
  of the band's songs at a wrong tempo, where the same recipe without
  them did not.

## What teaches, and what only measures

- **Taught on:** a private collection of songs, which stays where it is:
  only the weights learned from it are here. Sets under licenses that
  allow it are named in `THIRD-PARTY.md`.
- **Only measured on:** the recordings named in `THIRD-PARTY.md` under
  "measured against". Nothing is taught on them, and the scripts here
  never read them.

## What you need

Python 3.11 or newer with `torch` and `numpy`; a GPU makes it minutes
rather than hours. `stemgmd_band.py` also needs `soundfile` and `scipy`.
