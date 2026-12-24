//! The colors in play: which set of the palette's family is worn, and when
//! it changes.
//!
//! Each part of a song has a set of its own ([`Set`]), made when the part is
//! first heard and kept until the song is over, so that a chorus that comes
//! round again comes back in its colors. One goes over to the next as a part
//! begins, by way of sets that fit as well as either. A new song starts new
//! ones, and so can a key, for the part that is playing.

use crate::audio::form::Form;
use crate::family::{Dice, Family, ROWS, Set, Texel};
use crate::palette::{PALETTE_TEXELS, Palette};

/// Seconds from one part's colors to the next one's, and to those the key
/// asks for.
const OVER: f32 = 2.4;
const ASKED: f32 = 0.7;
/// The texture is made anew at most this often while the colors are on their
/// way, in seconds: no eye sees the steps, and it need not be done for each
/// of 240 frames a second.
const EVERY: f32 = 1.0 / 45.0;
/// A new set is the one of this many that is least like the last few worn.
const TRIES: usize = 12;
const LATELY: usize = 4;
/// And of those whose two halves look at least this far apart, in Oklab.
/// Marcus's fighters wear one each.
const FACING: f32 = 0.12;

pub struct Colors {
    family: Family,
    /// How far from the palette's own colors these may be, 0..1.
    reach: f32,
    dice: Dice,
    /// What each part of this song wears, by its number, and which song
    /// that is.
    parts: Vec<Option<Set>>,
    song: f32,
    part: Option<usize>,
    lately: Vec<Set>,
    /// On the way from one set to another: how far, 0..1, and in how many
    /// seconds.
    from: Set,
    now: Set,
    to: Set,
    way: f32,
    over: f32,
    /// The texture's texels, whether its voices' rows and its set's rows are
    /// out of date, and seconds since those were last made.
    texels: Vec<Texel>,
    voices_old: bool,
    set_old: bool,
    since: f32,
}

impl Colors {
    /// The palette as it was written, until `set_reach` says otherwise.
    pub fn new(palette: &Palette) -> Colors {
        let set = Set::plain();
        Colors {
            family: Family::of(palette),
            reach: 0.0,
            dice: Dice::new(1),
            parts: Vec::new(),
            song: 0.0,
            part: None,
            lately: Vec::new(),
            from: set.clone(),
            now: set.clone(),
            to: set,
            way: 1.0,
            over: OVER,
            texels: vec![[0; 4]; PALETTE_TEXELS * ROWS],
            voices_old: true,
            set_old: true,
            since: EVERY,
        }
    }

    /// Another palette, worn the way this one is.
    pub fn set_palette(&mut self, palette: &Palette) {
        self.family = Family::of(palette);
        self.refresh();
    }

    /// How far from the palette's own colors the ones in play may be, from 0
    /// (its own and no others) to 1.
    pub fn set_reach(&mut self, reach: f32) {
        let reach = reach.clamp(0.0, 1.0);
        if reach != self.reach {
            self.reach = reach;
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        self.voices_old = true;
        self.set_old = true;
        self.since = EVERY;
    }

    /// Other sets than the last time, from here on.
    pub fn shuffle(&mut self, seed: u64) {
        self.dice = Dice::new(seed);
        self.parts.clear();
        self.lately.clear();
        self.part = None;
    }

    /// A fresh set for the part that is playing, which keeps it.
    pub fn another(&mut self) {
        let set = self.make();
        if let Some(part) = self.part {
            self.parts[part] = Some(set.clone());
        }
        self.go(set, ASKED);
    }

    /// `dt` seconds of the music that `form` tells of have gone by.
    pub fn step(&mut self, form: &Form, dt: f32) {
        if form.songs != self.song {
            self.song = form.songs;
            self.parts.clear();
            self.part = None;
        }
        if self.part != Some(form.part) {
            let first = self.lately.is_empty();
            self.part = Some(form.part);
            if self.parts.len() <= form.part {
                self.parts.resize(form.part + 1, None);
            }
            let set = match &self.parts[form.part] {
                Some(set) => set.clone(),
                None => {
                    let set = self.make();
                    self.parts[form.part] = Some(set.clone());
                    set
                }
            };
            // The very first is simply there.
            self.go(set, if first { 0.0 } else { OVER });
        }
        self.since += dt;
        if self.way < 1.0 {
            self.way = (self.way + dt / self.over).min(1.0);
            // Off softly, soon under way, and long in settling: the colors
            // turn with the music, not some time after it.
            let left = 1.0 - self.way * self.way;
            self.now = if self.way < 1.0 {
                self.from.mix(&self.to, 1.0 - left * left * left)
            } else {
                self.to.clone()
            };
            self.set_old = true;
        }
    }

    fn go(&mut self, set: Set, over: f32) {
        self.from = self.now.clone();
        self.to = set;
        self.over = over;
        self.way = 0.0;
        if over <= 0.0 {
            self.now = self.to.clone();
            self.way = 1.0;
            self.refresh();
        }
    }

    /// A set that is not like the last few.
    fn make(&mut self) -> Set {
        // Judged as they would look at a middling reach and at the widest,
        // whatever it is, so that the slider changes how far the colors go
        // and not which they are. (At either alone would not do: loops turned
        // all the way one way and the other are far apart at the first, and
        // the same at the second.)
        let look = |family: &Family, set: &Set| [0.5, 1.0].map(|reach| family.glance(set, reach));
        let worn: Vec<_> = self.lately.iter().map(|s| look(&self.family, s)).collect();
        let mut best = (f32::MIN, Set::plain());
        for _ in 0..TRIES {
            let set = Set::from(&mut self.dice);
            let seen = look(&self.family, &set);
            // The newest matters most.
            let unlike = worn.iter().rev().enumerate();
            let unlike = unlike.map(|(ago, was)| {
                let unlike = was[0].unlike(&seen[0]).min(was[1].unlike(&seen[1]));
                unlike * (1.0 + 0.35 * ago as f32)
            });
            let unlike = unlike.fold(f32::MAX, f32::min);
            let facing = seen[0].facing().min(seen[1].facing());
            let unlike = unlike * (facing / FACING).min(1.0);
            if unlike > best.0 {
                best = (unlike, set);
            }
        }
        self.lately.push(best.1.clone());
        if self.lately.len() > LATELY {
            self.lately.remove(0);
        }
        best.1
    }

    /// The palette texture's texels, if they are not what they were when
    /// this was last asked.
    pub fn fresh(&mut self) -> Option<&[u8]> {
        if !(self.set_old && (self.since >= EVERY || self.way >= 1.0)) {
            return None;
        }
        if self.voices_old {
            self.family.write_voices(self.reach, &mut self.texels);
            self.voices_old = false;
        }
        self.family.write_set(&self.now, self.reach, &mut self.texels);
        self.set_old = false;
        self.since = 0.0;
        Some(self.texels.as_flattened())
    }

    /// `n` of the colors in play, evenly round the loop and no two alike, in
    /// sRGB: for the interface to show.
    pub fn string(&self, n: usize) -> Vec<[f32; 3]> {
        self.family.string(&self.now, self.reach, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::Analysis;
    use crate::palette::PALETTES;

    fn form(songs: f32, part: usize) -> Form {
        let mut form = Analysis::new().form;
        (form.songs, form.part) = (songs, part);
        form
    }

    /// `seconds` of one part of a song, at 60 frames a second.
    fn hear(colors: &mut Colors, form: &Form, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            colors.step(form, 1.0 / 60.0);
        }
    }

    fn worn(seed: u64) -> Colors {
        let mut colors = Colors::new(&PALETTES[0]);
        colors.set_reach(0.5);
        colors.shuffle(seed);
        colors
    }

    #[test]
    fn a_part_that_comes_round_again_comes_back_in_its_colors() {
        let mut colors = worn(1);
        let (verse, chorus) = (form(1.0, 0), form(1.0, 1));
        hear(&mut colors, &verse, 5.0);
        let first = colors.now.clone();
        hear(&mut colors, &chorus, 5.0);
        let second = colors.now.clone();
        assert_ne!(first, second);
        for (part, was) in [(&verse, &first), (&chorus, &second), (&verse, &first)] {
            hear(&mut colors, part, 5.0);
            assert_eq!(&colors.now, was);
        }
        // Another song has a verse of its own.
        hear(&mut colors, &form(2.0, 0), 5.0);
        assert_ne!(colors.now, first);
        assert_ne!(colors.now, second);
        // And going back to the first is one more song.
        hear(&mut colors, &form(3.0, 0), 5.0);
        assert_ne!(colors.now, first);
    }

    #[test]
    fn the_part_keeps_what_the_key_gave_it() {
        let mut colors = worn(1);
        let (verse, chorus) = (form(1.0, 0), form(1.0, 1));
        hear(&mut colors, &verse, 5.0);
        let first = colors.now.clone();
        colors.another();
        hear(&mut colors, &verse, 1.0);
        let asked = colors.now.clone();
        assert_ne!(first, asked);
        hear(&mut colors, &chorus, 5.0);
        hear(&mut colors, &verse, 5.0);
        assert_eq!(colors.now, asked);
        // Pressed again before it has got there, it sets off from where it
        // is.
        colors.another();
        hear(&mut colors, &verse, 0.3);
        let between = colors.now.clone();
        colors.another();
        assert_eq!(colors.now, between);
        // And before anything was heard at all.
        let mut colors = worn(1);
        colors.another();
        hear(&mut colors, &verse, 1.0);
    }

    /// Every set is plainly another than those before it, in every palette.
    #[test]
    fn a_new_set_is_not_like_the_last_ones() {
        for palette in PALETTES {
            let mut colors = Colors::new(palette);
            let mut before: Vec<Set> = Vec::new();
            for _ in 0..40 {
                let set = colors.make();
                for reach in [0.5, 1.0] {
                    let look = |set: &Set| colors.family.glance(set, reach);
                    for (ago, was) in before.iter().rev().take(2).enumerate() {
                        let unlike = look(was).unlike(&look(&set));
                        let least = if palette.id == "noir" { 0.02 } else { 0.035 };
                        assert!(unlike > least, "{} at {reach}, {ago} before: {unlike}", palette.id);
                    }
                    let facing = look(&set).facing();
                    assert!(facing > 0.6 * FACING, "{} at {reach}: {facing}", palette.id);
                }
                before.push(set);
            }
        }
    }

    #[test]
    fn it_takes_as_long_at_any_frame_rate() {
        let (verse, chorus) = (form(1.0, 0), form(1.0, 1));
        let halfway = |fps: f32| {
            let mut colors = worn(1);
            colors.step(&verse, 1.0 / fps);
            for _ in 0..(OVER * 0.5 * fps).round() as usize {
                colors.step(&chorus, 1.0 / fps);
            }
            let half = colors.now.clone();
            assert!(colors.way < 1.0);
            for _ in 0..(OVER * 0.5 * fps).round() as usize + 1 {
                colors.step(&chorus, 1.0 / fps);
            }
            assert_eq!(colors.now, colors.to);
            colors.family.glance(&half, 1.0)
        };
        // (Rates that have a whole number of frames in the time, or nearly.)
        let at = halfway(60.0);
        for fps in [20.0, 30.0, 144.0, 240.0] {
            assert!(at.unlike(&halfway(fps)) < 0.002, "{fps}");
        }
    }

    /// The texture is made when something has changed, no oftener than it
    /// must be, and never left on the way.
    #[test]
    fn the_texture_is_made_when_it_changes() {
        let mut colors = worn(1);
        let (verse, chorus) = (form(1.0, 0), form(1.0, 1));
        let dt = 1.0 / 240.0;
        colors.step(&verse, dt);
        assert!(colors.fresh().is_some());
        let mut made = 0;
        for _ in 0..240 {
            colors.step(&verse, dt);
            made += colors.fresh().is_some() as u32;
        }
        assert_eq!(made, 0);
        for _ in 0..240 * 4 {
            colors.step(&chorus, dt);
            made += colors.fresh().is_some() as u32;
        }
        let most = (OVER / EVERY) as u32 + 2;
        assert!((most / 2..=most).contains(&made), "{made}");
        let last = colors.texels.clone();
        colors.refresh();
        assert_eq!(colors.fresh(), Some(last.as_flattened()));
        // At once for what the viewer asks for.
        colors.set_reach(0.7);
        assert!(colors.fresh().is_some());
        colors.set_reach(0.7);
        assert!(colors.fresh().is_none());
        colors.set_palette(&PALETTES[3]);
        assert!(colors.fresh().is_some());
        // With no reach it is the palette and nothing else, whatever is
        // played.
        colors.set_reach(0.0);
        let own = PALETTES[3].texels();
        assert_eq!(colors.fresh().unwrap()[..own.len()], own);
        colors.another();
        hear(&mut colors, &verse, 5.0);
        assert_eq!(colors.fresh().unwrap()[..own.len()], own);
    }

    #[test]
    fn the_same_seed_gives_the_same_colors() {
        let play = |seed| {
            let mut colors = worn(seed);
            for part in [0, 1, 0, 2] {
                hear(&mut colors, &form(1.0, part), 3.0);
            }
            colors.now
        };
        assert_eq!(play(7), play(7));
        assert_ne!(play(7), play(8));
    }
}
