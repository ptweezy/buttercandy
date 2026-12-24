# buttercandy

Ear candy for your eyes: a modern music visualizer in the spirit of the old Windows
Media Player visualizations

**Download for Windows ([x64][windows-amd64-setup] · [arm64][windows-arm64-setup]),
macOS ([universal][macos]) or Linux ([x64][linux-amd64] · [arm64][linux-arm64]).**

![The landing screen](docs/hero.jpg)

It visualizes **whatever your computer is playing**, **your own music files**,
or a **microphone**.

![The four Liquidic presets](docs/liquidic.jpg)

![The seven Fractals](docs/fractals.jpg)

![The five Diagrams](docs/diagrams.jpg)

![Marcus's Duel, the first Collaboration](docs/collaboration.jpg)

![The ten Classics](docs/presets.jpg)

## Features

- **Three audio sources**
  - *System audio*: loopback capture of the default output, so Spotify, a
    browser tab or a game all just work.
  - *Built-in player*: MP3, FLAC, WAV, Ogg Vorbis, AAC/M4A, ALAC, AIFF and
    more, with a queue, seeking, tags and cover art. Drop files or folders on
    the window.
  - *Microphone / line-in*.
- **Twenty-seven presets** that show what the music is doing, not just how
  loud it is, in five genres. Presets cross-dissolve, and can auto-cycle on
  the beat within their genre. Press `I` for the story of the one on screen:
  what it is, and where the idea came from.
  - *Liquidic*: real crafts with ink, oil and paint, whose marks stay in the
    picture as a record of the song.
  - *Fractals*: endless falls into the Mandelbrot set and other shapes that
    repeat at every scale, each drawn as a sweet.
  - *Diagrams*: figures you can read the music off: its beat, its harmony,
    its partials, where each sound sits and the shape of the song.
  - *Collaboration*: presets made with friends and named for them, so far a
    stick-figure fight that lands every blow on a drum.
  - *Classics*: the kind of scene buttercandy began with, from a city of
    spectrum bars and a neon highway to a glass marble the drums light.
- **Thirty palettes** that recolor every preset *and* the interface, from
  candy pastels and neon to a peacock's feather, a Japanese woodblock print
  and a black-and-white film with one red in it. Each one also assigns the
  five voices their colors.
- **Any number of colors from each palette.** buttercandy makes new colors
  that go with the palette you picked. Each part of a song wears a fresh set
  of them, and a chorus that comes back comes back in its own. Every ball,
  petal and tile has a color to itself, and each kick or note lands in its own
  shade of its voice's color. Press `P` for another set. A slider in the
  palette picker sets how far they may go, down to the palette's own colors
  and no others.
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
- **Audio analysis** underneath, which takes the music in five
  milliseconds at a time whatever the frame rate, so that every display
  is shown the same hits: log-frequency spectrum with automatic gain,
  peak hold, band energies and a scrolling spectrogram; spectral-flux
  onsets, the kick told by rule and the snare and hi-hats by a small net
  taught on kits as people play them, alone and under a whole band
  (through a microphone, all three by two more such nets, one of them
  taught through loudspeakers and rooms); the tune's notes, heard as new
  partials arriving even under a held chord, each with its pitch;
  spectral centroid; chroma (energy per pitch class) and the harmony's
  place on the circle of fifths; the tempo, the beat where the music has
  it, and bars of three or of four, and the phrases of four and eight
  bars they make; the chord and the key, how far from home the chord is,
  whether it is about to change and how unexpected a change was; the form
  of the song (which part of it is playing, whether it is building up,
  the beat coming back, and when another song begins); and where each
  pitch sits between the speakers, and how sharply. A music file is heard
  through as it is loaded, so its beats, its bars and its changes of part
  are known ahead.
- **It knows where the song is going.** A second small net, the mind,
  listens to the music a second at a time and says what it makes of the
  song: that this one is about to end, how far through it the music is,
  that it is about to lift, and whether drums, a bass, strings or a synth
  are playing. In music from system audio or a microphone, where nothing
  says what is playing, it also tells when another song has begun, however
  the last gave way to it (played on, faded across, skipped or cut), and
  tells a pause from a change of song. It was taught on songs laid one
  after another in every way music follows music, where the truth is known
  for free. Five more small nets follow the music twenty times a second:
  one keeps a fingerprint of the song, by which the mind tells one song
  from another; one says how fast the beat goes and where it falls, which
  the grid weighs against what it finds in the sound, and shows until it
  has found the beat itself; one says which
  chord is sounding; one says whether somebody is singing; and one says
  where the song went over to another part, that it is about to, and
  which kind of part is playing, which the song's form weighs. These were
  taught on real recordings as well as rendered ones. The ear readout
  (`E`) lists everything the analyzer believes at this moment, dimmed
  where it is unsure, so you can hold it against what you hear.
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

![Skyline in twelve sets of colors made from one palette](docs/colors.jpg)

*One palette, Buttercandy, and twelve of the sets of colors made from it.*

![The key, showing what is being heard](docs/skyline.jpg)

![Player with the queue open](docs/synthgrid.jpg)

## Installing

Each [release](https://github.com/ptweezy/buttercandy/releases) carries a
ready-made build, with a `SHA256SUMS` file to check it against:

| System | Download | Then |
| --- | --- | --- |
| Windows, x64 or ARM64 | [`buttercandy-windows-amd64-setup.exe`][windows-amd64-setup] or [`-arm64-setup.exe`][windows-arm64-setup] | Run it. It installs buttercandy for you alone, with a Start menu entry and, if you tick the box, a desktop shortcut, and asks for no administrator. |
| Windows, nothing installed | [`buttercandy-windows-amd64.exe`][windows-amd64] or [`-arm64.exe`][windows-arm64] | The program by itself: run it from wherever you save it. |
| macOS 11 or newer, Apple silicon or Intel | [`buttercandy-macos-universal.dmg`][macos] | Open it and drag buttercandy to Applications. Capturing system audio needs macOS 14.6 or newer. |
| Linux, x64 or ARM64 | [`buttercandy-linux-amd64.tar.gz`][linux-amd64] or [`-arm64.tar.gz`][linux-arm64] | Unpack, then run `./buttercandy --install-desktop` once (see below). Needs a Vulkan driver and glibc 2.39 or newer. |

[windows-amd64-setup]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-windows-amd64-setup.exe
[windows-arm64-setup]: https://github.com/ptweezy/buttercandy/releases/latest/download/buttercandy-windows-arm64-setup.exe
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
installed it: saved or unpacked anywhere you can write to, with the Windows
installer, dragged to Applications, or with the Homebrew cask.

With the cask, `brew upgrade` works too, and the two never undo each other:
Homebrew reads the version of the app you have, upgrades it if it is behind,
and leaves it be if buttercandy has already updated itself. A copy the
Windows installer put in place does the same for Windows: when it updates
itself it corrects the version Installed apps shows, so nothing there, winget
included, takes it for an old one.

A copy a package manager owns (Scoop, a Linux distribution, Nix) is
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
| `P` | New colors from the palette |
| `-` `=` | React less / more to the music |
| `K` | Show the key: which voice is which color, and what is playing |
| `I` | About the preset on screen: what it is, and where the idea came from |
| `E` | Show the ear readout: what the analyzer believes of the song |
| `C` | Auto-cycle presets |
| `↑` `↓` | Volume (the system's, while listening) |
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

The panels that `K`, `I`, `E`, `Q` and `?` open can be dragged anywhere in the
window, by any part that is not a button or a track. The one opened or touched
last is on top. While the pointer is on a panel, an × on its corner closes it,
as its key does. A panel stays where you put it, even after a restart. When
the window changes size, a panel in a corner stays in that corner, and any
other keeps its place in proportion. A double click puts a panel back in its
usual place. There, the ear readout hides while the queue, the settings or the
palettes are open over it.

The volume slider, the mute button and `↑` `↓` set how loud buttercandy plays
a file or the demo. While it listens to system audio or the microphone it
plays nothing itself, so they show and set the system's volume instead, the
same one the system's own slider and the keyboard's volume keys move.

Settings (preset, palette, extended colors, volume, sensitivity, reactivity,
glow, auto-cycle, graphics quality, target frame rate, where the panels are,
updates) are saved to the platform config directory, e.g.
`%APPDATA%\buttercandy\settings.json`.

*Extended colors*, in the palette picker, is how far the colors may go from
the palette's own. Off, the picture has those and no others. At 100% it has
everything that still goes with them, and at the default 50% it stays nearer
home. The row of beads below the slider shows the colors in play, and the die
beside it, like `P`, makes others.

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

On all three, when the system begins to play through another device (you plug
in headphones, say), buttercandy goes on listening there. The exception is a
device on a Mac that also has inputs, such as an audio interface: only those
can be heard, so buttercandy stops and says so, and listens to them only if
you ask for system audio yourself.

### Command line

```text
buttercandy [options] [files or folders...]

  --preset <id>        start on a preset
  --palette <id>       start with a palette
  --extend <0..1>      how far the colors may go from the palette's own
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
`palette`, `settings`, `genres`, `help`, `drop`, `key`, `about`, `ear`),
`--oldest` draws it as the oldest system buttercandy runs on has it,
`--place key=600,200` opens a panel (`key`, `about`, `ear`, `queue`, `help`)
as if it had been dragged there, `--skip` and `--seconds` choose the moment,
`--silent` renders the idle animation, and `--track song.flac` renders to a
sound file of yours instead of the demo.
`--sheet 3x2 --every 0.8` saves a contact sheet of successive frames,
`--sheet palettes` the same moment in every palette, `--sheet sets` in twelve
of the sets of colors made from the palette (`--set 7` wears the seventh), and
`--sheet presets` in every preset of the chosen preset's genre; a name ending
in `.jpg` saves a JPEG. `--logo-sheet logo.png` saves the logo at every size
it is used, and `--icon icon.png --size 512x512` the app icon alone (`--tile`
puts it on the rounded tile of the macOS icon). `--dmg-background bg.png`
saves the picture behind the macOS disk image's window (`--scale 2` for the
Retina copy), laid out by [packaging/macos/dmg.json](packaging/macos/dmg.json).
`buttercandy --help` lists everything.

A shot hears the music as the app plays its demo track, with the hits known a
moment ahead, except that no song is said to begin unless the ear readout is
drawn (`--ui ear`). `--hear` has it heard as the app hears it from one of its
sources:

- `--hear demo`: exactly as the app plays the demo.
- `--hear file`: as the app plays a file, which it hears through beside the
  music, some twenty times faster than it plays (`--survey-speed`, or `done`
  for a file heard through before it plays). The beat is known once that finds
  it, and the kinds of part once it has heard the whole file. Nothing is known
  past the file's end, and a shot plays silence after it, where the app goes
  on to the next file, or to the same one again.
- `--hear live`: as the app hears system audio, knowing nothing ahead and
  telling a new song by ear. Where the music is exactly silent for a second
  and a half or more, its player is taken to have stopped, and nothing comes
  at all. A shorter silence is the music's own, and comes with it.
- `--hear mic`: as the app hears a microphone, which is the same but that
  every silence comes.

Every frame is given its music at once, never in the larger pieces a sound
device can give. And a shot starts with its music, as an app that was only
just opened does. One that is open already has turned its ear up in the quiet
before a song, and hears the song's first three seconds as louder: to see a
song begin there, put eight seconds of silence before it.

`--warm` lets the presets that have a driver hear the skipped music too;
Marcus's Duel and Refrain hear all of it in the app, so shots of them want it
at any `--skip`. It warms the drivers only, not the picture's clock or what a
preset's picture keeps from one frame to the next.

`--trace ear.tsv` writes down what the ear believed every `--trace-every 0.05`
seconds of the music, skipped or not: the readout's values, what it sensed
beyond the beat, the notes and the form, and the driver's own numbers.
`--unknowing` senses nothing beyond the beat, the notes and the form, to show
what a preset draws without it, and `--sense ear.tsv` takes that from a trace
written before instead. Each row holds until the music's time comes to the
next, so a trace to be played back wants `--trace-every 0`, a row for every
frame. `--sense` also takes a table made up like a trace: a column `t`, in
seconds, one for each value it gives, and `knows`, which tells the drivers
that ask which of them are known (the bits in
[sense.rs](src/audio/sense.rs), in hexadecimal).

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
          to come              spectrogram       (every 5 ms of the music)
                  │                                 │
                  └──────────────────┬──────────────┘
                                     v
   preset (HDR, feedback) -> bloom -> composite -> blurred backdrop
                                                    v
                                     blit + interface -> screen
```

| Path | What lives there |
| --- | --- |
| `src/audio/` | The engine (`mod.rs`), listening to the system or a microphone (`listen.rs`), decoder thread and seeking (`player.rs`, with `id3.rs` for the ID3 tags symphonia will not read), polyphase resampler, FFT, analysis (`analysis.rs`, with the drum net in `drums.rs`, the beat and the bars in `grid.rs`, the song's form in `form.rs`, the kind of beat in `feel.rs`, the phrases in `phrase.rs`, the chord, the key and their pull in `harmony.rs`, `key.rs` and `pull.rs`, the net that weighs up the song in `mind.rs`, and the nets that follow the song's fingerprint, its beat, its chords, its parts and who is heard in `net.rs` and `who.rs`, all from the looks of `looks.rs`; `ear.rs` gathers what is believed for the readout), the scorer that hears files and the demo ahead (`ahead.rs`), the survey that hears a whole file as it is loaded (`survey.rs`) and finds its beats and bars (`whole.rs`) and its parts (`parts.rs`) in the whole of it, demo synth, the lock-free buffers and the system's own volume (`volume/`, one file per system). Also what the analyzer is measured with: a test band (`band.rs`) and its judge (`judge.rs`), the made-up kits the drum net is taught on (`kit.rs`, `train.rs`), the scoring against marked recordings (`real.rs`, and `changes.rs` for one song following another), and what writes out the music as the nets are taught it (`teach.rs`). |
| `teach/` | The scripts that teach the nets, with PyTorch; not needed to build or run buttercandy. See [teach/README.md](teach/README.md). |
| `src/gfx/` | wgpu setup, the visualizer pipeline (`renderer.rs`), the preset table and each preset's story (`about.rs`), preset drivers and all WGSL (`shaders/`). |
| `src/ui/` | The UI toolkit (`mod.rs`), text shaping and glyph atlas, icon and logo rasterizers, its renderer, and the interface itself (`view.rs`), with the panels that can be moved about (`panels.rs`). |
| `src/palette.rs`, `src/family.rs`, `src/colors.rs` | The palettes, the colors made to go with them, and which of those are worn when. |
| `src/stage.rs` | Analysis + visualizer + interface, shared by the app and headless mode. |
| `src/app.rs` | Window, input, playlist and actions. |
| `src/shot.rs` | Headless rendering. |

The audio callbacks never wait for a lock, block or allocate: samples cross
threads through atomics-backed ring buffers (`src/audio/ring.rs`).

When a file is loaded, a second analyzer on a thread of its own hears it
from end to end, some twenty times faster than it plays
(`src/audio/survey.rs`), and writes down its beats, its bars, where it goes
from one part to another and where the beat comes back. The beats and the
bars are found in the whole of what has been heard (`src/audio/whole.rs`),
by a net that hears each moment with the nineteen seconds either side of
it: first twenty seconds in, again each time twice as much has been heard,
and for good at the file's end. At the end the song's parts are told again
from the whole of it, by another such net (`src/audio/parts.rs`): where the song goes
over from one part to the next and which kind of part each is (a verse,
a chorus...), and by what each stretch sounded like, which are one part
come round again. The picture reads that against where in the
file the sound it has just heard lies, so it has the song's time from the
first second and after every seek, and knows what is coming. The demo,
system audio and the microphone have no survey and are heard only as they
sound.

A palette is five to seven colors in a loop and one for each voice, and
buttercandy makes the rest (`src/family.rs`). It measures how light, how
strong and how pure the palette's colors are and which hues they have, in a
color space where equal steps look equal (Oklab), and moves them about inside
that: a little lighter or deeper, richer or paler, and round the hues only as
far as the palette goes itself. So pastels stay pastel, neons never turn
pastel, embers never turn green and Noir stays gray. A voice's shades are
never more than half as far from its own color as from any other voice's, so
a hit always says whose it is.
Any two sets can be mixed, and every mixture fits as well as they do, so one
part's colors turn into the next one's without passing through a wrong one
(`src/colors.rs`).

### Writing a preset

A preset is one WGSL file defining

```wgsl
fn scene(uv: vec2f) -> vec3f   // linear HDR color; values above 1 bloom
```

`src/gfx/shaders/preset_header.wgsl` documents what it can use, and the
contract every preset follows: **the five voices**. Each voice has a color
(`voiceCol(KICK)`, and `kickCol(k)` for the shade of it that hit `k` has to
itself), a motion (`kickEnv(k)`, `snareEnv(k)`, `hatEnv(k)`,
`noteEnv(k)`, `uBassLine`, `uPitch`) and a place, and whatever a voice sets
off is drawn in its color, with its motion, in its place. `pal(t)` is for
the scenery, and `palOf(t, who)` for scenery that comes in crowds: the same
color as each one of them wears it. The palette is made over for each part of
a song, so ask for a color by its place in it and not for "the pink". Also
there:

- the sound as pictures: `spec(x)`, `wave(x)`, `peak(x)`, the spectrogram via
  `histRow(x, row)`, and `chroma(i)` for the twelve pitch classes;
- per hit of each drum voice: a count to seed randomness, the ages of the
  last four hits (so a ripple knows how far it has traveled, and the one
  before it fades out rather than vanishing) and how hard each was;
- per note of the tune, its pitch as well: `noteHeight(k)`, where it sits
  from low to high, and `noteClass(k)`, which note of the scale it is;
- the grid the music is played on: `uTempo`, `uBeatPhase`, `uBarPhase`,
  `uBars`, `uBeatOfBar`, `uMeter` (three or four beats to the bar) and
  `uLock`, how sure of it the analyzer is;
- the form of the song: `uPart`, a number for the part that is playing,
  which is the same each time the part comes round; `uPartN` and `uPartAge`,
  how many changes of part there have been and how long since the last;
  `uBuild`, how much the music is building up; `uDropAge` and `uDropN`, the
  beat coming back after a break; and, when the music is a file, `uPartIn`
  and `uDropIn`, the seconds until the next change and the next drop;
- the phrase: `uPhrase`, which bar of a line of eight is playing, how sure
  the lines of four and of eight are, and the seconds to the next line;
  `uPhrases`, how many lines of eight have gone by; and `uPartFor`, how long
  the part has been playing;
- another song: `uSongN`, how many songs have begun, and `uSongAge`, how
  long ago this one did. A song begins with its file, with the first sound
  after a long silence, and where the music plainly becomes other music;
- the pull of the harmony: `uTension`, how far from home the chord is, high
  on the dominant and beyond the key; `uChordNext`, how likely the chord is
  to change on the coming beat; `uSurprise`, how unexpected the last change
  was; and `uKeyAge`, how long ago the key changed, with the key before it
  and the step from that;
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
which also says which genre it belongs to, and its story to
`src/gfx/about.rs`: what the picture is, and where the idea came from, which
the `I` key shows beside it.

A fractal goes in the Fractals genre, whose presets also get
`src/gfx/shaders/fractal.wgsl` (to render one from a file, name any fractal
with `--preset` so that the file gets it too): the genre's rules (depth is pitch; a hit
lights the shape and never bends it; everything falls inward) and the helpers
that place the voices the same way in all of them. A diagram goes in the
Diagrams genre, whose presets get `src/gfx/shaders/diagram.wgsl` in the same
way: its rules (position is data; the paper is quiet, and fades when there
is nothing to measure) and a dot-matrix font for the few labels a diagram
has.

A shader has 32-bit floats and no memory. A preset that needs more can have a
*driver* (`src/gfx/driver.rs`): a piece of Rust that runs once a frame and
hands the shader forty numbers and a table. Jawbreaker's
(`src/gfx/jawbreaker.rs`) finds the miniature copies of the set to fall to
and works their orbits out in 64 bits. Most of the Diagrams have one, to
remember what a shader cannot: Groove's keeps the last sixteen bars of hits,
Loom's follows partials from moment to moment, and Refrain's keeps six
minutes of the music's summary, which it goes on hearing while another
preset is on screen. The driver of Marcus's Duel (`src/gfx/duel.rs`) plans its
fight a moment ahead, so that each blow lands on the hit it was struck for: a
hit the score holds when the song is played here (`src/audio/ahead.rs`), and
otherwise one it foresees from the patterns of the drums it learns with
`src/gfx/conductor.rs`. It picks each blow from a library of moves
(`src/gfx/kata.rs`) and poses two jointed figures (`src/gfx/figure.rs`) so
that the limb a blow is struck with arrives on the hit. It is also the first
to act on a song's beginning: when the count of songs goes up
(`analysis.form.songs`) the two stop and bow to each other before they fight
on. And since it plans ahead of the music, it asks whether a song is awaited
(`Grid::expects`: a file has been loaded, or nothing has sounded for a
second), and throws nothing for what will be a song's first sounds.

A preset can also keep hidden state (`stateful` in the preset table). Instead
of `scene` it defines `state`, four numbers a pixel that are kept from frame
to frame and never shown, and `show`, which makes the picture from them in a
second pass. Jawbreaker keeps where each pixel lies in the set, which is slow
to work out and does not depend on the music, and paints the voices over it
afresh every frame.

## Tests

```bash
cargo test
```

covers the DSP (FFT, resampler, onsets, chroma, the synth), the player thread
end to end (load, sample-accurate seek, end of stream, and the score it hears
ahead lining up with what plays), file-name parsing, the icon rasterizer,
Jawbreaker's dive (its 32-bit loop against plain 64-bit iteration), and
validates every shader with naga, all without a GPU or an audio device.

The analyzer is also scored, by tests that run only when asked for:

```bash
cargo test --release scoreboard -- --ignored --nocapture
```

hears a test band of twelve made-up songs whose every hit, note, beat and
chord is known (`src/audio/band.rs`) and says how much of each it heard,
how late and how steadily; `BUTTERCANDY_FPS=60,144,240` hears them as
displays of those frame rates do. `real_drums`, `real_beats` and
`real_songs` score it the same way against recordings that people marked by
hand. `song_changes` plays those recordings one after another in every
way a song follows a song (played on, faded, skipped, cut, sought, paused)
and says how many of the changes were told, how soon, and how many songs
were told where none began. Those are not in the repository:
`src/audio/real.rs` says which they are and where it looks for them, and a
set that is not there is skipped. Both nets are taught by the scripts in
[teach/](teach/README.md).

Any of these can hear the music as it reaches the app from elsewhere, made
in code (`src/audio/capture.rs`): `BUTTERCANDY_CAPTURE=living` plays it
through a Bluetooth speaker in a living room into a laptop's microphone,
`system` hands it over as a system's own audio, and the file names the
rest. The tests in `src/audio/trials/capture.rs` hear it as it is lived
with: songs one after another with talk, ads, pauses and notification
sounds in between.

## Releases

One workflow, [release.yml](.github/workflows/release.yml), does both jobs.
Every push and pull request is formatted, linted, tested and built into the
same downloads a release ships, and the Windows installer is installed and
removed again on both of its architectures. A release is that run plus a tag
and a GitHub Release, and happens only when:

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
`ptweezy/homebrew-tap` on to its disk image. With a `WINGET_TOKEN` secret,
each release is also sent to winget, as a pull request to
`microsoft/winget-pkgs` for the package `ptweezy.buttercandy`, which runs the
Windows installer.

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
