//! The parts of a song heard whole. A file is heard through ahead of its
//! playing (survey.rs), and so its parts can be told from all of it: by a
//! form net that hears each moment with the nineteen seconds before it and
//! the nineteen after (`parts.bin`, a net that hears both ways: net.rs),
//! taught where real songs go over from one part to the next and which
//! kind of part each is (`teach/teach_parts.py`). Of every look it says
//! how near a change of part is, and how likely each kind of part is.
//!
//! The song goes over to another part where the first of those crests:
//! the highest crests first, as long as they stand high enough, and none
//! within six seconds of one taken. The stretches between the changes are
//! gathered into parts by how they sound (how the sound is spread over
//! the spectrum and over the twelve notes, each against the song's own),
//! the likest two groups at a time while they are alike enough; two
//! stretches side by side are never one part. And each stretch is the
//! kind of part the net held likeliest through it.
//!
//! On the hundred songs of the RWC Music Database (Popular Music), whose
//! sections the AIST Annotation marks, none of them taught on, it finds
//! seven in ten of the changes from one section to another to within
//! three seconds, and three in four of those it tells are a marked one:
//! as many as All-In-One finds, which hears the whole song at once and
//! each instrument apart. Two moments it tells as one part are one marked
//! section two times in three, more often than All-In-One's. The kind of
//! part, where the marks name one, is right four times in five, against
//! All-In-One's 85%: the net takes a verse for a chorus more often, above
//! all the verse that leads up to one, and so a verse is held a little
//! likelier than the net says (`LEAN`).
//!
//! The form that follows the music as it plays (form.rs) tells the parts
//! while the surveyor is still hearing the song; these take their place
//! once it has heard all of it.

use std::sync::LazyLock;

use super::form::KINDS;
use super::looks::{A_SECOND, BANDS, CLASSES, Look, WIDTH};
use super::net::{Follower, Net};

/// A change of part is told where the net's word that one is near (0..1)
/// crests at least this high, with no higher crest within `APART` looks;
/// but none in a song's first `BEGUN` looks, where what the net hears is
/// the song beginning (on the RWC songs, none of its crests there was a
/// change of part). Asked for this much, it told 74% of the changes of
/// half of those songs, and 71% of what it told were changes (F 71.1);
/// asked for 0.3, 64% and 78% (68.7). On the other half it told them a
/// little less well than the net before it, F 72.1 against 73.3. (It goes
/// with the net: this one's crests stand lower than those of the net
/// before it, which did best where 0.2 was asked, F 70.6.)
const LEAST: f32 = 0.1;
const APART: usize = 6 * A_SECOND;
const BEGUN: usize = 3 * A_SECOND;
/// A look's sound: how much there is in so many bands of the spectrum,
/// in bels against their mean, weighed so much; and in each note of the
/// scale, as a share of them all.
const SPREAD: usize = 4;
const SPREAD_WEIGHT: f32 = 0.5;
/// How alike two groups of stretches must sound to be one part: the
/// cosine of the two, each against the song's whole sound.
const ALIKE: f32 = 0.7;
/// A stretch the net holds likeliest to be a verse or a chorus is a
/// chorus only where it holds a chorus likelier than a verse by so much
/// (in logs). On the RWC songs the net takes a verse for a chorus far
/// more often than All-In-One does; leaning so far to a verse, the net
/// before this one named the kind of part rightly 81% of the time on the
/// songs this was chosen on and 79% on the others, where without it 77%
/// and 76%. (This one names it rightly 81% of the time on the first.)
const LEAN: f32 = 0.75;
/// The kinds of part a stretch is weighed between (as `form::KIND` has
/// them).
const VERSE: usize = 2;
const CHORUS: usize = 3;
/// The net was taught with this much silence laid before every song
/// (`teach/teach_form.py`): that is what a song beginning sounds like to
/// it, and how it knows an intro. So it is told as much before a song.
const LEAD: usize = 20 * A_SECOND;

type Sound = [f32; SPREAD + 12];

/// A stretch of a song between two changes of part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Where it begins, in seconds into the song.
    pub from: f64,
    /// Which part it is: 0 for the first heard, 1 for the next new one.
    pub part: usize,
    /// Which kind of part it is (one of `form::KIND`, never none), and how
    /// likely the net held that through it, on average (0..1).
    pub kind: usize,
    pub sure: f32,
}

/// The net, as it was taught (`parts.bin`).
fn net() -> Option<Follower> {
    // (A test may do without it, or name another to try.)
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_PARTS").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            return Some(Follower::read(&std::fs::read(path).expect("BUTTERCANDY_PARTS names a file")).expect("a net"));
        }
        None => {}
    }
    let net = Net::read(include_bytes!("parts.bin")).expect("parts.bin is no net");
    Some(Follower::of(&net))
}

#[derive(Clone)]
pub struct Parts {
    net: Follower,
    /// How many looks the net has been told (the silence before the song,
    /// the song's, and the silence after it).
    told: usize,
    /// Of each look of the song: its sound; and, of each the net has
    /// answered for, how near a change of part is and how likely each
    /// kind of part is.
    sound: Vec<Sound>,
    said: Vec<(f32, [f32; KINDS])>,
}

impl Parts {
    /// Where there is a net to tell them.
    pub fn new() -> Option<Self> {
        // (The silence before a song is the same before each.)
        static READY: LazyLock<Option<Parts>> = LazyLock::new(Parts::ready);
        READY.clone()
    }

    /// With the net told of the silence before a song.
    fn ready() -> Option<Self> {
        let mut parts = Self {
            net: net()?,
            told: 0,
            sound: Vec::new(),
            said: Vec::new(),
        };
        for _ in 0..LEAD {
            parts.tell(&[0.0; WIDTH]);
        }
        Some(parts)
    }

    /// The song's next look.
    pub fn hear(&mut self, look: &Look) {
        let mut sound = [0.0; SPREAD + 12];
        for (s, band) in sound.iter_mut().zip(look[..BANDS].as_chunks::<{ BANDS / SPREAD }>().0) {
            *s = band.iter().sum();
        }
        sound[SPREAD..].copy_from_slice(&look[CLASSES..CLASSES + 12]);
        self.sound.push(sound);
        self.tell(look);
    }

    /// Tell the net a look: what it answers then is of the look as many
    /// before as it hears ahead (and of the silence before the song,
    /// nothing is kept).
    fn tell(&mut self, look: &Look) {
        let delay = self.net.delay();
        let answers = self.net.hear(look);
        self.told += 1;
        if self.told > LEAD + delay {
            let most = answers[1..=KINDS].iter().fold(f32::MIN, |a, &b| a.max(b));
            let mut kinds: [f32; KINDS] = std::array::from_fn(|k| (answers[1 + k] - most).exp());
            let all: f32 = kinds.iter().sum();
            kinds.iter_mut().for_each(|k| *k /= all);
            self.said.push((1.0 / (1.0 + (-answers[0]).exp()), kinds));
        }
    }

    /// The song has been heard to its end: its stretches, from its first
    /// second (none, if none of it was heard).
    pub fn finish(&mut self) -> Vec<Stretch> {
        // (What the net says of the song's last looks comes as it hears
        // the silence after it.)
        while self.said.len() < self.sound.len() {
            self.tell(&[0.0; WIDTH]);
        }
        let near: Vec<f32> = self.said.iter().map(|s| s.0).collect();
        // (A test may ask for another height.)
        #[cfg(test)]
        let least: f32 = std::env::var("BUTTERCANDY_PARTS_LEAST")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(LEAST);
        #[cfg(not(test))]
        let least = LEAST;
        let changes = crests(&near, least, APART, BEGUN);
        let parts = grouped(&self.sound, &changes, ALIKE);
        let ends: Vec<usize> = [0].into_iter().chain(changes).chain([self.sound.len()]).collect();
        #[cfg(test)]
        let lean: f32 = std::env::var("BUTTERCANDY_KIND_LEAN")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(LEAN);
        #[cfg(not(test))]
        let lean = LEAN;
        ends.windows(2)
            .zip(parts)
            .filter(|(w, _)| w[1] > w[0])
            .map(|(w, part)| {
                let mut likely = [0.0f32; KINDS];
                for (_, kinds) in &self.said[w[0]..w[1]] {
                    for (l, k) in likely.iter_mut().zip(kinds) {
                        *l += k;
                    }
                }
                let mut kind = (1..KINDS).max_by(|&a, &b| likely[a].total_cmp(&likely[b])).unwrap_or(1);
                // (Between a verse and a chorus, the verse held likelier
                // by `lean`; and how sure of it, as if it were.)
                let mut looks = (w[1] - w[0]) as f32;
                if kind == VERSE || kind == CHORUS {
                    looks += likely[VERSE] * (lean.exp() - 1.0);
                    likely[VERSE] *= lean.exp();
                    kind = if likely[CHORUS] >= likely[VERSE] { CHORUS } else { VERSE };
                }
                Stretch {
                    from: w[0] as f64 / A_SECOND as f64,
                    part,
                    kind,
                    sure: (likely[kind] / looks).min(1.0),
                }
            })
            .collect()
    }
}

/// Where `curve` crests at least `least` high, from the look `from` on:
/// the highest first, and then none within `apart` of one taken.
fn crests(curve: &[f32], least: f32, apart: usize, from: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (from.max(1)..curve.len()).filter(|&i| curve[i] >= least).collect();
    order.sort_by(|&a, &b| curve[b].total_cmp(&curve[a]));
    let mut taken: Vec<usize> = Vec::new();
    for at in order {
        if taken.iter().all(|&t| t.abs_diff(at) >= apart) {
            taken.push(at);
        }
    }
    taken.sort_unstable();
    taken
}

/// Which part each stretch of a song between `changes` is, by the sound
/// of its looks: the stretches are gathered, the two likest groups at a
/// time, while they are `alike`; two side by side never. Counted in the
/// order they come.
fn grouped(sound: &[Sound], changes: &[usize], alike: f32) -> Vec<usize> {
    // Each look's sound as a shape: the bands in bels, against their mean
    // (over a floor far below the song's loudest); the notes as a share.
    let loudest = sound.iter().flat_map(|s| &s[..SPREAD]).fold(0.0f32, |a, &b| a.max(b));
    let floor = 1e-9 * loudest + 1e-12;
    let shapes: Vec<Sound> = sound
        .iter()
        .map(|s| {
            let mut shape = [0.0; SPREAD + 12];
            let bels: [f32; SPREAD] = std::array::from_fn(|b| (s[b] + floor).log10());
            let mean = bels.iter().sum::<f32>() / SPREAD as f32;
            for (to, b) in shape.iter_mut().zip(&bels) {
                *to = SPREAD_WEIGHT * (b - mean);
            }
            let size = s[SPREAD..].iter().map(|n| n * n).sum::<f32>().sqrt() + 1e-9;
            for (to, n) in shape[SPREAD..].iter_mut().zip(&s[SPREAD..]) {
                *to = n / size;
            }
            shape
        })
        .collect();
    // Against the song's own sound: its looks' shapes on average.
    let mut song = [0.0f32; SPREAD + 12];
    for shape in &shapes {
        for (s, x) in song.iter_mut().zip(shape) {
            *s += x / shapes.len() as f32;
        }
    }
    // Each group: the stretches in it, and their looks' shapes summed.
    let ends: Vec<usize> = [0]
        .into_iter()
        .chain(changes.iter().copied())
        .chain([sound.len()])
        .collect();
    let mut groups: Vec<(Vec<usize>, Sound)> = ends
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let mut sum = [0.0f32; SPREAD + 12];
            for shape in &shapes[w[0]..w[1]] {
                for ((s, x), m) in sum.iter_mut().zip(shape).zip(&song) {
                    *s += x - m;
                }
            }
            (vec![i], sum)
        })
        .collect();
    let cosine = |a: &Sound, b: &Sound| {
        let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let size = |v: &Sound| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        dot / (size(a) * size(b) + 1e-9)
    };
    while groups.len() > 1 {
        let mut best = (f32::MIN, 0, 0);
        for i in 0..groups.len() {
            for j in i + 1..groups.len() {
                let side_by_side = groups[i]
                    .0
                    .iter()
                    .any(|a| groups[j].0.iter().any(|b| a.abs_diff(*b) == 1));
                let like = cosine(&groups[i].1, &groups[j].1);
                if !side_by_side && like > best.0 {
                    best = (like, i, j);
                }
            }
        }
        let (like, i, j) = best;
        if like < alike {
            break;
        }
        let (them, sum) = groups.remove(j);
        groups[i].0.extend(them);
        for (s, x) in groups[i].1.iter_mut().zip(&sum) {
            *s += x;
        }
    }
    let mut part = vec![0; ends.len() - 1];
    groups.sort_by_key(|g| g.0.iter().min().copied());
    for (p, (them, _)) in groups.iter().enumerate() {
        for &i in them {
            part[i] = p;
        }
    }
    part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_told_where_the_word_crests() {
        // Two bumps; a lower one too near the first, and one too low.
        let mut curve = vec![0.0f32; 1000];
        let bump = |curve: &mut Vec<f32>, at: usize, height: f32| {
            for (i, c) in curve.iter_mut().enumerate() {
                let off = (i as f32 - at as f32) / 12.0;
                *c = c.max(height * (-std::f32::consts::LN_2 * off * off).exp());
            }
        };
        bump(&mut curve, 200, 0.9);
        bump(&mut curve, 260, 0.7);
        bump(&mut curve, 500, 0.6);
        bump(&mut curve, 800, 0.5 * LEAST);
        assert_eq!(crests(&curve, LEAST, APART, BEGUN), [200, 500]);
        // Nor as the song begins, however high.
        bump(&mut curve, 30, 1.0);
        assert_eq!(crests(&curve, LEAST, APART, BEGUN), [200, 500]);
    }

    /// Looks of a sound loudest in the band `band` (of `SPREAD`), on the
    /// note `class`.
    fn sounding(looks: usize, band: usize, class: usize) -> Vec<Sound> {
        let mut sound = [0.0f32; SPREAD + 12];
        for (b, s) in sound[..SPREAD].iter_mut().enumerate() {
            *s = 0.1f32.powi(b.abs_diff(band) as i32);
        }
        sound[SPREAD + class] = 1.0;
        vec![sound; looks]
    }

    #[test]
    fn stretches_that_sound_alike_are_one_part() {
        // Verse, chorus, verse, chorus, then a bridge; then the chorus
        // twice over, with a change between (which is two parts all the
        // same: side by side, they are not one).
        let (verse, chorus, bridge) = ((0, 0), (3, 7), (1, 4));
        let mut sound = Vec::new();
        let mut changes = Vec::new();
        for (band, class) in [verse, chorus, verse, chorus, bridge, chorus, chorus] {
            if !sound.is_empty() {
                changes.push(sound.len());
            }
            sound.extend(sounding(300, band, class));
        }
        assert_eq!(grouped(&sound, &changes, ALIKE), [0, 1, 0, 1, 2, 1, 3]);
    }

    #[test]
    fn the_net_answers_for_every_look_of_the_song() {
        let Some(mut parts) = Parts::new() else { return };
        let mut look = [0.0f32; WIDTH];
        for at in 0..600 {
            // A minute in two halves: one low and on one note, the other
            // high and on another.
            look.fill(0.0);
            let (band, class) = if at < 300 { (4, 0) } else { (50, 7) };
            look[band] = 1.0;
            look[CLASSES + class] = 1.0;
            parts.hear(&look);
        }
        let stretches = parts.finish();
        assert_eq!(parts.said.len(), 600);
        assert_eq!(stretches[0].from, 0.0);
        assert!(stretches.windows(2).all(|w| w[0].from < w[1].from));
        assert!(stretches.iter().all(|s| s.kind > 0 && (0.0..=1.0).contains(&s.sure)));
    }
}
