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
- **Ray intersections** (`iCylinder`, `iCone` and `sphereShadow` in
  `src/gfx/shaders/automata.wgsl`) are adapted from the ray-surface
  intersectors and sphere functions by Inigo Quilez,
  <https://iquilezles.org/articles/intersectors/> and
  <https://iquilezles.org/articles/spherefunctions/>. Copyright (c) Inigo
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

The fractal and Liquidic presets, the Automata and the analyzer copy no
one's code beyond what is listed above, but they rest on methods that other
people worked out and published:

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
- **The machine** (`src/gfx/shaders/automata.wgsl` and
  `src/gfx/shaders/presets/orchestrion.wgsl`) is lit with the microfacet
  highlight known as GGX, from B. Walter, S. R. Marschner, H. Li and
  K. E. Torrance, "Microfacet models for refraction through rough surfaces",
  Eurographics Symposium on Rendering (2007), whose distribution
  T. S. Trowbridge and K. P. Reitz first gave in "Average irregularity
  representation of a rough surface for ray reflection", Journal of the
  Optical Society of America 65 (1975), 531-536. Its roughness is squared as
  in B. Burley, "Physically-based shading at Disney", SIGGRAPH course notes
  (2012), its shadowing is Smith's in the form of B. Karis, "Real shading in
  Unreal Engine 4", SIGGRAPH course notes (2013), and how much light a surface
  mirrors is Schlick's approximation, as for the crystals. A highlight on a
  surface that curves faster than a pixel can show is widened to cover the
  pixel, so that it does not flicker, after Y. Tokuyoshi and A. S. Kaplanyan,
  "Improved geometric specular antialiasing", ACM SIGGRAPH Symposium on
  Interactive 3D Graphics and Games (2019). Brushed and turned metal stretches
  its highlight with the anisotropic form of the same distribution in Burley's
  notes, and the hammered copper's dimples are the cells of S. Worley, "A
  cellular texture basis function", SIGGRAPH (1996), 291-294. Its edges are
  smoothed over the frames as in B. Karis, "High quality temporal
  supersampling", SIGGRAPH course Advances in Real-Time Rendering in Games
  (2014): each frame's rays pass through a different place in the pixel, along
  the sequence of J. H. Halton, "On the efficiency of certain quasi-random
  sequences of points in evaluating multi-dimensional integrals", Numerische
  Mathematik 2 (1960), 84-90, what was kept is followed to where it has moved,
  and glints are blended with the weights Karis gives so that they do not
  flicker. What is out of focus is blurred by the circle a thin lens spreads a
  point into, from M. Potmesil and I. Chakravarty, "A lens and aperture camera
  model for synthetic image generation", Computer Graphics 15(3) (SIGGRAPH
  1981), 297-305, gathered from samples on the golden-angle spiral of
  H. Vogel, "A better way to construct the sunflower head", Mathematical
  Biosciences 44 (1979), 179-189, with what lies nearer laid over what lies
  behind as in J. Jimenez, "Next generation post processing in Call of Duty:
  Advanced Warfare", SIGGRAPH course Advances in Real-Time Rendering in Games
  (2014), whose interleaved gradient noise turns the samples from pixel to
  pixel. The light its haze scatters from each lamp is the inverse square
  summed along the ray in closed form, as in B. Sun, R. Ramamoorthi,
  S. G. Narasimhan and S. K. Nayar, "A practical analytic single scattering
  model for real time rendering", ACM Transactions on Graphics 24(3) (2005),
  1040-1049, without its fading, and sent on more forward than aside as in
  L. G. Henyey and J. L. Greenstein, "Diffuse radiation in the Galaxy",
  Astrophysical Journal 93 (1941), 70-83.
- **The balls** of the machine (`src/gfx/balls.rs`) move by position-based
  dynamics, from M. Müller, B. Heidelberger, M. Hennix and J. Ratcliff,
  "Position based dynamics", Journal of Visual Communication and Image
  Representation 18(2) (2007), 109-118, taken in many small steps as in
  M. Macklin, K. Storey, M. Lu, P. Terdiman, N. Chentanez, S. Jeschke and
  M. Müller, "Small steps in physics simulation", ACM SIGGRAPH/Eurographics
  Symposium on Computer Animation (2019): each step moves them on, pushes
  every overlap apart, and then corrects the speeds that leaves for how
  steel bounces.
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
