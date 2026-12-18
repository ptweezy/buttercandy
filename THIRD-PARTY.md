# Third-party material

buttercandy is Copyright (C) 2026 Parker Loflin and licensed under the GNU
Affero General Public License, version 3 (see [LICENSE](LICENSE)). It also
contains a few short pieces adapted from other people's published work,
follows some published methods, and is built on libraries with licenses of
their own.

## Adapted code

- **Hash functions** (`hash21`, `hash22` in
  `src/gfx/shaders/preset_header.wgsl`, and the hashes in `post.wgsl` and
  `presets/gumdrop.wgsl`) are adapted from "Hash without Sine" by David
  Hoskins, <https://www.shadertoy.com/view/4djSRW>. Copyright (c) 2014 David
  Hoskins. MIT License (below).
- **Whole-number hash** (`ih` in `src/gfx/shaders/presets/sugarplum.wgsl`,
  repeated in `src/gfx/sugarplum.rs`) is the PCG output permutation used as
  a hash, as in "Hash Functions for GPU Rendering" by Mark Jarzynski and Marc
  Olano, Journal of Computer Graphics Techniques 9(3), 2020, with the
  constants of the PCG random number generators,
  <https://www.pcg-random.org>. Copyright 2014-2019 Melissa O'Neill and the
  PCG Project contributors, who offer it under the Apache License 2.0 or the
  MIT License (below).
- **Five-pointed star distance** (`sd_star5` in
  `src/gfx/shaders/presets/sprinkles.wgsl`) is adapted from the 2D distance
  functions by Inigo Quilez,
  <https://iquilezles.org/articles/distfunctions2d/>. Copyright (c) Inigo
  Quilez. MIT License (below).
- **Tone mapping** (`aces` in `src/gfx/shaders/post.wgsl`) is the ACES filmic
  curve fit by Krzysztof Narkowicz,
  <https://knarkowicz.wordpress.com/2016/01/06/aces-filmic-tone-mapping-curve/>,
  which its author offers under public domain CC0 or the MIT License.

### MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Methods

The fractal and Liquidic presets, Marcus's Duel and the analyzer copy no
one's code, but they rest on methods that other people worked out and
published:

- **Deep zooms of the Mandelbrot set** (`src/gfx/jawbreaker.rs` and
  `src/gfx/shaders/presets/jawbreaker.wgsl`). Iterating each pixel's
  difference from one reference orbit, and skipping the first steps with a
  series, are from K. I. Martin, "Superfractalthing Maths" (2013). Starting
  the reference orbit again when a pixel comes nearer to zero than to it
  ("rebasing") is from Zhuoran, "Another solution to perturbation glitches"
  (2021),
  <https://fractalforums.org/fractal-mathematics-and-new-theories/28/another-solution-to-perturbation-glitches/4360>.
- **Finding miniature copies of the set** (`src/gfx/jawbreaker.rs`). The
  period of a box of the plane is found as in the mandelbrot-numerics library
  by C. Heiland-Allen, <https://code.mathr.co.uk/mandelbrot-numerics>. The
  estimate of a copy's size is the one explained by E. Demidov,
  <https://ibiblio.org/e-notes/MSet/windows.htm>, as set out by R. P. Munafo
  in Mu-Ency, <https://www.mrob.com/pub/muency/stabilitywindow.html>.
- **The hall of pearls** (`src/gfx/shaders/presets/gingerbread.wgsl`) uses
  the fold-and-invert rule of the Mandelbox, by T. Lowe (2010), in the form
  known as pseudo-Kleinian, which came out of work by Theli-at and Knighty on
  Fractal Forums (2011).
- **The packing of balls** (`src/gfx/shaders/presets/gumball.wgsl`) is built
  on the chain of circles in H. S. M. Coxeter, "Loxodromic sequences of
  tangent spheres", Aequationes Mathematicae 1 (1968), 104-121, and steps
  from ball to ball by the complex Descartes theorem of J. C. Lagarias,
  C. L. Mallows and A. R. Wilks, "Beyond the Descartes circle theorem",
  American Mathematical Monthly 109 (2002), 338-361.
- **The swirl of sugar** (`src/gfx/lollipop.rs` and
  `src/gfx/shaders/presets/lollipop.wgsl`) is a Julia set seen from a fixed
  point of its map. The fall wraps exactly because of the coordinate in which
  a map is a pure scaling round a fixed point, from G. Koenigs, "Recherches
  sur les intégrales de certaines équations fonctionnelles", Annales
  scientifiques de l'École Normale Supérieure (3) 1 (1884), supplément, 3-41,
  and its inverse being defined on the whole plane, from H. Poincaré, "Sur une
  classe nouvelle de transcendantes uniformes", Journal de Mathématiques
  Pures et Appliquées (4) 6 (1890), 313-365. The smooth count of steps is the
  potential of A. Douady and J. H. Hubbard, "Étude dynamique des polynômes
  complexes", Publications Mathématiques d'Orsay (1984-1985). The distance
  estimate it is shaded by is set out for Julia sets in J. Milnor, "Dynamics
  in One Complex Variable", third edition (2006), appendix H; R. P. Munafo's
  Mu-Ency, <https://mrob.com/pub/muency/distanceestimator.html>, credits it
  to W. Thurston.
- **The striped sweets** (`src/gfx/humbug.rs` and
  `src/gfx/shaders/presets/humbug.wgsl`) are the basins of Newton's method in
  the complex plane, the problem set by A. Cayley, "The Newton-Fourier
  imaginary problem", American Journal of Mathematics 2 (1879), 97. Giving
  each root a weight is Newton's method at a multiple root, from E. Schröder,
  "Ueber unendlich viele Algorithmen zur Auflösung der Gleichungen",
  Mathematische Annalen 2 (1870), 317-365. The endless fall rests on the same
  coordinates as Lollipop's, from Koenigs and Poincaré, here round the point
  at infinity.
- **The crystals** (`src/gfx/shaders/presets/rock-candy.wgsl`) are a
  kaleidoscopic iterated function system: the rule of folding space across
  planes, turning it and scaling it that Knighty set out in "Kaleidoscopic
  (escape time) IFS" on Fractal Forums (2010). They are drawn by sphere
  tracing, from J. C. Hart, "Sphere tracing: a geometric method for the
  antialiased ray tracing of implicit surfaces", The Visual Computer 12
  (1996), 527-545, with the longer steps of B. Keinert, H. Schäfer,
  J. Korndörfer, U. Ganse and M. Stamminger, "Enhanced Sphere Tracing",
  Smart Tools and Apps for Graphics (2014). How much light a facet mirrors
  is the approximation of C. Schlick, "An Inexpensive BRDF Model for
  Physically-based Rendering", Computer Graphics Forum 13 (1994), 233-246.
- **The strings of pearls** (`src/gfx/pearl.rs` and
  `src/gfx/shaders/presets/pearl.wgsl`) are the limit set of a Kleinian
  group with two generators in the Maskit slice, as set out in D. Mumford,
  C. Series and D. Wright, "Indra's Pearls: The Vision of Felix Klein",
  Cambridge University Press (2002). That a point of such a group can be
  settled by folding it with the two generators until it leaves the strip
  between the two lines is from J. Leys, "A fast algorithm for limit sets
  of Kleinian groups with the Maskit parametrisation" (2017),
  <http://www.josleys.com/articles/Kleinian%20escape-time_3.pdf>; the fold
  used here is a different one, which reduces the point to the group's
  Ford domain a whole power of a generator at a step. The edge of the
  slice, along which the group's parameter moves, was found from the cusps
  where a word of the group turns parabolic, after L. Keen and C. Series,
  "Pleating coordinates for the Teichmüller space of a punctured torus",
  Bulletin of the American Mathematical Society 26 (1992), 141-146.
- **The oil and water** (`src/gfx/shaders/presets/light-show.wgsl`) are kept
  round by blurring each body of oil a little and sharpening it again every
  frame, which moves an edge by its curvature: threshold dynamics, from
  B. Merriman, J. K. Bence and S. J. Osher, "Diffusion generated motion by
  mean curvature", in J. E. Taylor (ed.), Computational Crystal Growers
  Workshop, Selected Lectures in Mathematics, American Mathematical Society
  (1992), 73-83. The sharpening is the reaction of the equation of S. M. Allen
  and J. W. Cahn, "A microscopic theory for antiphase boundary motion and its
  application to antiphase domain coarsening", Acta Metallurgica 27 (1979),
  1085-1095, solved exactly over each frame so that the oil behaves the same
  at any frame rate.
- **The vortex rings** (`src/gfx/shaders/presets/ink-drop.wgsl`) leapfrog
  through each other, the motion of two rings on one axis that H. Helmholtz
  described in "Über Integrale der hydrodynamischen Gleichungen, welche den
  Wirbelbewegungen entsprechen", Journal für die reine und angewandte
  Mathematik 55 (1858), 25-55. They are drawn flat, as pairs of vortices
  with a common axis, whose motion A. E. H. Love worked out in "On the
  motion of paired vortices with a common axis", Proceedings of the London
  Mathematical Society 25 (1893), 185-194.
- **The pendulum drawing** (`src/gfx/shaders/presets/watercolor.wgsl`) is a
  harmonograph: each brush is moved by damped swings at right angles, which
  draw the curves N. Bowditch worked out for a pendulum hung from two
  points, "On the motion of a pendulum suspended from two points", Memoirs
  of the American Academy of Arts and Sciences 3 (1815), 413-436, and that
  J. A. Lissajous showed with light and tuning forks, "Mémoire sur l'étude
  optique des mouvements vibratoires", Annales de chimie et de physique (3)
  51 (1857), 147-231. The tune's ratios are those of five-limit just
  intonation.
- **The watercolor** (`src/gfx/shaders/presets/watercolor.wgsl`) combines
  several papers. Its standing water is a thin film after Z. Herson,
  A. Paris and É. Michel, "Dripping Thin Films for Real-time Digital
  Painting", Computer Graphics Forum 45(2) (2026), DOI 10.1111/cgf.70416:
  it flows as the cube of its depth, leveled by its weight, smoothed by
  surface tension and drawn down the board, so it beads and drips. Its
  layers (pigment carried in the water, pigment settled on the paper,
  water held in the paper, flow kept to the wet patch), its granulation
  and its blooms follow C. J. Curtis, S. E. Anderson, J. E. Seims,
  K. W. Fleischer and D. H. Salesin, "Computer-generated watercolor",
  Proceedings of SIGGRAPH 97 (1997), 421-430, as does mixing its colors by
  the model of P. Kubelka and F. Munk, "Ein Beitrag zur Optik der
  Farbanstriche", Zeitschrift für technische Physik 12 (1931), 593-601.
  The water in the paper creeps along its fibers as in N. S.-H. Chu and
  C.-L. Tai, "MoXi: real-time ink dispersion in absorbent paper", ACM
  Transactions on Graphics 24(3) (2005), DOI 10.1145/1073204.1073221. Its
  dark rim is the capillary flow behind coffee stains found by
  R. D. Deegan, O. Bakajin, T. F. Dupont, G. Huber, S. R. Nagel and
  T. A. Witten, "Capillary flow as the cause of ring stains from dried
  liquid drops", Nature 389 (1997), 827-829.
- **The fighters** of Marcus's Duel (`src/gfx/figure.rs` and
  `src/gfx/duel.rs`) pass from one move into the next by carrying over what
  was left of the last motion and letting it die away, the idea of D. Bollo,
  "Inertialization: high-performance animation transitions in Gears of War",
  Game Developers Conference (2018).
- **Telling the bass from the tune and the kick** (`src/audio/analysis.rs`).
  A bass note's overtones are found with a harmonic sieve, after
  H. Duifhuis, L. F. Willems and R. J. Sluyter, "Measurement of pitch in
  speech: an implementation of Goldstein's theory of pitch perception",
  Journal of the Acoustical Society of America 71 (1982), 1568-1580. How much
  of an overtone the bass may claim is bounded by its neighbors, after the
  spectral smoothness of A. P. Klapuri, "Multiple fundamental frequency
  estimation based on harmonicity and spectral smoothness", IEEE
  Transactions on Speech and Audio Processing 11 (2003), 804-816.
- **Hearing the notes of the tune** (`src/audio/analysis.rs`). A note is
  heard as partials arriving: each peak of the spectrum is measured, on a
  logarithmic scale, against all the sound that stood within a vibrato's
  reach of it a moment before, so that a note that wavers brings nothing
  new. This is the maximum filter of S. Böck and G. Widmer, "Maximum filter
  vibrato suppression for onset detection", Proceedings of the 16th
  International Conference on Digital Audio Effects (DAFx-13), Maynooth
  (2013), taken partial by partial rather than band by band.
- **Hearing the snare and the hi-hats** (`src/audio/drums.rs`). A small
  net, written here, says from the last twentieth of a second of the sound
  which drum was struck. It was taught by `teach/teach_drums.py` on drums
  and music that this project makes up (`src/audio/kit.rs`) and on the
  sets named under "What the nets were taught on", with the AdamW rule on
  the one-cycle schedule (both cited for the mind, below).
  `teach_the_drums` in `src/audio/train.rs` teaches it on the made-up
  drums alone, with the Adam rule of D. P. Kingma and J. Ba, "Adam: a
  method for stochastic optimization", International Conference on
  Learning Representations (2015).
- **Weighing up the song** (`src/audio/mind.rs`). A second small net,
  written here and taught by the scripts in `teach/`, is shown the last
  second of the music twice a second and says whether another song has
  begun, whether this one is ending, how far through it is, whether it is
  about to lift, and which kinds of instrument are playing. What it keeps
  from one second to the next is held in a gated recurrent unit, after
  K. Cho, B. van Merriënboer, C. Gulcehre, D. Bahdanau, F. Bougares,
  H. Schwenk and Y. Bengio, "Learning phrase representations using RNN
  encoder-decoder for statistical machine translation", Proceedings of the
  Conference on Empirical Methods in Natural Language Processing (2014),
  1724-1734. It was taught with batch normalization (S. Ioffe and
  C. Szegedy, "Batch normalization: accelerating deep network training by
  reducing internal covariate shift", Proceedings of the 32nd
  International Conference on Machine Learning (2015), 448-456), which is
  folded into the weights; dropout (N. Srivastava, G. Hinton,
  A. Krizhevsky, I. Sutskever and R. Salakhutdinov, "Dropout: a simple way
  to prevent neural networks from overfitting", Journal of Machine Learning
  Research 15 (2014), 1929-1958); and the AdamW rule (I. Loshchilov and
  F. Hutter, "Decoupled weight decay regularization", International
  Conference on Learning Representations (2019)) on the one-cycle schedule
  of L. N. Smith and N. Topin, "Super-convergence: very fast training of
  neural networks using large learning rates", Artificial Intelligence and
  Machine Learning for Multi-Domain Operations Applications, SPIE 11006
  (2019). The teaching runs on PyTorch, which is not part of buttercandy.
- **The test band** (`src/audio/band.rs`), which the analyzer is scored
  against, plucks its strings as in K. Karplus and A. Strong, "Digital
  synthesis of plucked-string and drum timbres", Computer Music Journal 7
  (1983), no. 2, 43-55.

## What the nets were taught on

Only a net's weights are in this repository and in buttercandy: none of
the music it was taught on is.

- **The drum net** (`src/audio/drums.bin`) was taught on drums and music
  that this project makes up; on **E-GMD**, the Expanded Groove MIDI
  Dataset: L. Callender, C. Hawthorne and J. Engel, "Improving perceptual
  quality of drum transcription with the Expanded Groove MIDI Dataset",
  arXiv:2004.00188 (2020), <https://zenodo.org/records/4300943>, used
  under the Creative Commons Attribution 4.0 International License
  (<https://creativecommons.org/licenses/by/4.0/>); on **StemGMD**: A. I.
  Mezza, R. Giampiccolo, A. Bernardini and A. Sarti, "StemGMD: A
  Large-Scale Audio Dataset of Isolated Drum Stems for Deep Drums
  Demixing", Zenodo (2023), in two parts, doi:10.5281/zenodo.7860223 and
  doi:10.5281/zenodo.7882857, used under that license: the drumming of
  the Groove MIDI Dataset (J. Gillick, A. Roberts, J. Engel, D. Eck and
  D. Bamman, "Learning to groove with inverse sequence transformations",
  International Conference on Machine Learning (ICML) (2019),
  <https://magenta.tensorflow.org/datasets/groove>, also under that
  license) played through ten acoustic kits, heard here alone and under
  the rest of Slakh2100's pieces; and on Slakh2100 (below), for drums as
  they are heard under a whole band.
- **The two drum nets for microphones** (`src/audio/drums-mic.bin`, and
  `src/audio/drums-rooms.bin`, which heard its lessons through
  loudspeakers and rooms made in code) were taught on the same, and on
  music and talk with no drums in them, so as to take neither for a drum:
  pieces of Slakh2100 (below) without their drums; **GuitarSet**: Q. Xi,
  R. Bittner, J. Pauwels, X. Ye and J. P. Bello, "GuitarSet: a dataset
  for guitar transcription", Proceedings of the 19th International
  Society for Music Information Retrieval Conference (ISMIR), Paris
  (2018), 453-460, doi:10.5281/zenodo.3371780; **VocalSet**: J. Wilkins,
  P. Seetharaman, A. Wahl and B. Pardo, "VocalSet: a singing voice
  dataset", in the same proceedings, 468-474, doi:10.5281/zenodo.1442513;
  and the readers of `dev-clean` in **LibriSpeech**: V. Panayotov, G.
  Chen, D. Povey and S. Khudanpur, "Librispeech: an ASR corpus based on
  public domain audio books", IEEE International Conference on Acoustics,
  Speech and Signal Processing (ICASSP), Brisbane (2015), 5206-5210
  (<https://www.openslr.org/12>). These three are used under the Creative
  Commons Attribution 4.0 International License
  (<https://creativecommons.org/licenses/by/4.0/>). The string quartets
  and the piano they were taught on were recorded for **Musopen**
  (<https://musopen.org>), which gave them to the public domain.
- **The mind** (`src/audio/mind.bin`) was taught on the owner's own
  collection of music and on songs of the Free Music Archive (below),
  played one song after another in every way a song follows a song, and
  on **Slakh2100**: E. Manilow, G. Wichern, P. Seetharaman and J. Le
  Roux, "Cutting music source separation some Slakh: a dataset to study
  the impact of training data quality and quantity", IEEE Workshop on
  Applications of Signal Processing to Audio and Acoustics (WASPAA), New
  Paltz (2019), <https://zenodo.org/records/4599666>, used under the
  Creative Commons Attribution 4.0 International License
  (<https://creativecommons.org/licenses/by/4.0/>). Slakh2100 renders
  pieces of the Lakh MIDI Dataset (C. Raffel, "Learning-based methods for
  comparing sequences, with applications to audio-to-MIDI alignment and
  matching", PhD thesis, Columbia University (2016),
  <https://colinraffel.com/projects/lmd/>), also under that license, and
  says of every piece which instruments play when: that is where the mind
  learned who is playing.
- **The fingerprint** (`src/audio/same.bin`), which the mind tells one
  song from another by, was taught on the same: the owner's own
  collection, songs of the Free Music Archive and Slakh2100.
- **The pulse** (`src/audio/pulse.bin`, and `src/audio/whole.bin`, which
  hears a file whole) and **the harmony** (`src/audio/chords.bin`) were
  taught on Slakh2100, where each piece's beats and bars, the notes that
  sound, its chords and its key are read from the piece's MIDI, which
  Slakh2100 keeps beside the sound; and on the owner's own collection and
  songs of the Free Music Archive (below), as two other nets marked them.
  The pulse was also taught on E-GMD's drumming (above), whose beats and
  bars are read from the MIDI it was played as, and on old records of
  dance music (below), whose beats and bars were marked as the owner's
  were; and the pulse that hears a file whole on AAM's pieces as well
  (below), whose beats and bars are as their makers wrote them down. The
  beats and the bars were marked by
  **Beat This!**: F. Foscarin, J. Schlüter and
  G. Widmer, "Beat this! Accurate beat tracking without DBN
  postprocessing", Proceedings of the 25th International Society for Music
  Information Retrieval Conference (ISMIR), San Francisco (2024), whose
  code and weights are under the MIT License. The chords were marked by
  **BTC**: J. Park, K. Choi, S. Jeon, D. Kim and J. Park, "A
  bi-directional transformer for musical chord recognition", Proceedings
  of the 20th International Society for Music Information Retrieval
  Conference (ISMIR), Delft (2019), 620-627, whose code is under the MIT
  License. Only what those nets said of those songs was used: neither
  they nor anything of theirs is in buttercandy.
- **The who net** (`src/audio/who.bin`), which tells whether somebody
  sings and which kinds of instrument play, was taught on three things.
  On **OpenMIC-2018**: E. J. Humphrey, S. Durand and B. McFee,
  "OpenMIC-2018: an open dataset for multiple instrument recognition",
  Proceedings of the 19th International Society for Music Information
  Retrieval Conference (ISMIR), Paris (2018), 438-444, whose marks of
  which instruments are heard are under the Creative Commons Attribution
  4.0 International License
  (<https://creativecommons.org/licenses/by/4.0/>); the set is at
  <https://zenodo.org/records/1432913>. Its ten-second clips are of
  recordings from the Free Music Archive, each under a license of its
  own, and clips of every license were used: nine in ten of the 14,818
  that the net was taught on or chosen by are under Creative Commons
  licenses that ask that the work not be used commercially, that it not
  be altered, or both. `teach/openmic-clips.tsv`
  (<https://github.com/ptweezy/buttercandy/blob/main/teach/openmic-clips.tsv>)
  names each one's artist and title, its license, and its page on the
  archive where it has one. The quarter of the set that its makers keep
  for testing was only measured on. On Slakh2100 (above), for the kinds
  of instrument. And on the owner's own collection and songs of the Free
  Music Archive (below), each song taken apart into its singing, its
  drums, its bass and the rest by **Demucs** (cited below, its code and
  weights under the MIT License): where each of those is heard in a song
  is what the net was taught, and nothing that Demucs made is in
  buttercandy.
- **The form nets** (`src/audio/form.bin`, and `src/audio/parts.bin`,
  which hears a file whole), which tell where a song goes over to another
  part and which kind of part it is, were taught on the owner's own
  collection and on songs of the Free Music Archive (below), as
  **All-In-One** marked their parts: T. Kim and J. Nam,
  "All-in-one metrical and functional structure analysis with
  neighborhood attentions on demixed audio", IEEE Workshop on Applications
  of Signal Processing to Audio and Acoustics (WASPAA), New Paltz (2023),
  whose code is under the MIT License (it takes each song apart with
  Demucs first, cited below). Which keys the parts of a song lean to
  (`src/audio/key_tables.rs`) was counted from the same marks. Only what
  it said of those songs was used: neither it nor anything of its is in
  buttercandy.
- **Songs of the Free Music Archive**, chosen with **FMA**: M.
  Defferrard, K. Benzi, P. Vandergheynst and X. Bresson, "FMA: a dataset
  for music analysis", Proceedings of the 18th International Society for
  Music Information Retrieval Conference (ISMIR), Suzhou (2017),
  arXiv:1612.01840, whose list of the archive's songs is under the
  Creative Commons Attribution 4.0 International License. What the nets
  were taught on is drawn from 7,297 songs, each under the license that
  the archive listed for it in 2017 (or, for eight of them, the license
  its file names): Creative Commons Attribution (CC BY) or
  Attribution-ShareAlike (CC BY-SA), in versions 2.0 to 4.0; the Free Art
  License; or none, given to the public domain. `teach/fma-songs.tsv`
  (<https://github.com/ptweezy/buttercandy/blob/main/teach/fma-songs.tsv>)
  names each one's artist, title and album, its license, and its page on
  the archive, or its artist's.
- **Old records of dance music**: sides of 78 rpm records from 1924 and
  before, in the public domain in the United States, as the Internet
  Archive's Great 78 Project transferred them with George Blood, L.P.
  (<https://archive.org/details/georgeblood>).
- **AAM**, the Artificial Audio Multitracks Dataset: F. Ostermann and
  I. Vatolkin, "AAM: Artificial Audio Multitracks Dataset", version
  1.1.0, Zenodo (2022), doi:10.5281/zenodo.5794629, used under the
  Creative Commons Attribution 4.0 International License
  (<https://creativecommons.org/licenses/by/4.0/>): 3,000 pieces that a
  program wrote and played, of which the mixes were heard, with the beats
  and bars their makers wrote down beside them; and how long each chord
  sounds in each key was counted from the chords and keys they wrote down.

## Recordings the analyzer is measured against

The analyzer is also scored against recordings whose drum hits, beats, bars,
sections or melody people marked by hand (`src/audio/real.rs`). None of the
recordings or their markings is in this repository or in buttercandy,
nothing in buttercandy was learned from them, and the tests that use them
are skipped where they are not on the machine. They are:

- **IDMT-SMT-Drums**: C. Dittmar and D. Gärtner, "Real-time transcription
  and separation of drum recordings based on NMF decomposition",
  Proceedings of the 17th International Conference on Digital Audio Effects
  (DAFx-14), Erlangen (2014).
- **MDB Drums**: C. Southall, C.-W. Wu, A. Lerch and J. Hockman, "MDB Drums:
  an annotated subset of MedleyDB for automatic drum transcription",
  late-breaking session of the 18th International Society for Music
  Information Retrieval Conference (ISMIR), Suzhou (2017).
- **The Ballroom set**: F. Gouyon, A. Klapuri, S. Dixon, M. Alonso,
  G. Tzanetakis, C. Uhle and P. Cano, "An experimental comparison of audio
  tempo induction algorithms", IEEE Transactions on Audio, Speech, and
  Language Processing 14 (2006), 1832-1844, with the beats and bars marked
  by F. Krebs, S. Böck and G. Widmer, "Rhythmic pattern modeling for beat
  and downbeat tracking in musical audio", Proceedings of the 14th
  International Society for Music Information Retrieval Conference (ISMIR),
  Curitiba (2013).
- **The RWC Music Database, Popular Music**: M. Goto, H. Hashiguchi,
  T. Nishimura and R. Oka, "RWC Music Database: popular, classical, and jazz
  music databases", Proceedings of the 3rd International Conference on Music
  Information Retrieval (ISMIR), Paris (2002), 287-288, with the **AIST
  Annotation**: M. Goto, "AIST Annotation for the RWC Music Database",
  Proceedings of the 7th International Conference on Music Information
  Retrieval (ISMIR), Victoria (2006), 359-360.

## Programs the analyzer is measured against

To know how far the analyzer is from the best that is published, the same
recordings are also given to other people's programs, and their answers
scored as the analyzer's are (`yardstick`, `yardstick_parts` and
`yardstick_drums` in `src/audio/real.rs`). They are kept beside the
recordings, none of them or their weights is in this repository or in
buttercandy, and those tests are skipped where their answers are not on the
machine. They are:

- **Beat This!** (cited above) and **Beat This! Live**, the same makers'
  tracker that follows music as it plays (ISMIR 2026,
  <https://github.com/CPJKU/beat_this_live>), for beats and bars.
- **BTC** (cited above), for chords.
- **All-In-One** (cited above), for the parts of a song.
- **Demucs**: S. Rouard, F. Massa and A. Défossez, "Hybrid transformers
  for music source separation", IEEE International Conference on
  Acoustics, Speech and Signal Processing (ICASSP), Rhodes (2023), for
  where a voice sings.
- **Basic Pitch**: R. M. Bittner, J. J. Bosch, D. Rubinstein,
  G. Meseguer-Brocal and S. Ewert, "A lightweight instrument-agnostic
  model for polyphonic note transcription and multipitch estimation", IEEE
  International Conference on Acoustics, Speech and Signal Processing
  (ICASSP), Singapore (2022), for the notes that sound.
- **ADT_STR**: P. Melucci, P. Merialdo and T. Akama, "Towards realistic
  synthetic data for automatic drum transcription", arXiv:2601.09520
  (2026), <https://github.com/pier-maker92/ADT_STR>, for the drums' hits.

## Libraries

buttercandy links Rust crates published under the MIT, Apache-2.0, Zlib, BSD,
ISC, Unicode and similar permissive licenses, and the Symphonia audio
decoders under the Mozilla Public License 2.0. The Linux builds also carry
Mozilla's list of root certificates, for the updater's HTTPS, from the
webpki-roots crate under the Community Data License Agreement, Permissive,
version 2.0. None of their source is in
this repository; `Cargo.lock` lists the exact versions, and

```bash
cargo tree --format "{p} {l}"
```

prints each one with its license. Symphonia's source is at
<https://github.com/pdeljanov/Symphonia>.
