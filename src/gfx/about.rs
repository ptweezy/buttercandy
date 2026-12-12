//! What each preset is, and where the idea for it came from. The I key opens
//! a sheet that tells the story of the preset on screen; the README says
//! only what each genre is, and the detail lives here.

/// The story of one preset.
pub struct About {
    pub id: &'static str,
    /// What the picture is, in a sentence or two.
    pub what: &'static str,
    /// Where the idea comes from: the craft, the mathematics or the history
    /// behind it, in a short paragraph.
    pub from: &'static str,
}

/// The story of preset `id`. Every built-in preset has one; a preset loaded
/// from a file may not.
pub fn of(id: &str) -> Option<&'static About> {
    STORIES.iter().find(|a| a.id == id)
}

/// In the order of `PRESETS`.
const STORIES: &[About] = &[
    About {
        id: "suminagashi",
        what: "Floating ink on a dark bath, carried on a slow current. Whatever the music plays \
               lands as ink and stays, so the bath keeps a record of the song.",
        from: "Suminagashi, “floating ink”, is the Japanese art of marbling paper, centuries \
               old. Ink is touched onto still water, pushed into rings by drops of something \
               that repels it, swirled with a breath or a fan, and lifted off onto a sheet of \
               paper. Here the music is the marbler, and each voice works one of its tools.",
    },
    About {
        id: "light-show",
        what: "Colored oil and water squeezed between glass dishes on an overhead projector, \
               pressed and swirled in time with the band, and thrown up on a dark wall.",
        from: "The liquid light shows of the 1960s, played live behind the bands at psychedelic \
               concerts by artists who worked overhead projectors like instruments. Oil and \
               water never mix, and surface tension keeps every body of oil round and apart, so \
               the wall becomes a record of who played.",
    },
    About {
        id: "ink-drop",
        what: "Fluorescent ink dropped into a tall tank of still water, seen from the side \
               through the glass and glowing under a black light.",
        from: "A drop of ink in water does not simply sink: it rolls up into a vortex ring, a \
               spinning doughnut of dye that sinks and spreads like a jellyfish. Rings dropped \
               on the same spot leapfrog, the one behind narrowing and slipping through the one \
               ahead, as Hermann von Helmholtz worked out in 1858. Left alone, the ink settles \
               into thin layers.",
    },
    About {
        id: "watercolor",
        what: "A harmonograph with a brush for each voice, painting on watercolor paper under a \
               desk lamp. The paint stays wet for a while: it beads, runs down the board, blooms \
               where wet meets damp and dries with a dark rim.",
        from: "The harmonograph is a Victorian drawing machine: swinging pendulums move a pen, \
               tracing the curves Jules Lissajous showed with light and tuning forks. The ratio \
               of the swings shapes the figure, as the ratio of two pitches makes their \
               interval: a fifth draws a clean closed figure, a semitone a knot. The paint \
               follows what research has found about real watercolor, down to the dark rim a \
               coffee stain dries to.",
    },
    About {
        id: "jawbreaker",
        what: "A real dive into the Mandelbrot set, a hundred thousand million times deep at a \
               stretch, drawn as a jawbreaker cut open: layer inside layer round the set, in \
               carved relief. Each fall ends at a tiny copy of the whole set, and the next \
               begins from it.",
        from: "The Mandelbrot set, named for Benoit Mandelbrot, comes from one short rule, \
               z² + c, and its edge never runs out of detail: copies of the whole set sit along \
               it at every scale. Diving that deep takes more precision than a graphics card \
               has, so the dive works out one path through it in 64 bits and draws each pixel \
               as its small difference from that path, as K. I. Martin showed in 2013.",
    },
    About {
        id: "gumball",
        what: "Glass sweets packed for ever: wherever three touch, another sits in the gap \
               between them, and every one big enough to see into holds the whole packing \
               again.",
        from: "An Apollonian gasket, after Apollonius of Perga, the Greek geometer who asked, \
               around 200 BC, how to draw the circles that touch three given ones. This one \
               grows from a spiral chain of balls that H. S. M. Coxeter described in 1968, \
               every four neighbors touching, so a turn and a step inward bring back the same \
               picture and the fall never ends.",
    },
    About {
        id: "gingerbread",
        what: "A flight down a hall with no end, its pillars and vaults made of chains of \
               pearls, themselves made of chains of pearls.",
        from: "The hall is one small rule applied over and over: fold space into a box as a \
               mirror would, then turn the inside of a sphere inside out. Tom Lowe found the \
               rule in 2010 and called what it makes the Mandelbox; this form of it, known as \
               pseudo-Kleinian, came out of work by Theli-at and Knighty on Fractal Forums a \
               year later.",
    },
    About {
        id: "lollipop",
        what: "A swirl of boiled sugar with no bottom: ropes of candy wind in for ever round one \
               point, tighter or looser as the harmony changes.",
        from: "A Julia set, after Gaston Julia, who studied these shapes in 1918, decades before \
               anyone could draw one: the points that the rule z² + c never flings away. Seen \
               from one of the points it leaves in place, the whole picture is two arms winding \
               in without end, so the fall into them is exact. The harmony picks the c.",
    },
    About {
        id: "humbug",
        what: "Five striped boiled sweets drawn out to a single point, and a fall into that \
               point for ever. Each sweet belongs to one voice, and grows while that voice \
               plays.",
        from: "Newton's method finds where a function is zero by guessing and improving the \
               guess. Started from every point of the plane, it splits the plane into basins, \
               one for each answer, with borders where every basin meets every other: a puzzle \
               Arthur Cayley posed in 1879. Striped, the basins are humbugs, the old British \
               boiled sweets.",
    },
    About {
        id: "rock-candy",
        what: "A fall between clear sugar crystals with no end to it: every crystal has smaller \
               ones grown round it, and smaller ones round those.",
        from: "The crystals come from a kaleidoscopic iterated function system, the rule Knighty \
               shared on Fractal Forums in 2010: mirror space across planes, turn it, enlarge it \
               and shift it, again and again. Rock candy is sugar left to crystallize on a \
               string, and it grows the same way, crystal on crystal.",
    },
    About {
        id: "pearl",
        what: "Strings of pearls on the dark, each strung with smaller strings, winding down a \
               spiral that has no end.",
        from: "The limit set of a Kleinian group, from the book “Indra's Pearls” by David \
               Mumford, Caroline Series and David Wright (2002): two simple maps of the plane, \
               combined in every way they can be, pile up on endless chains of touching \
               circles. The book is named for Indra's net, an old Buddhist image of a net with a \
               jewel at every knot, each reflecting all the others.",
    },
    About {
        id: "groove",
        what: "The rhythm written down where it fell in the bar, on a spiral that turns once a \
               bar, like the groove of a record played from the inside out.",
        from: "A groove repeats, so drawn round a circle a bar at a time it lines up into \
               spokes: a kick on every beat makes four of them, and swing shows as the \
               off-beats leaning late. The last sixteen bars wind in toward the middle, so a \
               steady groove draws straight lines and a fill breaks them.",
    },
    About {
        id: "tonnetz",
        what: "The harmony as a walk across a lattice of notes, where every triangle is a major \
               or minor chord and chords that share two notes share an edge.",
        from: "Leonhard Euler drew the Tonnetz, the “tone network”, in 1739, and Hugo Riemann \
               took it up in the 19th century. Music theorists use it to show why some changes \
               of chord feel close and others far. Here the chord sounding is a pane of light, \
               the progression a path across the lattice, and the key's own chords are shaded.",
    },
    About {
        id: "loom",
        what: "Every sound taken apart into its threads and woven into cloth: the partials of \
               each note run along it as the warp, at their pitch, and the drums are woven \
               straight across as the weft.",
        from: "A note with a pitch is a stack of pure tones, its partials, and Hermann von \
               Helmholtz showed in 1863 that their mix is what makes a flute sound unlike a \
               violin. Loom follows each partial from moment to moment as it comes off the reed. \
               Noise has none to follow, so it leaves only lint.",
    },
    About {
        id: "soundstage",
        what: "Where each sound is between the speakers. The listener sits at the bottom, facing \
               up, and every pitch is drawn where its sound comes from.",
        from: "Alan Blumlein invented stereo in 1931 so that a sound could seem to come from \
               anywhere between two speakers, and recording engineers call the space it makes \
               the soundstage. A sound placed in one spot is a sharp point of light; one that \
               comes from everywhere at once, a reverb or a wide pad, is a haze.",
    },
    About {
        id: "refrain",
        what: "The shape of the song so far: each stretch of it that comes back is joined to its \
               return by an arch, so a chorus heard three times is joined three ways.",
        from: "After Martin Wattenberg's “The Shape of Song”, which drew whole pieces of music \
               as arches joining each passage to its repeats. Here the arches grow as the song \
               is heard, and under the line a lane for each voice shows what it did.",
    },
    About {
        id: "duel",
        what: "Two stick figures of light fight in a dark cube walled with facets. Every blow \
               lands as its drum sounds, and every eight bars the room rolls a quarter turn \
               while the two are in the air. When a song begins, they stop and bow to each other \
               before they fight on.",
        from: "Made with Marcus: the first of the Collaboration presets, which are made with \
               friends and named for them. A blow has to be wound up before its drum sounds, so \
               the fight is planned ahead. A song played here is heard three seconds early; \
               music from elsewhere is learned as it plays, its drum patterns foreseen.",
    },
    About {
        id: "skyline",
        what: "The spectrum as a city at night, standing on water under an aurora, with the \
               skylines of the last few seconds receding behind it.",
        from: "The bar graph of a spectrum analyzer, the classic picture of music on hi-fi \
               systems and early media players, built up into a city: each bar a tower, its \
               peak a beacon on a spire, and the moments before it rows of darker skylines \
               gliding to the horizon.",
    },
    About {
        id: "corona",
        what: "A star whose anatomy is the music: a molten disc with a corona of fine hair \
               streaming off it on the wind.",
        from: "The Sun as solar observatories see it: prominences arching over its edge, flares, \
               and mass ejections that throw shock fronts out through the corona. Each is given \
               to one part of the music, and the wind carries off whatever the star throws.",
    },
    About {
        id: "wormhole",
        what: "A winding tunnel tiled with the spectrogram. Each ring of tiles is a moment of \
               music, born at the far end and flying past the camera.",
        from: "The tunnel is a classic of the demoscene, where programmers showed off real-time \
               graphics set to music. Here it is a real tube of glass slabs standing off its \
               wall, and time is depth: what you hear now is at the far end, and what you heard \
               four seconds ago rushes past.",
    },
    About {
        id: "synthgrid",
        what: "A wet neon highway through mountains made of sound, under a striped sun. The land \
               is the spectrogram, rolling in from the horizon.",
        from: "The look of 1980s album covers and arcade games, revived by synthwave: a glowing \
               grid, a sunset in bands, wireframe mountains. Here the mountains are the last few \
               seconds of sound, and the sun is the kick: when the kick drops out, it goes into \
               eclipse.",
    },
    About {
        id: "ribbon",
        what: "An oscilloscope whose trace is left behind as a tunnel of rings: every drum hit \
               freezes the wave, which peels off as a ribbon in that drum's color and flies \
               past.",
        from: "The oscilloscope draws a sound's wave as it happens, and was one of the first \
               pictures of music on a screen. Ribbon keeps what it draws: the rings in the \
               tunnel are the real waves of the last few hits, so their spacing is the rhythm.",
    },
    About {
        id: "kaleido",
        what: "Neon line-work folded through a tunnel of kaleidoscope dials, each with its own \
               number of mirrors.",
        from: "David Brewster patented the kaleidoscope in 1817: mirrors set at an angle fold a \
               few bits of glass into a whole symmetric picture. Here there are twelve dials, \
               one for each step round the circle of fifths, so a change of chord flies the view \
               to another dial and the symmetry follows the harmony.",
    },
    About {
        id: "sprinkles",
        what: "Falling through a jar of sweets under a macro lens: balls, stars, sugar and rods \
               drift toward the camera through a very shallow depth of field.",
        from: "Macro photography of candy, where only a sliver of the scene is sharp and \
               everything else melts into bokeh, each highlight spread into the shape of the \
               lens's aperture. The lens racks from one sheet of candy to the next as they \
               fall.",
    },
    About {
        id: "gumdrop",
        what: "A sugared jelly sweet on a black mirror, inside a curtain of light that is the \
               spectrum.",
        from: "A sweet as both lens and lamp: light bends through the jelly, catches on the \
               sugar crust and shines from a filament inside, and the mirror doubles it all, so \
               everything seen on it, in it or through it is the sound. In a breakdown the \
               sugar dissolves and the sweet slumps into clear glass; as the music returns it \
               stands up, frosted again.",
    },
    About {
        id: "sugarplum",
        what: "A tree that branches the way sound does: the trunk is the lowest octave, and it \
               forks once for every octave up, so the twigs are the highest notes.",
        from: "An octave is a doubling of pitch and a fork is a doubling of branches, so nine \
               forks hold the nine octaves buttercandy hears. Follow a branch outward and you \
               pass the same note in every octave above it: each note of the scale owns a \
               sector of the crown, and a chord lights as many sectors as it has notes.",
    },
    About {
        id: "cats-eye",
        what: "A glass marble ruled with fine lines, turning slowly in the dark. The drums \
               light it: wedges of light sweep across it, and crosses flare out to its rim and \
               cool to embers.",
        from: "It is modeled on a short clip of another visualizer: the marble's lens, its \
               ruling and which sound draws which figure were measured off the clip, frame by \
               frame, against the clip's own sound. The marble works as a lens does: the flat \
               picture behind it is seen whole at its middle and again, turned inside out, \
               toward its rim, where red, green and blue bend apart and fringe every edge, as \
               they do in glass.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::presets::PRESETS;

    #[test]
    fn every_preset_has_its_story() {
        for preset in PRESETS {
            let about = of(preset.id).unwrap_or_else(|| panic!("{} has no story in about.rs", preset.id));
            for text in [about.what, about.from] {
                assert!(text.ends_with('.'), "{}: {text:?} does not end a sentence", preset.id);
                // A line of the source joined without its space, or with two.
                assert!(
                    !text.contains("  ") && !text.contains(".,") && !text.contains(",."),
                    "{}: {text:?} is joined badly",
                    preset.id
                );
            }
        }
        let ids: Vec<&str> = PRESETS.iter().map(|p| p.id).collect();
        let told: Vec<&str> = STORIES.iter().map(|a| a.id).collect();
        assert_eq!(
            told, ids,
            "the stories are not one to a preset, in the order of PRESETS"
        );
    }
}
