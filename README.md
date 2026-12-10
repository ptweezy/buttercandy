# buttercandy

Ear candy for your eyes: a modern music visualizer in the spirit of the old Windows
Media Player visualizations

**Download for [Windows][windows-amd64], [macOS][macos] or [Linux][linux-amd64].**
ARM64 builds and setup steps are under [Installing](#installing).

![The landing screen](docs/hero.jpg)

It visualizes **whatever your computer is playing**, **your own music files**,
or a **microphone**.

![The four Liquidic presets](docs/liquidic.jpg)

![The seven Fractals](docs/fractals.jpg)

![The five Diagrams](docs/diagrams.jpg)

![Orchestrion, the first of the Automata](docs/automata.jpg)

![The nine Classics](docs/presets.jpg)

## Features

- **Three audio sources**
  - *System audio*: loopback capture of the default output, so Spotify, a
    browser tab or a game all just work.
  - *Built-in player*: MP3, FLAC, WAV, Ogg Vorbis, AAC/M4A, ALAC, AIFF and
    more, with a queue, seeking, tags and cover art. Drop files or folders on
    the window.
  - *Microphone / line-in*.
- **Twenty-six presets** that show what the music is doing, not just how
  loud it is, in five genres: the *Liquidic* presets, the *Fractals*, the
  *Diagrams*, the *Automata* and the nine *Classics*. Presets
  cross-dissolve, and can auto-cycle on the beat within their genre.
- **The Liquidic presets** keep a record of the song. Each voice works one
  tool of a real craft, and what it leaves stays in the picture until what
  is played next pushes it aside.
  - *Suminagashi*: floating ink, the Japanese art of marbling. The kick
    drops ink that shoves the rest into rings, the snare drags a stylus
    through it, the bass is a tide.
  - *Light Show*: a 1960s liquid light show, colored oil pressed between
    glass dishes on an overhead projector and thrown up on a dark wall.
    The kick brings the top dish down and squeezes in a cell of its oil
    that shoves the rest into rings; the snare tears the oil open along a
    straight crack, the hats flick beads of oil along the top, the bass
    pools heavy dyed water along the bottom, and the tune trails a thread
    of dye at the height of its pitch. Surface tension keeps every body of
    oil round and apart, so the wall is a record of who played.
  - *Ink Drop*: fluorescent ink in a tall tank of water, seen through the
    glass. The kick bursts a drop that rolls up into a sinking vortex ring,
    banded by the chord, and drops at one spot leapfrog through each other;
    the snare slashes a rod through the water and leaves a row of curls;
    the hats spray droplets under the surface; the bass pools syrup on the
    floor; the tune draws a thread that spreads along its layer. Left alone,
    the ink settles into strata.
  - *Watercolor*: a harmonograph, the pendulum drawing machine, with a
    brush for each voice, painting on cold-pressed paper pinned to a
    board under a desk lamp. The kick swings the big pendulum out and
    back once a beat, so each kick lands on the tip of a petal and the
    flower goes round once every four bars. The bass loops round the
    rim, the hats spatter droplets along the top, and the snare flicks
    a loaded brush across it all. The tune swings two pendulums at the
    ratio of its interval: a fifth paints a clean closed figure, a
    semitone a knot. The paint is a film of water that flows: it beads
    along the foot of a stroke and now and then runs down the board,
    blooms where wet meets damp, dries with a dark rim, settles into the
    grain, and fades slowly.
- **The Fractals** fall inward for ever, and put the voices at the scales
  they live at: the kick on the biggest things in the picture, the hats on
  the finest, the tune on a band of scales that slides with its pitch.
  - *Jawbreaker*: a real dive into the Mandelbrot set, a hundred thousand
    million times deep at a stretch, drawn as a sweet cut open: layer inside
    layer round the set, in carved relief. Each fall ends at a miniature
    copy of the whole set, and the next one begins from it, never the same
    way twice. The snare cracks the layers along the set's own rays.
  - *Gumball*: glass sweets packed for ever (an Apollonian gasket), every
    one big enough to see into holding the whole packing again. The bass
    fills the big ones like syrup; on the snare they clack, with a spark
    wherever two touch.
  - *Gingerbread*: a flight down a hall with no end, its pillars and vaults
    made of chains of pearls. The kick is a wave of light from its far end,
    the tune a line of light round every pillar, the snare light in the
    seams between the pearls.
  - *Lollipop*: a swirl of boiled sugar with no bottom (a Julia set, seen
    from the point it winds into), its ropes of candy wound tighter or
    looser by the harmony. The bass fills the sweets set along each channel;
    on the snare the hearts of the small swirls spark.
  - *Humbug*: five striped boiled sweets drawn out to a single point (the
    basins of Newton's method for five roots of unequal weight), and a fall
    into that point for ever. Each sweet is one voice's, and grows while its
    voice plays: the kick sends a ring of light out along its sweet, the
    bass fills its own, the tune lights a band of stripes that slides with
    its pitch, the hats catch the ridges of theirs, and the snare lights the
    seams where the sweets are pressed together.
  - *Rock Candy*: a fall between clear sugar crystals with no end to it,
    every crystal with smaller ones grown round it and smaller ones round
    those. A light burns at the far end of the fall and flares on the kick;
    the bass fills the biggest crystals with light, the tune lights the
    crystals of one size, smaller as it climbs, and the snare runs along
    their edges.
  - *Pearl*: strings of pearls on the dark, each strung with smaller
    strings, winding down a spiral that has no end (the limit set of a
    Kleinian group, out of "Indra's Pearls"). The kick runs out along the
    necklace as a wave of light, the bass glows in the heart of the biggest
    pearls, and on the snare the thread they are strung on shows.
- **The Diagrams** draw the music as a figure you can read: where a thing is
  in the picture is a measurement of it, and the voices keep their colors
  and motions on top. When there is nothing to measure (no beat to find, no
  chord to name), the paper fades.
  - *Groove*: the beat as a spiral, one turn a bar, the downbeat at twelve
    o'clock. Every hit is set down where it fell in the bar, so swing and a
    rushing snare show, and last bar is drawn ahead of the hand as a ghost
    to play against.
  - *Tonnetz*: the harmony on the neo-Riemannian lattice, where every
    triangle is a major or minor chord and neighbors share two notes. The
    chord sounding is a pane of light, the progression a path across the
    lattice, and the key's six chords are shaded.
  - *Loom*: the partials of the sound followed from moment to moment and
    woven into cloth that runs past a reed: each note of the tune and the
    bass is a warp thread at its pitch, with its overtones above it, and the
    drums are the weft. What has no pitch is plain thread.
  - *Soundstage*: where each sound is between the speakers. The listener
    sits at the bottom, facing up, and each pitch is drawn where its sound
    comes from: a point for a sound in one place, a haze for one that comes
    from everywhere.
  - *Refrain*: the shape of the song so far, as the stretches of it that
    come back (after Martin Wattenberg's "The Shape of Song"). Each is
    joined to its return by an arch, so a chorus heard three times is
    joined three ways and a loop is a chain of arches; under the line, a
    lane for each voice shows what it did.
- **The Automata** are machines that play the music in front of you, so
  that what plays a hit is seen on its way before the hit and lands on it.
  When the song is a file or the demo track, played by buttercandy, the
  machine hears it three seconds before you do, and sends something for
  every hit. Music from system audio or the microphone can only be heard
  as it plays, so there the machine learns the patterns of the drums as
  the song goes, each as it repeats every beat, bar, two bars or four, and
  sends for the hits it foresees. A hit it could not foresee, a beater
  plays at once; whatever was sent for a hit that never comes lands dark.
  - *Orchestrion*: a brass clockwork band on a mirror-black round stage at
    a night concert, under a curtain lit in a color that glides with the
    chords, with spotlight beams in the haze that widen with the stereo mix
    and a follow spot on each instrument while it plays. Cannons on the
    crown of its tower throw glowing balls at the drums, each timed to land
    on its hit: the mortar lobs one high onto a hammered copper kettledrum
    for the kick, the gun fires one down across to the snare, and a turret
    round the crown hops pellets onto a ring of cymbals for the hats; the
    gun and the turret swing to where the snare and the hats sit between
    the speakers. A dotted line of light runs ahead of each ball along the
    path it will take. The drums' hits to come (or, when they are guessed,
    the patterns learned) are pinned to a barrel that turns once every two
    bars, and each pin passes its cannon as it fires. The hammers under the
    bars of a marimba winding up the tower play the tune's notes as they
    sound, and a carriage on the funnel's rim glides round to stay under
    the tune, or, when the song is known ahead, to be under each note's bar
    before the note comes: on the off-beat after each note, its mortar
    spits a ball up onto the bar that note's hammer played, to come down on
    it and ring it a beat or two later (and the barrel takes a pin for it
    as it goes). The carriage feeds itself:
    its ladle dips into the funnel for a ball rolling round the edge, swings
    it up and tips it onto a tray that runs down to the mortar. An organ of
    twelve pipes at the back lights and puffs the chord, with a gold crown
    on the pipe of the key; along the front of the stage, the strings of a
    long fretted bass blur as they ring. Every ball is solid steel and
    moves like it: spent balls bounce off what they struck into a funnel at
    the tower's foot, knock into one another and roll round it, faster as
    they sink, ride a lift of turning rods up the glass column to a globe
    on the crown that feeds the cannons, and while the globe is full run
    down a spiral round the column and out along a chute that drops them
    into the funnel's edge, to roll round it past the carriage like a
    roulette ball. A governor, gears and a flywheel
    turn with the tempo, and lamps in the stage's rim chase the beat. The
    camera holds one view of the whole machine, from a little above the
    front, looking down onto both drums and into the funnel. Drag the
    picture to look round the machine yourself; a while after you let go,
    the camera turns back to its view.
- **The Classics** are the scenes buttercandy began with: in each one, every
  voice of the music has something of its own to move.
  - *Skyline*: the spectrum as a city on water. The kick rings the water,
    the snare streaks the sky, the tune lights the windows.
  - *Corona*: a star. The kick is its shock wave, the snare a jet, the tune
    its prominences.
  - *Wormhole*: a winding tunnel tiled with the spectrogram. The kick
    squeezes it, the snare splits a seam, the tune flowers at the far end.
  - *Synthgrid*: a neon highway through mountains made of the spectrogram.
    The sun is the kick; when the kick drops out, it goes into eclipse.
  - *Ribbon*: an oscilloscope. Every drum hit freezes the trace, which
    peels off as a ribbon in that drum's color.
  - *Kaleido*: a tunnel of kaleidoscopes, steered by the harmony.
  - *Sprinkles*: candy under a macro lens: balls for the kick, stars for
    the snare, sugar for the hats, rods for the tune.
  - *Gumdrop*: a sugared jelly on a mirror. The kick squashes it, the snare
    sweeps a sheet of light across it, the bass pools under it.
  - *Sugarplum*: a tree that forks once for every octave, so low notes are
    the trunk and high notes the twigs. The kick climbs it, the snare cracks
    a bough, the bass line lights the roots, and the tune ripens the fruit
    and draws a constellation in the sky for each note it sounds.
- **Sixteen palettes** that recolor every preset *and* the interface, from
  candy pastels to a thermal camera. Each one also assigns the five voices
  their colors.
- **HDR pipeline**: presets render to 16-bit float with feedback buffers,
  followed by multi-scale bloom, chromatic aberration, vignette, ACES
  tonemapping and film grain.
- **It hears five voices, and shows you which is which.** The analyzer tells
  the kick, the snare (or clap), the hi-hats, the bass line and the tune
  apart by their sound, not just their pitch: a snare's sizzle is not a hat,
  the click of a kick is not a snare, a plucked note is not a drum. Every
  preset then answers each voice in the same three ways at once: its own
  color from the palette, its own kind of motion (a kick is a slow heavy
  push, a snare a crack, hats a sparkle, bass a swell, the tune a glide) and
  its own place in the picture. Learn it in one preset and it holds in all
  of them. A key (`K`) shows what is being heard.
- **Audio analysis** underneath: log-frequency spectrum with automatic gain,
  peak hold, band energies and a scrolling spectrogram; spectral-flux onsets
  classified by the shape of the new sound; the tune's notes, heard as new
  partials arriving even under a held chord; spectral centroid; chroma
  (energy per pitch class) and the harmony's place on the circle of fifths;
  the tempo, the beat and the bar it falls in; the chord and the key; and
  where each pitch sits between the speakers, and how sharply.
- **Custom interface**: every panel, icon and glyph is drawn by one shader:
  liquid glass that refracts the visuals behind it, with lit, bevelled edges;
  vector icons; system fonts with full Unicode fallback. It fades out when
  you stop moving the mouse.
- **A logo drawn in code**: a wrapped sweet in the shape of a stick of butter,
  lettering included, rasterized from signed distances at whatever size it is
  needed (`src/ui/logo.rs`).
- **Headless rendering**: render any preset to a PNG with no window or audio
  device (handy for wallpapers, and how the visuals are tested).

![Each voice of the demo track played alone through Suminagashi](docs/voices.jpg)

*One column per voice, each playing alone: kick, snare, hats, bass line, tune.*

![The key, showing what is being heard](docs/skyline.jpg)

![Player with the queue open](docs/synthgrid.jpg)

## Installing

Each [release](https://github.com/ptweezy/buttercandy/releases) carries a
ready-made build, with a `SHA256SUMS` file to check it against:

| System | Download | Then |
| --- | --- | --- |
| Windows, x64 or ARM64 | [`buttercandy-windows-amd64.exe`][windows-amd64] or [`-arm64.exe`][windows-arm64] | Run it; there is nothing to install. |
| macOS 11 or newer, Apple silicon or Intel | [`buttercandy-macos-universal.dmg`][macos] | Open it and drag buttercandy to Applications. Capturing system audio needs macOS 14.6 or newer. |
| Linux, x64 or ARM64 | [`buttercandy-linux-amd64.tar.gz`][linux-amd64] or [`-arm64.tar.gz`][linux-arm64] | Unpack, then run `./buttercandy --install-desktop` once (see below). Needs a Vulkan driver and glibc 2.39 or newer. |

[windows-amd64]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-windows-amd64.exe
[windows-arm64]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-windows-arm64.exe
[macos]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-macos-universal.dmg
[linux-amd64]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-linux-amd64.tar.gz
[linux-arm64]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-linux-arm64.tar.gz

On a Mac, Homebrew installs the same app:

```bash
brew install --cask ptweezy/tap/buttercandy
```

A release's notes say whether its Windows and macOS builds are code-signed,
and how to open them when they are not.

### Staying up to date

There is nothing to do: buttercandy keeps itself up to date. Every few hours
it asks GitHub whether a newer release is out, and if so fetches it, checks
it, and puts it in place of the copy you have. The next time you open
buttercandy it is the new version; until then the one that is running carries
on undisturbed, and a note says what is waiting. That holds however you
installed it: saved or unpacked anywhere you can write to, dragged to
Applications, or with the Homebrew cask.

With the cask, `brew upgrade` works too, and the two never undo each other:
Homebrew reads the version of the app you have, upgrades it if it is behind,
and leaves it be if buttercandy has already updated itself.

A copy a package manager owns (Scoop, winget, a Linux distribution, Nix) is
left to the package manager, and buttercandy only says which command updates
it. A copy that cannot replace itself (in a folder only an administrator can
write to, or opened straight from the disk image) says where to get the new
version.

Every release's downloads are listed, with their SHA-512 digests, in an
`update.json` signed with a key that only the release pipeline holds. The
signature is ML-DSA-87 (FIPS 204), the post-quantum algorithm NSA's CNSA 2.0
suite approves for signing software. buttercandy installs nothing that key did
not sign, nothing whose digest does not match the list, and no program that
does not start and report the version it should. The check
sends GitHub nothing but buttercandy's version and the system it runs on.
*Update automatically* in the settings turns it off. *Check now*, on the
version line under it, checks at once whether it is on or not, as does
`buttercandy --update`. Builds you make yourself never update themselves.

## Building

You need a recent stable [Rust toolchain](https://rustup.rs) (edition 2024).

```bash
cargo run --release
```

Platform notes:

| Platform | Extra requirements |
| --- | --- |
| Windows | None. |
| macOS | None. System-audio capture needs macOS 14.6 or newer. |
| Linux | ALSA headers to build: `sudo apt install libasound2-dev` (Debian/Ubuntu) or `sudo dnf install alsa-lib-devel` (Fedora). A Vulkan driver to run. Under X11 (rather than Wayland) also `libxkbcommon-x11-0`. |

On Linux, run it once with `--install-desktop` to add buttercandy to the
applications menu with its icon:

```bash
cargo run --release -- --install-desktop
```

A Linux desktop takes a window's icon from its launcher entry, not from the
window, so without this the dock shows a generic icon. It writes only to your
own `~/.local/share`; `--uninstall-desktop` removes it.

> **Tested on Windows 11 and Ubuntu 26.04** (NVIDIA, Vulkan; on Ubuntu under
> Wayland). Not yet run: macOS, Linux under X11, and the OpenGL fallback in a
> window (`WGPU_BACKEND=gl` renders headlessly, but on NVIDIA under Wayland
> wgpu finds no OpenGL configuration it can present with). On Wayland there
> is no drag-and-drop and no window icon. The
> [CI workflow](.github/workflows/release.yml) builds and tests all three
> systems on every push, on x64 and ARM64.

## Using it

buttercandy starts out listening to whatever your computer is playing: put
some music on and it moves. Pick another source from the dock, or click the B
in the top-left corner to stop and go back to the landing screen. Keyboard
shortcuts:

| Key | Action |
| --- | --- |
| `Space` | Play / pause (stop listening, for live sources) |
| `←` `→` | Previous / next preset of the genre |
| `1` – `9`, `0` | Jump to a preset of the genre |
| `G` | Next genre of presets |
| `[` `]` | Previous / next palette |
| `-` `=` | React less / more to the music |
| `K` | Show the key: which voice is which color, and what is playing |
| `C` | Auto-cycle presets |
| `↑` `↓` | Volume |
| `N` `B` | Next / previous track |
| `O` | Open music files |
| `A` | Capture system audio |
| `M` | Microphone |
| `D` | Demo track |
| `Q` | Show the queue |
| `F` / `F11` | Fullscreen |
| `H` | Hide / show the controls |
| `S` | Save a screenshot (to `Pictures/buttercandy`) |
| `?` | Shortcut reference |
| `Esc` | Close a panel / leave fullscreen |

In the Automata, drag the picture to look round the machine, and turn the
wheel to move nearer to what is under the pointer. Leave it for a while and
the camera turns back to its view.

Settings (preset, palette, volume, sensitivity, reactivity, glow, auto-cycle,
graphics quality, target frame rate, updates) are saved to the platform config
directory, e.g. `%APPDATA%\buttercandy\settings.json`.

*Sensitivity* is gain: how loud the music has to be to fill the picture.
*Reactivity* is temperament: how hard the picture moves when something
happens. At 100% every kick, clap and hi-hat lands with full force; at the
default 50% they still show, as swells rather than jolts; at 0% the presets
drift and breathe.

*Graphics quality* is the resolution the visuals are drawn at, from a quarter
of the window's up to all of it: lower is softer and lighter on the GPU.
*Target frame rate* holds the picture to a number of frames a second, to
spare the GPU or the battery. At the top of its slider there is no target and
the display sets the pace. A target just under the display's own rate cannot
be held steadily, so the targets stop at about 85% of it. The mouse wheel
moves either slider one step at a time.

### System audio on each platform

- **Windows**: WASAPI loopback of the default output device.
- **macOS 14.6+**: CoreAudio process taps (the system will ask for permission).
  On older versions buttercandy cannot capture it, so *System audio* is
  dimmed there and says what it needs; files, the demo track and the
  microphone all work.
- **Linux**: the monitor source of the default output, found through the
  sound server (PulseAudio, or PipeWire's PulseAudio service). Without one,
  buttercandy opens the default input instead; point that at your output's
  monitor source, e.g. in `pavucontrol` under *Recording*.

### Command line

```text
buttercandy [options] [files or folders...]

  --preset <id>        start on a preset
  --palette <id>       start with a palette
  --demo | --mic | --idle
                       start with the demo track, the microphone or nothing,
                       instead of system audio
  --volume <0..1>      playback volume
  --target-fps <n>     hold the picture to n frames a second
  --fullscreen         start fullscreen
  --license            print the license and the third-party notices
  --update             check for a newer release now, install it, and exit
```

Headless rendering, with the demo track as the audio source:

```bash
cargo run --release -- --shot wallpaper.png --preset synthgrid --palette synthwave --size 3840x2160
```

`--ui <state>` also draws the interface (`hero`, `demo`, `player`, `queue`,
`palette`, `settings`, `genres`, `help`, `drop`), `--oldest` draws it as
the oldest system buttercandy runs on has it, `--skip` and `--seconds`
choose the moment, and `--silent` renders the idle animation.
`--sheet 3x2 --every 0.8` saves a contact sheet of successive frames,
`--sheet palettes` the same moment in every palette and `--sheet presets`
in every preset of the chosen preset's genre; a name ending
in `.jpg` saves a JPEG. `--logo-sheet logo.png` saves the logo at every size
it is used, and `--icon icon.png --size 512x512` the app icon alone (`--tile`
puts it on the rounded tile of the macOS icon). `--dmg-background bg.png`
saves the picture behind the macOS disk image's window (`--scale 2` for the
Retina copy), laid out by [packaging/macos/dmg.json](packaging/macos/dmg.json).
`buttercandy --help` lists everything.

## How it works

```text
            ┌────────────┐   ┌─────────┐
 files ───> │  decoder   │──>│  ring   │──┐
 demo  ───> │  thread    │   └─────────┘  │   ┌──────────────┐
 synth      └─────┬──────┘                └──>│ output       │──> speakers
                  │                           │ callback     │
                  v                           └──────┬───────┘
            ┌────────────┐                           │
            │  scorer    │ 3 s before it sounds      │
            └─────┬──────┘                           │
                  │  system audio / mic ──> capture ─┤
                  │                                  v
                  │                            ┌──────────┐
                  │                            │   tap    │  newest N samples
                  │                            └────┬─────┘
                  v                                 v
          score of the hits  FFT -> spectrum, peaks, bands, onsets, chroma,
          to come              spectrogram                (once per frame)
                  │                                 │
                  └──────────────────┬──────────────┘
                                     v
   preset (HDR, feedback) -> bloom -> composite -> blurred backdrop
                                                    v
                                     blit + interface -> screen
```

| Path | What lives there |
| --- | --- |
| `src/audio/` | The engine (`mod.rs`), decoder thread and seeking (`player.rs`), polyphase resampler, FFT, analysis, the scorer that hears files and the demo ahead (`ahead.rs`), demo synth and the lock-free buffers. |
| `src/gfx/` | wgpu setup, the visualizer pipeline (`renderer.rs`), the preset table, preset drivers and all WGSL (`shaders/`). |
| `src/ui/` | The UI toolkit (`mod.rs`), text shaping and glyph atlas, icon and logo rasterizers, its renderer, and the interface itself (`view.rs`). |
| `src/stage.rs` | Analysis + visualizer + interface, shared by the app and headless mode. |
| `src/app.rs` | Window, input, playlist and actions. |
| `src/shot.rs` | Headless rendering. |

The audio callbacks never lock, block or allocate: samples cross threads
through atomics-backed ring buffers (`src/audio/ring.rs`).

### Writing a preset

A preset is one WGSL file defining

```wgsl
fn scene(uv: vec2f) -> vec3f   // linear HDR color; values above 1 bloom
```

`src/gfx/shaders/preset_header.wgsl` documents what it can use, and the
contract every preset follows: **the five voices**. Each voice has a color
(`voiceCol(KICK)`), a motion (`kickEnv(k)`, `snareEnv(k)`, `hatEnv(k)`,
`noteEnv(k)`, `uBassLine`, `uPitch`) and a place, and whatever a voice sets
off is drawn in its color, with its motion, in its place. `pal(t)` is for
the scenery. Also there:

- the sound as pictures: `spec(x)`, `wave(x)`, `peak(x)`, the spectrogram via
  `histRow(x, row)`, and `chroma(i)` for the twelve pitch classes;
- per hit of each drum voice: a count to seed randomness, the ages of the
  last four hits (so a ripple knows how far it has traveled, and the one
  before it fades out rather than vanishing) and how hard each was;
- slow, structural signals for the scenery: `uEnergy` (breakdown or full),
  `uCentroid` (brightness), `uHarmony` (where the chord sits);
- `prev(uv)`, the previous frame, for feedback;
- `uReact`, the user's reactivity setting, which the voice envelopes already
  follow and which a preset applies to anything else that moves.

To work on one without rebuilding, render it straight from the file:

```bash
cargo run --release -- --shot out.png --preset-file my.wgsl --sheet 3x2 --every 0.8 --size 640x360
```

A compile error is reported with the file's own line numbers, and every run
prints the GPU time per frame. `--motion` also measures how much the picture
changes from frame to frame, which is how "too jumpy" gets a number.
`--sheet voices` plays each voice of the demo track alone, one column each,
which is the test of the contract: a stranger should be able to label the
columns. To ship it, add the file to
`src/gfx/shaders/presets/` and one line to `PRESETS` in `src/gfx/presets.rs`,
which also says which genre it belongs to.

A fractal goes in the Fractals genre, whose presets also get
`src/gfx/shaders/fractal.wgsl` (to render one from a file, name any fractal
with `--preset` so that the file gets it too): the genre's rules (depth is pitch; a hit
lights the shape and never bends it; everything falls inward) and the helpers
that place the voices the same way in all of them. A diagram goes in the
Diagrams genre, whose presets get `src/gfx/shaders/diagram.wgsl` in the same
way: its rules (position is data; the paper is quiet, and fades when there
is nothing to measure) and a dot-matrix font for the few labels a diagram
has. A machine goes in the Automata genre, whose presets get
`src/gfx/shaders/automata.wgsl` in the same way: its rules (what plays a hit
is seen on its way before the hit and lands on it; what was sent for a hit
that never comes lands dark) and the parts of a small ray tracer, for scenes
built of plain solids.

A shader has 32-bit floats and no memory. A preset that needs more can have a
*driver* (`src/gfx/driver.rs`): a piece of Rust that runs once a frame and
hands the shader forty numbers and a table. Jawbreaker's
(`src/gfx/jawbreaker.rs`) finds the miniature copies of the set to fall to
and works their orbits out in 64 bits. Most of the Diagrams have one, to
remember what a shader cannot: Groove's keeps the last sixteen bars of hits,
Loom's follows partials from moment to moment, and Refrain's keeps six
minutes of the music's summary, which it goes on hearing while another
preset is on screen. Orchestrion's (`src/gfx/orchestrion.rs`) flies every
ball in the machine, so that each lands on the hit it was fired for: a hit
the score holds when the song is played here (`src/audio/ahead.rs`), and
otherwise one it foresees from the patterns of the drums it learns with
`src/gfx/conductor.rs`.

A preset can also keep hidden state (`stateful` in the preset table). Instead
of `scene` it defines `state`, four numbers a pixel that are kept from frame
to frame and never shown, and `show`, which makes the picture from them in a
second pass. Jawbreaker keeps where each pixel lies in the set, which is slow
to work out and does not depend on the music, and paints the voices over it
afresh every frame. Orchestrion keeps the light of each pixel averaged over
the frames, each frame's ray through a different place in the pixel and
followed as the camera moves, so that thin rods and far edges stand still,
and blurs what is out of focus as it shows them.

## Tests

```bash
cargo test
```

covers the DSP (FFT, resampler, onsets, chroma, the synth), the player thread
end to end (load, sample-accurate seek, end of stream, and the score it hears
ahead lining up with what plays), file-name parsing, the icon rasterizer,
Jawbreaker's dive (its 32-bit loop against plain 64-bit iteration), and
validates every shader with naga, all without a GPU or an audio device.

## Releases

One workflow, [release.yml](.github/workflows/release.yml), does both jobs.
Every push and pull request is formatted, linted, tested and built into the
same downloads a release ships. A release is that run plus a tag and a GitHub
Release, and happens only when:

- a commit pushed to `main` has a subject starting with `[release]` or
  `[release:patch]` (both make a patch release), `[release:minor]` or
  `[release:major]`, or
- the workflow is run by hand, with a bump level or an exact version.

The version is counted from the latest tag (tags are bare `X.Y.Z`) and stamped
into the build, so `buttercandy --version` on a release reports its tag; the
version in `Cargo.toml` is only what a local build reports. The release notes
start with the version's `## X.Y.Z` section of [HISTORY.md](HISTORY.md), so
write it before releasing, and end with the notes GitHub generates. Signing
is optional: the header of the workflow lists the secrets that turn it on.

A release becomes an update for the copies already installed by carrying a
signed `update.json` (see [src/update/](src/update/mod.rs)). That needs the
update signing key, an ML-DSA-87 key pair: its public half in
[packaging/update-signing.pub](packaging/update-signing.pub), which says how
to make it and how to check a release with it, and its private half in the
`UPDATE_SIGNING_KEY` secret. With a
`HOMEBREW_TAP_TOKEN` secret, each release also moves the Homebrew cask in
`ptweezy/homebrew-tap` on to its disk image.

## Not yet

- Media keys and OS "now playing" integration.
- Gapless playback, shuffle and repeat modes (the queue currently loops).
- Opus decoding (not supported by the decoder library in use).
- Picking a specific audio device; the system defaults are used.
- Loading user presets from disk at runtime.

## Contributing

Contributions are welcome. buttercandy has a single owner, so anything
contributed is assigned to Parker Loflin; [CONTRIBUTING.md](CONTRIBUTING.md)
has the terms and how to send a change.

## License

Copyright (C) 2026 Parker Loflin.

buttercandy is free software: you can redistribute it and modify it under the
terms of the GNU Affero General Public License, version 3, as published by
the Free Software Foundation. It is distributed in the hope that it will be
useful, but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See [LICENSE](LICENSE)
for the full text.

In short: you may use, study, share and change it, but anything you
distribute that is built from it, or offer to others over a network, has to
be released under the same license with its source. To use it on other terms,
ask the owner.

[THIRD-PARTY.md](THIRD-PARTY.md) credits the few pieces adapted from other
people's work. Every build carries both files: `buttercandy --license` prints
them.
