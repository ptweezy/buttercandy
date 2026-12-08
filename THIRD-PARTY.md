# Third-party material

buttercandy is Copyright (C) 2026 Parker Loflin and licensed under the GNU
Affero General Public License, version 3 (see [LICENSE](LICENSE)). It also
contains a few short pieces adapted from other people's published work,
follows some published methods, and is built on libraries with licences of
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

The fractal presets and the analyser copy no one's code, but they rest on
methods that other people worked out and published:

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
- **Telling the bass from the tune and the kick** (`src/audio/analysis.rs`).
  A bass note's overtones are found with a harmonic sieve, after
  H. Duifhuis, L. F. Willems and R. J. Sluyter, "Measurement of pitch in
  speech: an implementation of Goldstein's theory of pitch perception",
  Journal of the Acoustical Society of America 71 (1982), 1568-1580. How much
  of an overtone the bass may claim is bounded by its neighbours, after the
  spectral smoothness of A. P. Klapuri, "Multiple fundamental frequency
  estimation based on harmonicity and spectral smoothness", IEEE
  Transactions on Speech and Audio Processing 11 (2003), 804-816.

## Libraries

buttercandy links Rust crates published under the MIT, Apache-2.0, Zlib, BSD,
ISC, Unicode and similar permissive licences, and the Symphonia audio
decoders under the Mozilla Public License 2.0. The Linux builds also carry
Mozilla's list of root certificates, for the updater's HTTPS, from the
webpki-roots crate under the Community Data License Agreement, Permissive,
version 2.0. None of their source is in
this repository; `Cargo.lock` lists the exact versions, and

```bash
cargo tree --format "{p} {l}"
```

prints each one with its licence. Symphonia's source is at
<https://github.com/pdeljanov/Symphonia>.
