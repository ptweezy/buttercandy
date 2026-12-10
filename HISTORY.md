# History

## 1.0.3

- A fifth genre, Automata: machines that play the music in front of you, so that what plays a hit is seen on its way and lands on the hit. When the song is a file or the demo track, played by buttercandy, the machine hears it three seconds before you do and sends something for every hit. From system audio or the microphone, which can only be heard as they play, it learns the patterns of the drums as the song goes, each as it repeats every beat, bar, two bars or four, and sends for the hits it foresees; a hit it could not foresee, a beater plays at once.
  - Orchestrion is a brass clockwork band on a mirror-black stage at a night concert, under a curtain lit in a color that glides with the chords. Cannons throw balls onto a copper kettledrum, a snare and a ring of cymbals, each timed to land on its hit, with a dotted line of light running ahead of it, and swing to where the snare and the hats sit between the speakers; the hits to come turn on a pinned barrel. Hammers play the tune's notes on a marimba that winds round the tower, and on the off-beat after each note a carriage on the funnel's rim spits a ball up onto that note's bar, to ring it again a beat or two later; its ladle feeds it, scooping balls as they roll round the funnel's edge. An organ lights the chord with a crown on the key, a long fretted bass rings with the bass line, and every ball is solid steel: spent balls bounce into a funnel, knock into one another as they spiral down it, ride a lift up the glass column to the globe that feeds the cannons, and when the globe is full run down round the column and out along a chute into the funnel's edge, to circle it past the carriage. The camera holds one view of the whole machine, looking down onto both drums and into the funnel. Drag the picture to look round the machine, and turn the wheel to move nearer; a while after you let go, the camera turns back to its view.
- The analyzer hears the tune's notes far more often. It used to listen for a note as it listens for a drum, as a burst of new sound in the middle of the spectrum, and so missed nearly every note played under a held chord. Now a note is new partials arriving, each measured against all that sounded within a vibrato's reach of it a moment before: a note that wavers is still one note, a chord struck at once is one, and a sound pumped by a sidechain brings none. On the demo track it hears about a sixth of the arpeggio's notes under everything else, where it heard almost none, and over half of them with the tune alone, so every preset that answers each new note of the tune does so all through a song.

## 1.0.2

- A third genre, the Diagrams: five presets in which where a thing is in the picture is a measurement of it, so the music can be read off the screen as well as felt.
  - Groove draws the beat as a spiral, one turn a bar, with every hit where it fell in the bar.
  - Tonnetz draws the harmony on the neo-Riemannian lattice: the chord sounding, the path the progression takes, and the key.
  - Loom weaves the partials of the sound into cloth, the tune and the bass as the warp and the drums as the weft.
  - Soundstage shows where each sound is between the speakers, pitch by pitch.
  - Refrain draws the shape of the song so far as arches joining each stretch of it to its returns.
- The analyzer hears more: the tempo, the beat and which beat of the bar it is; the chord and the key; and the stereo image, how wide it is, which way it leans, and where each pitch sits.
- A fourth genre, Liquidic, of presets that keep a record of the song: each voice works one tool of a real craft, and what it leaves stays until what is played next pushes it aside.
  - Taffy is now Suminagashi, after the Japanese art of floating ink, and moves in from the Classics.
  - Light Show presses colored oil between glass dishes on an overhead projector.
  - Ink Drop sends glowing ink down through a tall tank of water in vortex rings.
  - Watercolor paints with a harmonograph, a brush for each voice, on paper that stays wet for a while.
- Clicking the B in the top-left corner stops what is playing and goes back to the landing screen. The queue stays, so Space plays it again.
- Check now, on the version line in the settings, looks for a new release at once and says what it found, whether *Update automatically* is on or not.
- The genre button opens a list of the genres, so that any genre is one click away instead of a trip around all of them. `G` still steps to the next genre. Liquidic now comes first, and the Classics last.

## 1.0.1

- buttercandy runs on macOS 11 and later; 1.0.0 needed macOS 14.2. Capturing system audio needs macOS 14.6 or newer: on an older Mac the System audio card stays in place, dimmed, saying what it needs, while music files, the demo track and the microphone all work.
- buttercandy is on Homebrew: `brew install --cask ptweezy/tap/buttercandy`. `brew upgrade` and the app's own updates work together, and `brew uninstall --zap buttercandy` also removes its preferences and saved window state.
- The macOS disk image was updated.
- A button that can't be used still shows its tip when the pointer rests on it, saying what it does or why it can't be used.
- New command-line options: `--oldest` draws the interface as the oldest supported system shows it, with what that system lacks dimmed, and `--dmg-background` saves the picture behind the disk image's window.

## 1.0.0

Initial release with 17 themes.
