//! A palette's family: the colors that belong with it without being in it.
//!
//! A palette is five to seven colors in a loop and one color for each of the
//! five voices. This makes any number more to go with them. It measures what
//! the palette is made of (how light, how strong and how pure its colors are,
//! and which hues it has), and moves its own colors about inside that: a
//! little lighter or deeper, richer or paler, and round the hues only as far
//! as the palette goes itself. So pastels stay pastel and neons never turn
//! into them, embers never turn green and Noir stays gray. How far they may
//! move is the reach, from 0 (the palette as it was written) to 1.
//!
//! Three things come of it, all in the texture the shaders read:
//!
//! * a [`Set`] is the whole loop made over: turned, some of its colors given
//!   more room and others less, and each of them moved. `pal(t)` reads it.
//!   There is one for each part of a song ([`crate::colors`] says when).
//! * the sheet is the set with one more direction to go in: round it are the
//!   colors a crowd of things wear side by side. `palOf(t, who)` reads it.
//! * the shades are rings of colors round each voice's own, never as near to
//!   another voice's. `shadeOf(voice, s)` reads them.
//!
//! The mathematics is done in Oklab, where equal steps look about equally big
//! and a hue is an angle.

use std::sync::OnceLock;

use crate::palette::{PALETTE_TEXELS, Palette, rgb};

/// Rows of the palette texture: the loop, the voices' own colors in five
/// equal blocks, the five rings of shades, then the sheet, whose first row
/// is written again after its last so that a row between the two is right.
pub const ROWS: usize = SHEET_AT + SHEET + 1;
const SHADES_AT: usize = 2;
const SHEET_AT: usize = SHADES_AT + 5;
const SHEET: usize = 32;

/// How far a color may go at a reach of 1: in lightness, in the strength of
/// the color as a share of what it has, and in hue, in radians.
const LIGHT: f32 = 0.17;
const RICH: f32 = 0.45;
const TURN: f32 = 0.85;
/// And how much more of the loop some of the stops may have, and how much
/// less the others: as the logarithm of their share.
const ROOM: f32 = 0.9;

/// Colors weaker than this have no hue to speak of.
const GRAY: f32 = 0.035;
/// Two of a palette's hues this near each other (in radians) have everything
/// between them too. Farther apart, they are two groups with nothing between.
const NEIGHBORS: f32 = 1.6;
/// How far past its own hues a palette may go at a reach of 1, in radians.
const PAST: f32 = 0.26;
/// The loop goes from one group to the next by way of hues that are in
/// neither. This near a group (in radians) they may turn into it, the more the
/// nearer they are.
const BESIDE: f32 = 0.5;
/// But never past this one, in degrees, for a palette with nothing on the
/// other side of it: a step beyond yellow is green, and a dim one olive.
const GREENISH: usize = 100;

/// A voice's shades keep this near it: no farther than `SHADE` in Oklab, and
/// never more than `NEARER` times as far as they are from any other voice.
/// So a hit's color always says whose it is.
const SHADE: f32 = 0.12;
const NEARER: f32 = 0.5;

/// Yellow's hue, in radians. Colors lean toward it as they get lighter and
/// away from it as they get darker, as they do under a lamp: a lighter orange
/// is yellower, and a darker one redder.
const YELLOW: f32 = 1.92;
const LEAN: f32 = 1.7;

/// A color in Oklab: how light, how red (or green), how yellow (or blue).
pub type Lab = [f32; 3];

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Oklab from sRGB, 0..1.
pub fn lab(c: [f32; 3]) -> Lab {
    seen(c.map(linear))
}

/// Oklab from light, not encoded.
fn seen([r, g, b]: [f32; 3]) -> Lab {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Light from Oklab. Outside 0..1 where the screen has no such color.
fn light([l, a, b]: Lab) -> [f32; 3] {
    let x = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let y = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let z = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (x, y, z) = (x * x * x, y * y * y, z * z * z);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

/// A texel of the palette texture: sRGB and alpha.
pub type Texel = [u8; 4];

/// One from light, by a table: this runs for thousands of colors in a
/// frame while they are changing.
fn texel(c: [f32; 3]) -> Texel {
    const STEPS: usize = 4096;
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    // Even steps of the square root, so that the darks are as fine as the
    // lights.
    let table = TABLE.get_or_init(|| {
        (0..=STEPS)
            .map(|i| (encoded((i as f32 / STEPS as f32).powi(2)) * 255.0 + 0.5) as u8)
            .collect()
    });
    let byte = |c: f32| table[(c.clamp(0.0, 1.0).sqrt() * STEPS as f32 + 0.5) as usize];
    [byte(c[0]), byte(c[1]), byte(c[2]), 255]
}

/// A table with the hues across and something from 0 to 1 down: the strongest
/// color that will do there, read between its entries.
struct Chart(Vec<f32>);

impl Chart {
    const DOWN: usize = 64;
    const ACROSS: usize = 128;

    /// `fits` says whether a strength will do at a height and a hue (its
    /// cosine and sine).
    fn new(fits: impl Fn(f32, f32, [f32; 2]) -> bool) -> Chart {
        let mut out = Vec::with_capacity((Chart::DOWN + 1) * Chart::ACROSS);
        for i in 0..=Chart::DOWN {
            for j in 0..Chart::ACROSS {
                let (sin, cos) = (j as f32 / Chart::ACROSS as f32 * std::f32::consts::TAU).sin_cos();
                let (mut lo, mut hi) = (0.0, 0.8);
                for _ in 0..15 {
                    let mid = 0.5 * (lo + hi);
                    if fits(mid, i as f32 / Chart::DOWN as f32, [cos, sin]) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                out.push(lo);
            }
        }
        Chart(out)
    }

    fn at(&self, y: f32, hue: f32) -> f32 {
        let y = y.clamp(0.0, 1.0) * Chart::DOWN as f32;
        let i = (y as usize).min(Chart::DOWN - 1);
        let x = (hue / std::f32::consts::TAU).rem_euclid(1.0) * Chart::ACROSS as f32;
        let j = x as usize % Chart::ACROSS;
        let (fy, fx) = (y - i as f32, x - x.floor());
        let at = |i: usize, j: usize| self.0[i * Chart::ACROSS + j % Chart::ACROSS];
        let row = |i: usize| at(i, j) + (at(i, j + 1) - at(i, j)) * fx;
        row(i) + (row(i + 1) - row(i)) * fy
    }
}

/// The strongest color the screen can show at a lightness and a hue.
fn strongest(l: f32, hue: f32) -> f32 {
    static CHART: OnceLock<Chart> = OnceLock::new();
    let chart = CHART.get_or_init(|| {
        Chart::new(|c, l, [cos, sin]| {
            let shown = light([l, c * cos, c * sin]);
            shown.iter().all(|c| (-0.000_5..=1.000_5).contains(c))
        })
    });
    chart.at(l, hue)
}

/// How pure a color is: 1 has no white in it, and a gray has nothing else.
fn pure(c: Lab) -> f32 {
    let [r, g, b] = light(c);
    1.0 - encoded(r.min(g).min(b) / r.max(g).max(b).max(1e-6))
}

/// How strong a color this pure is at a hue, as a share of its lightness. The
/// share is the same however dark it is.
fn share(purity: f32, hue: f32) -> f32 {
    static CHART: OnceLock<Chart> = OnceLock::new();
    let chart = CHART.get_or_init(|| Chart::new(|c, y, [cos, sin]| pure([1.0, c * cos, c * sin]) <= y));
    chart.at(purity, hue)
}

/// Work out the tables the colors are found by, which takes some milliseconds,
/// before the first frame asks for them.
pub fn prepare() {
    strongest(0.5, 0.0);
    share(0.5, 0.0);
    texel([0.0; 3]);
}

/// `x`, eased so that it never passes `room`.
fn within(x: f32, room: f32) -> f32 {
    if room < 1e-4 {
        return 0.0;
    }
    let k = x / room;
    x / (1.0 + k * k).sqrt()
}

/// Numbers from a seed, the same ones every time.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed)
    }

    /// 0..1.
    pub fn roll(&mut self) -> f32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// -1..1.
    fn swing(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
}

/// One way to wear a palette: the loop made over, and how a crowd of things
/// differ in it. Every number is -1..1 or so and means nothing without a
/// reach. Two sets mix number by number, and every mixture is itself a set
/// that fits, so that going from one to another never leaves the family.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// How far round the loop is turned: 1 is half of it.
    turn: f32,
    /// How much room each stop has: below 0 less than its share, above 0
    /// more.
    room: [f32; STOPS],
    /// How each color of the loop is moved (lighter, stronger, round the
    /// hues): a level, then the sine and cosine of one, two and three waves
    /// round the loop.
    waves: [[f32; 7]; 3],
    /// Where in the sheet the crowd's lighter ones are, and its stronger
    /// ones, and those moved round the hues: a sine and a cosine of each.
    crowd: [[f32; 2]; 3],
}

/// The most stops a palette may have.
pub const STOPS: usize = 8;

impl Set {
    /// The palette as it was written, with a crowd that differs all the same.
    pub fn plain() -> Set {
        Set {
            turn: 0.0,
            room: [0.0; STOPS],
            waves: [[0.0; 7]; 3],
            crowd: [[1.0, 0.0], [0.0, 1.0], [1.0, 0.0]],
        }
    }

    pub fn from(dice: &mut Dice) -> Set {
        let turn = dice.swing();
        // Some of the colors come forward and the others stand back.
        let mut room: [f32; STOPS] = std::array::from_fn(|_| dice.swing());
        even(&mut room);
        let waves = std::array::from_fn(|channel| {
            let mut wave = [0.0; 7];
            for (i, w) in wave.iter_mut().enumerate() {
                // The level, then ever finer waves that matter less.
                let much = match (i, channel) {
                    // As light as before on the whole.
                    (0, 0) => 0.0,
                    (0, _) => 0.4,
                    (1..=2, _) => 0.6,
                    (3..=4, _) => 0.7,
                    _ => 0.5,
                };
                *w = dice.swing() * much;
            }
            wave
        });
        let crowd = std::array::from_fn(|_| {
            let (sin, cos) = (dice.roll() * std::f32::consts::TAU).sin_cos();
            [cos, sin]
        });
        Set {
            turn,
            room,
            waves,
            crowd,
        }
    }

    /// Part of the way from this one to another, `f` from 0 to 1.
    pub fn mix(&self, to: &Set, f: f32) -> Set {
        use std::array::from_fn;
        let go = |a: f32, b: f32| a + (b - a) * f;
        Set {
            turn: go(self.turn, to.turn),
            room: from_fn(|i| go(self.room[i], to.room[i])),
            waves: from_fn(|c| from_fn(|i| go(self.waves[c][i], to.waves[c][i]))),
            crowd: from_fn(|c| from_fn(|i| go(self.crowd[c][i], to.crowd[c][i]))),
        }
    }

    /// How the color at `x` round the palette's own loop is moved.
    fn moved(&self, x: f32) -> [f32; 3] {
        let (s1, c1) = (x * std::f32::consts::TAU).sin_cos();
        let (s2, c2) = (2.0 * s1 * c1, c1 * c1 - s1 * s1);
        let (s3, c3) = (s2 * c1 + c2 * s1, c2 * c1 - s2 * s1);
        let parts = [1.0, s1, c1, s2, c2, s3, c3];
        self.waves.map(|w| w.iter().zip(parts).map(|(w, p)| w * p).sum::<f32>())
    }
}

/// `v` moved so that it averages 0, and scaled so that its largest is 1.
fn even(v: &mut [f32]) {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let most = v.iter().fold(1e-3_f32, |m, x| m.max((x - mean).abs()));
    v.iter_mut().for_each(|x| *x = (*x - mean) / most);
}

/// What a palette is made of, measured once when it is picked.
pub struct Family {
    /// Its loop, `FINE` colors of it, and how many stops that has.
    own: Vec<Lab>,
    stops: usize,
    voices: [Lab; 5],
    /// The texture's first two rows as the palette has them.
    plain: Vec<Texel>,
    /// The lightest its colors get, and how much less bright than its own a
    /// new gray may be at a reach of 1. Bright is how high the highest of red,
    /// green and blue is: candy has one of them all the way up, and a color
    /// that has not looks dusty beside it.
    pale: f32,
    dim: f32,
    /// How far round one may go from each of `HUES` directions, one way and
    /// the other, before the hue is none of the palette's; how strong a color
    /// may be there, for its lightness; how bright it must be, and how pure.
    /// (A palette with a dark red in it may have more of those, and still no
    /// olive. One with a cream may have more creams, and still no pale
    /// green.) And how far round toward green there is no getting past.
    hues: Vec<[f32; 6]>,
}

const FINE: usize = 1024;
const HUES: usize = 360;

/// A color about to be moved, with what does not depend on how.
struct Mover {
    from: Lab,
    strength: f32,
    hue: f32,
    /// How pure it is, and how much weaker it is than `share` has it: a hair
    /// at the most, for that is read from a table too.
    pure: f32,
    under: f32,
    /// 0 for a gray, which has no hue to turn, to 1.
    colored: f32,
    hues: [f32; 3],
    /// The strongest it may get, for its lightness.
    most: f32,
    /// How much stronger it is itself than `strongest` has it: a hair, if it
    /// is as strong as can be shown, for that is read from a table.
    over: f32,
    /// How much a lighter one leans round the hues.
    lean: f32,
    /// How bright it is itself, encoded.
    bright: f32,
}

impl Family {
    pub fn of(palette: &Palette) -> Family {
        let own: Vec<Lab> = (0..FINE).map(|i| lab(palette.color(i as f32 / FINE as f32))).collect();
        let voices = palette.voices.map(|v| lab(rgb(v)));
        let all: Vec<Lab> = palette.stops.iter().map(|&s| lab(rgb(s))).chain(voices).collect();
        let pale = all.iter().fold(0.0_f32, |m, c| m.max(c[0]));
        let bright = |hex: u32| rgb(hex).into_iter().fold(0.0, f32::max);
        let brights: Vec<f32> = palette
            .stops
            .iter()
            .chain(&palette.voices)
            .map(|&hex| bright(hex))
            .collect();
        let dull = brights.iter().fold(1.0_f32, |m, b| m.min(*b));
        let brightest = brights.iter().fold(0.0_f32, |m, b| m.max(*b));
        // (Those of the loop alone: many a palette of pure colors has a voice
        // that is nearly white, for the hats, and is none the paler for it.)
        let pures: Vec<f32> = palette.stops.iter().map(|&s| pure(lab(rgb(s)))).collect();
        let purest = pures.iter().fold(0.0_f32, |m, p| m.max(*p));

        // Its hues, in order round the circle.
        let full = std::f32::consts::TAU;
        let mut its: Vec<f32> = all
            .iter()
            .filter(|c| c[1].hypot(c[2]) > GRAY)
            .map(|c| c[2].atan2(c[1]).rem_euclid(full))
            .collect();
        its.sort_by(f32::total_cmp);
        let direction = |i: usize| i as f32 / HUES as f32 * full;
        let fits: Vec<bool> = (0..HUES)
            .map(|i| {
                // How far on the next of its hues is, and how far back the
                // last.
                let h = direction(i);
                let on = its.iter().map(|x| (x - h).rem_euclid(full));
                let back = its.iter().map(|x| (h - x).rem_euclid(full));
                let (on, back) = (on.fold(full, f32::min), back.fold(full, f32::min));
                on.min(back) < 0.5 * full / HUES as f32 || on + back <= NEIGHBORS
            })
            .collect();
        let hues = (0..HUES)
            .map(|i| {
                let go = |step: usize| {
                    let fits = |k: usize| fits[(i + k * step) % HUES];
                    // To the group, if it is not in one, and through it.
                    let to = (0..HUES).take_while(|&k| !fits(k)).count();
                    let through = (to + 1..to + HUES).take_while(|&k| fits(k)).count();
                    let near = (1.0 - direction(to) / BESIDE).max(0.0);
                    direction(to + through) * near * near * (3.0 - 2.0 * near)
                };
                // As strong as its strongest at that hue, and as those at
                // other hues, less for being far off; and as bright as its
                // dullest and as pure as its palest, with the same said of
                // those.
                let (mut strong, mut least, mut palest) = (0.0_f32, brightest, purest);
                let pures = pures.iter().chain(std::iter::repeat(&purest));
                for ((c, b), p) in all.iter().zip(&brights).zip(pures) {
                    let off = (c[2].atan2(c[1]) - direction(i)).rem_euclid(full);
                    let far = |room: f32| {
                        let k = (off.min(full - off) / room).min(1.0);
                        k * k * (3.0 - 2.0 * k)
                    };
                    let strength = c[1].hypot(c[2]);
                    strong = strong.max(strength / c[0] * (1.0 - 0.4 * far(1.4)));
                    if strength > GRAY {
                        least = least.min(b + (brightest - b) * far(1.0));
                        palest = palest.min(p + (purest - p) * far(1.0));
                    }
                }
                let toward_green = GREENISH as f32 - i as f32;
                let toward_green = match toward_green {
                    _ if fits[GREENISH] => 360.0,
                    d if d >= 0.0 => d,
                    // (Beyond it, that is soon no matter.)
                    d => -4.0 * d,
                };
                [
                    go(1),
                    go(HUES - 1),
                    strong * 1.04,
                    least,
                    palest,
                    toward_green.to_radians(),
                ]
            })
            .collect();
        Family {
            own,
            stops: palette.stops.len(),
            voices,
            plain: palette.texels().as_chunks::<4>().0.to_vec(),
            pale: (pale + 0.02).min(1.0),
            dim: 0.05 + 0.6 * (brightest - dull),
            hues,
        }
    }

    /// The palette's own color at `x` round its loop.
    fn own(&self, x: f32) -> Lab {
        let x = x.rem_euclid(1.0) * FINE as f32;
        let i = x as usize % FINE;
        let (a, b, f) = (self.own[i], self.own[(i + 1) % FINE], x - x.floor());
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
    }

    fn mover(&self, from: Lab, reach: f32) -> Mover {
        let strength = from[1].hypot(from[2]);
        let hue = from[2].atan2(from[1]);
        let k = ((strength - GRAY) / GRAY).clamp(0.0, 1.0);
        let (i, j, f) = Family::toward(hue);
        let (a, b) = (self.hues[i], self.hues[j]);
        let its: [f32; 6] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f);
        let own = light(from).into_iter().fold(0.0, f32::max).clamp(0.0, 1.0);
        let pure = pure(from);
        Mover {
            from,
            strength,
            hue,
            pure,
            under: (strength / (share(pure, hue) * from[0]).max(1e-5)).min(1.0),
            colored: k * k * (3.0 - 2.0 * k),
            hues: [(its[0] + PAST * reach).min(its[5]), its[1] + PAST * reach, its[2]],
            most: its[2].max(strength / from[0].max(1e-5)) * 1.06,
            over: (strength / strongest(from[0], hue).max(1e-5)).max(1.0),
            lean: LEAN * (YELLOW - hue).sin(),
            bright: encoded(own),
        }
    }

    /// Which two of the `HUES` directions a hue is between, and how far from
    /// the first to the second.
    fn toward(hue: f32) -> (usize, usize, f32) {
        let i = (hue / std::f32::consts::TAU).rem_euclid(1.0) * HUES as f32;
        (i as usize % HUES, (i as usize + 1) % HUES, i.fract())
    }

    /// A color moved `by` so much (lighter, stronger, round the hues: each
    /// -1..1 or a little over) at this reach, and kept in the family: as
    /// light. `tint` is the hue a gray takes on, as Oklab's last two numbers.
    fn moved(&self, m: &Mover, by: [f32; 3], tint: [f32; 2], reach: f32) -> [f32; 3] {
        let step = |x: f32, up: f32, down: f32| within(x, if x > 0.0 { up } else { down });
        let l = m.from[0];
        let lighter = step(by[0] * LIGHT * reach, (self.pale - l).max(0.0), l);
        let l = l + lighter;
        let round = by[2] * TURN * reach + lighter * m.lean;
        let round = step(round, m.hues[0], m.hues[1]) * m.colored;
        let s = m.strength;
        let most = (m.hues[2] * l - s).max(0.0);
        // No stronger than the palette is there (which a darker one would be
        // that kept all its strength), nor than the screen can show.
        let s = s + step(by[1] * RICH * reach * s, most, s);
        let s = s.min(m.most * l).min(strongest(l, m.hue + round) * m.over);
        // Nor paler than the palette is at such a hue: a neon has no pastels.
        // (That may be more than the screen can show so light a color with.
        // Then it gets less light, below.)
        let (i, j, f) = Family::toward(m.hue + round);
        let its = |k: usize| self.hues[i][k] + (self.hues[j][k] - self.hues[i][k]) * f;
        let pale = 0.05 + (m.pure - its(4)).max(0.0);
        let pure = (m.pure - pale * reach).max(0.0) * m.colored;
        let least = share(pure, m.hue + round) * m.under;
        let s = s.max(least.min(m.most.max(its(2))) * l);
        let (sin, cos) = round.sin_cos();
        let k = s / m.strength.max(1e-5);
        let t = 0.22 * reach * (1.0 - m.colored);
        let c = light([
            l,
            (m.from[1] * cos - m.from[2] * sin) * k + tint[0] * t,
            (m.from[1] * sin + m.from[2] * cos) * k + tint[1] * t,
        ]);
        // Where that is duller than the palette is at such a hue, more light
        // on it: the same color, bright again. And less where it is more
        // than the screen has, as for a white with a tint.
        let dim = self.dim + (0.05 + (m.bright - its(3)).max(0.0) - self.dim) * m.colored;
        let x = (m.bright - dim * reach).max(0.0);
        // (Decoded by a cubic that is near enough, and quick.)
        let least = x * (x * (x * 0.305_306 + 0.682_171) + 0.012_523);
        let bright = c[0].max(c[1]).max(c[2]).max(1e-5);
        let more = (least / bright).max(1.0).min(1.0 / bright);
        c.map(|c| c * more)
    }

    /// The shades of each voice: `PALETTE_TEXELS` colors in a ring round its
    /// own, as light. They are the same in every set, so that a voice keeps
    /// its color for as long as the palette is worn.
    fn shades(&self, reach: f32) -> Vec<[f32; 3]> {
        const AROUND: usize = 64;
        // They fill their room early: it is small, and a shade nobody can
        // see is no use to anyone.
        let reach = reach.sqrt();
        let mut out = Vec::with_capacity(5 * PALETTE_TEXELS);
        for (v, &own) in self.voices.iter().enumerate() {
            let from = self.mover(own, reach);
            let shade = |s: f32, far: f32| {
                let (sin, cos) = (s * std::f32::consts::TAU).sin_cos();
                // Lighter, round one way, darker, round the other; stronger
                // and paler twice as often.
                let by = [sin, 0.6 * (cos * cos - sin * sin), cos].map(|b| b * far);
                let tint = self.own(s);
                let tint = [tint[1] * far, tint[2] * far];
                self.moved(&from, by, tint, reach)
            };
            // How far each way it may go.
            let mut far = [0.0_f32; AROUND];
            for (i, far) in far.iter_mut().enumerate() {
                let s = i as f32 / AROUND as f32;
                let ok = |far: f32| {
                    let c = seen(shade(s, far));
                    let off = apart(c, own);
                    let mut others = self.voices.iter().enumerate().filter(|(u, _)| *u != v);
                    // (With some to spare for those between the places
                    // looked at.)
                    let off = off + 0.003;
                    off <= SHADE && others.all(|(_, o)| off <= NEARER * apart(c, *o))
                };
                // (All the way there: past another voice, it might be well
                // again.)
                const STEPS: usize = 12;
                let part = |k: usize| k as f32 / STEPS as f32;
                let Some(k) = (1..=STEPS).find(|&k| !ok(part(k))) else {
                    *far = 1.0;
                    continue;
                };
                let (mut lo, mut hi) = (part(k - 1), part(k));
                for _ in 0..5 {
                    let mid = 0.5 * (lo + hi);
                    if ok(mid) { lo = mid } else { hi = mid }
                }
                *far = lo;
            }
            // Smoothed, and nowhere farther than was found: the least of
            // those near by, then the mean of those.
            const NEAR: usize = 4;
            let about = |i: usize| (0..=2 * NEAR).map(move |k| (i + AROUND - NEAR + k) % AROUND);
            let least: [f32; AROUND] = std::array::from_fn(|i| about(i).map(|k| far[k]).fold(1.0, f32::min));
            let far: [f32; AROUND] =
                std::array::from_fn(|i| about(i).map(|k| least[k]).sum::<f32>() / (2 * NEAR + 1) as f32);
            for i in 0..PALETTE_TEXELS {
                let s = (i as f32 + 0.5) / PALETTE_TEXELS as f32;
                let x = s * AROUND as f32;
                let (k, f) = (x as usize, x.fract());
                let far = far[k % AROUND] + (far[(k + 1) % AROUND] - far[k % AROUND]) * f;
                out.push(shade(s, far));
            }
        }
        out
    }

    /// Where round the palette's own loop each column of the texture looks
    /// in this set.
    fn columns(&self, set: &Set, reach: f32) -> Vec<f32> {
        let n = self.stops;
        // Each stop's share of the loop, from halfway to the stop before it
        // to halfway to the next.
        let mut share: Vec<f32> = (0..n).map(|i| (ROOM * reach * set.room[i]).exp()).collect();
        let all: f32 = share.iter().sum();
        share.iter_mut().for_each(|s| *s /= all);
        // Those halfway points, and how fast the loop goes by there: the
        // harmonic mean of the speeds either side, which a cubic can follow
        // without ever turning back.
        let mut at = Vec::with_capacity(n + 1);
        at.push(-0.5 / n as f32);
        for s in &share {
            at.push(at[at.len() - 1] + s);
        }
        let speed = |i: usize| 2.0 / (share[(i + n - 1) % n] + share[i % n]);
        (0..PALETTE_TEXELS)
            .map(|i| {
                let t = (i as f32 + 0.5) / PALETTE_TEXELS as f32 + 0.5 * reach * set.turn;
                let t = (t - at[0]).rem_euclid(1.0) + at[0];
                let k = (0..n - 1).find(|&k| t < at[k + 1]).unwrap_or(n - 1);
                let f = (t - at[k]) / share[k];
                let (f2, f3) = (f * f, f * f * f);
                let x = k as f32 - 0.5
                    + (3.0 * f2 - 2.0 * f3)
                    + share[k] * ((f3 - 2.0 * f2 + f) * speed(k) + (f3 - f2) * speed(k + 1));
                x / n as f32
            })
            .collect()
    }

    /// The texture's rows that hold for as long as the palette and the reach
    /// do: the voices' own colors and their shades. `texels` is the whole of
    /// it.
    pub fn write_voices(&self, reach: f32, texels: &mut [Texel]) {
        const W: usize = PALETTE_TEXELS;
        texels[W..2 * W].copy_from_slice(&self.plain[W..2 * W]);
        let rows = &mut texels[SHADES_AT * W..SHEET_AT * W];
        if reach > 0.0 {
            for (to, c) in rows.iter_mut().zip(self.shades(reach)) {
                *to = texel(c);
            }
        } else {
            for (v, own) in self.voices.iter().enumerate() {
                rows[v * W..(v + 1) * W].fill(texel(light(*own)));
            }
        }
    }

    /// And its rows that change with the set: the loop and the sheet.
    pub fn write_set(&self, set: &Set, reach: f32, texels: &mut [Texel]) {
        const W: usize = PALETTE_TEXELS;
        if reach <= 0.0 {
            for row in std::iter::once(0).chain(SHEET_AT..ROWS) {
                texels[row * W..(row + 1) * W].copy_from_slice(&self.plain[..W]);
            }
            return;
        }
        let crowd: Vec<Wearer> = (0..SHEET).map(|i| Wearer::new(self, i as f32 / SHEET as f32)).collect();
        for (i, x) in self.columns(set, reach).into_iter().enumerate() {
            let column = Column::new(self, set, reach, x);
            texels[i] = texel(column.alone(self));
            for (row, who) in crowd.iter().enumerate() {
                texels[(SHEET_AT + row) * W + i] = texel(column.worn(self, who));
            }
        }
        // Round to the first again.
        texels.copy_within(SHEET_AT * W..(SHEET_AT + 1) * W, (ROWS - 1) * W);
    }

    /// `n` colors evenly round the loop of this set, each worn by another of
    /// the crowd: in sRGB.
    pub fn string(&self, set: &Set, reach: f32, n: usize) -> Vec<[f32; 3]> {
        let xs = self.columns(set, reach);
        let bead = |i: usize| {
            let x = xs[(i * PALETTE_TEXELS + PALETTE_TEXELS / 2) / n];
            let who = Wearer::new(self, (i as f32 * 0.618_034).fract());
            let c = Column::new(self, set, reach, x).worn(self, &who);
            c.map(|c| encoded(c.clamp(0.0, 1.0)))
        };
        (0..n).map(bead).collect()
    }

    /// What a set looks like, to tell it from others by.
    pub fn glance(&self, set: &Set, reach: f32) -> Glance {
        let xs = self.columns(set, reach);
        Glance(std::array::from_fn(|i| {
            let x = xs[(i * PALETTE_TEXELS + PALETTE_TEXELS / 2) / GLANCE];
            seen(Column::new(self, set, reach, x).alone(self))
        }))
    }
}

/// A few of a set's colors, evenly round its loop.
pub struct Glance([Lab; GLANCE]);
const GLANCE: usize = 24;

impl Glance {
    /// How far apart two sets look, on the whole: the mean distance between
    /// their colors where a preset asks both for the same one.
    pub fn unlike(&self, other: &Glance) -> f32 {
        let far = self.0.iter().zip(&other.0).map(|(a, b)| apart(*a, *b));
        far.sum::<f32>() / GLANCE as f32
    }

    /// How far apart the start of the loop and the middle of it look: two
    /// that face each other are told apart by those.
    pub fn facing(&self) -> f32 {
        apart(self.0[1], self.0[1 + GLANCE / 2])
    }
}

/// One column of the sheet: a color of the loop, how the set moves it, and
/// how the crowd differs in it.
struct Column {
    from: Mover,
    by: [f32; 3],
    /// For each way of moving: what the sine and the cosine of a wearer are
    /// worth.
    crowd: [[f32; 2]; 3],
    reach: f32,
}

/// One row of it: somebody in the crowd, as the sine and cosine of one, two
/// and three times round it. So the crowd passes through lighter and darker,
/// stronger and paler and either way round the hues in every combination.
struct Wearer {
    waves: [[f32; 2]; 3],
    tint: [f32; 2],
}

impl Wearer {
    fn new(family: &Family, who: f32) -> Wearer {
        let tint = family.own(who);
        Wearer {
            waves: std::array::from_fn(|i| {
                let (sin, cos) = ((i + 1) as f32 * who * std::f32::consts::TAU).sin_cos();
                [sin, cos]
            }),
            tint: [tint[1], tint[2]],
        }
    }
}

impl Column {
    fn new(family: &Family, set: &Set, reach: f32, x: f32) -> Column {
        let (sin, cos) = (x * std::f32::consts::TAU).sin_cos();
        Column {
            from: family.mover(family.own(x), reach),
            by: set.moved(x).map(|b| b * 0.75),
            // The same one of the crowd is not the lighter one in every
            // color: that goes once round as the loop does.
            crowd: std::array::from_fn(|i| {
                let [s, c] = set.crowd[i].map(|k| k * 0.8);
                let sin = if i == 2 { -sin } else { sin };
                [s * cos - c * sin, s * sin + c * cos]
            }),
            reach,
        }
    }

    fn alone(&self, family: &Family) -> [f32; 3] {
        family.moved(&self.from, self.by, [0.0; 2], self.reach)
    }

    fn worn(&self, family: &Family, who: &Wearer) -> [f32; 3] {
        let by = std::array::from_fn(|i| {
            let ([sin, cos], [s, c]) = (who.waves[i], self.crowd[i]);
            self.by[i] + sin * s + cos * c
        });
        family.moved(&self.from, by, who.tint, self.reach)
    }
}

/// How far apart two colors look.
fn apart(a: Lab, b: Lab) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PALETTES;
    use std::f32::consts::{PI, TAU};

    const REACHES: [f32; 4] = [0.1, 0.25, 0.5, 1.0];

    fn texels(family: &Family, set: &Set, reach: f32) -> Vec<Texel> {
        let mut texels = vec![[0; 4]; ROWS * PALETTE_TEXELS];
        family.write_voices(reach, &mut texels);
        family.write_set(set, reach, &mut texels);
        texels
    }

    fn row(texels: &[Texel], row: usize) -> &[Texel] {
        &texels[row * PALETTE_TEXELS..(row + 1) * PALETTE_TEXELS]
    }

    /// How far apart two texels look.
    fn off(a: Texel, b: Texel) -> f32 {
        let [a, b] = [a, b].map(|[r, g, b, _]| lab([r, g, b].map(|c| c as f32 / 255.0)));
        apart(a, b)
    }

    /// Sets from one seed after another, and what lies between them.
    fn sets(n: u64) -> Vec<Set> {
        let mut dice = Dice::new(5);
        let made: Vec<Set> = (0..n).map(|_| Set::from(&mut dice)).collect();
        let between = made.windows(2).map(|w| w[0].mix(&w[1], 0.5));
        made.iter().cloned().chain(between).chain([Set::plain()]).collect()
    }

    /// The numbers the shaders find the rows by.
    #[test]
    fn the_shaders_know_the_rows() {
        let header = include_str!("gfx/shaders/preset_header.wgsl");
        for (name, value) in [
            ("PAL_ROWS", ROWS),
            ("PAL_SHADES", SHADES_AT),
            ("PAL_CROWD", SHEET_AT),
            ("PAL_WEARERS", SHEET),
        ] {
            let line = format!("const {name}: f32 = {value}.0;\n");
            assert!(header.contains(&line), "{line}");
        }
    }

    /// With no reach, every row is what the palette itself says; and with
    /// next to none, next to that.
    #[test]
    fn no_reach_is_the_palette_as_it_was_written() {
        for palette in PALETTES {
            let family = Family::of(palette);
            let own = palette.texels();
            let own = own.as_chunks::<4>().0;
            for set in sets(3) {
                for (reach, most) in [(0.0, 0.0), (0.00001, 0.006)] {
                    let all = texels(&family, &set, reach);
                    for (i, &texel) in all.iter().enumerate() {
                        let (r, x) = (i / PALETTE_TEXELS, i % PALETTE_TEXELS);
                        let was = match r {
                            1 => own[PALETTE_TEXELS + x],
                            SHADES_AT..SHEET_AT => {
                                let [r, g, b] = rgb(palette.voices[r - SHADES_AT]).map(|c| (c * 255.0 + 0.5) as u8);
                                [r, g, b, 255]
                            }
                            _ => own[x],
                        };
                        assert!(
                            texel == was || off(texel, was) < most,
                            "{} at {reach}, row {r}, column {x}: {texel:?} for {was:?}",
                            palette.id
                        );
                    }
                }
            }
        }
    }

    /// Whatever the set and whoever wears it, a color is one the screen can
    /// show, about as bright as the palette's own, no lighter than its
    /// lightest nor paler than its palest, no stronger than it has at such a
    /// hue, and of a hue it has or one between two of its hues.
    #[test]
    fn every_color_goes_with_the_palette() {
        for palette in PALETTES {
            let family = Family::of(palette);
            let own: Vec<Lab> = (0..256).map(|i| family.own(i as f32 / 256.0)).collect();
            let strength = |c: Lab| c[1].hypot(c[2]);
            let hue = |c: Lab| c[2].atan2(c[1]);
            let all = || own.iter().chain(&family.voices);
            let hues: Vec<f32> = all().filter(|c| strength(**c) > GRAY).map(|c| hue(*c)).collect();
            let strongest = all().map(|c| strength(*c) / c[0]).fold(0.0, f32::max);
            let dullest = palette.stops.iter().chain(&palette.voices);
            let dullest = dullest
                .map(|c| rgb(*c).into_iter().fold(0.0, f32::max))
                .fold(1.0, f32::min);
            let palest = palette.stops.iter().map(|c| pure(lab(rgb(*c)))).fold(1.0, f32::min);
            for (i, set) in sets(12).iter().enumerate() {
                for reach in REACHES {
                    for k in 0..256 {
                        // (Golden ratios: evenly over the sheet.)
                        let (x, who) = ((k as f32 * 0.618_034).fract(), (k as f32 * 0.754_878).fract());
                        let from = family.own(x);
                        let column = Column::new(&family, set, reach, x);
                        for light in [column.alone(&family), column.worn(&family, &Wearer::new(&family, who))] {
                            let what =
                                || format!("{} set {i} at {reach}, x {x:.3}, who {who:.3}: {light:?}", palette.id);
                            // (What is a hair more than the screen can show
                            // looks no other when it is cut off.)
                            let shown = light.map(|c| c.clamp(0.0, 1.0));
                            assert!(apart(seen(shown), seen(light)) < 0.02, "{}", what());
                            let bright = |c: [f32; 3]| encoded(c.into_iter().fold(0.0, f32::max));
                            let least = bright(super::light(from)).min(dullest) - family.dim.max(0.05) * reach;
                            assert!(bright(light) > least - 0.01, "{}", what());
                            let c = seen(light);
                            assert!(c[0] < family.pale + 0.02, "{}", what());
                            assert!(strength(c) / c[0].max(0.1) < strongest * 1.11 + 0.01, "{}", what());
                            // (Between two of its stops the loop may be paler
                            // than either. And where a hue takes more strength
                            // to be as pure, it goes without.)
                            if strength(from) > 2.0 * GRAY {
                                let least = pure(from).min(palest) - 0.05 * reach;
                                assert!(pure(c) > least - 0.1, "{}", what());
                            }
                            // A gray may take a tint of any of them.
                            if strength(c) < 0.05 || strength(from) < 2.0 * GRAY {
                                continue;
                            }
                            // How far from all the hues it has, and from
                            // those between them.
                            let near = |h: f32| (hue(c) - h + PI).rem_euclid(TAU) - PI;
                            let on = hues.iter().map(|h| near(*h)).filter(|d| *d <= 0.0).fold(-PI, f32::max);
                            let back = hues.iter().map(|h| near(*h)).filter(|d| *d >= 0.0).fold(PI, f32::min);
                            let between = back - on <= NEIGHBORS + 0.1;
                            assert!(
                                between || back.min(-on) < PAST * reach + 0.06,
                                "{}: {on} {back}",
                                what()
                            );
                        }
                    }
                }
            }
        }
    }

    /// However far the colors go, a hit's says whose it is: it is at least
    /// twice as near to its own voice's as to any other's.
    #[test]
    fn a_shade_says_whose_it_is() {
        for palette in PALETTES {
            let family = Family::of(palette);
            let voices = palette.voices.map(|v| lab(rgb(v)));
            for reach in REACHES {
                let all = texels(&family, &Set::plain(), reach);
                for v in 0..5 {
                    let mut widest: f32 = 0.0;
                    for &[r, g, b, _] in row(&all, SHADES_AT + v) {
                        let c = lab([r, g, b].map(|c| c as f32 / 255.0));
                        let from = voices.map(|o| apart(c, o));
                        widest = widest.max(from[v]);
                        assert!(from[v] < SHADE + 0.004, "{} voice {v} at {reach}: {from:?}", palette.id);
                        for u in (0..5).filter(|u| *u != v) {
                            assert!(
                                from[v] < NEARER * from[u] + 0.004,
                                "{} voice {v} at {reach}: {from:?}",
                                palette.id
                            );
                        }
                    }
                    // And there is something to see, but where two voices
                    // are whites.
                    if reach >= 0.5 && voices[v][1].hypot(voices[v][2]) > 0.08 {
                        assert!(widest > 0.03, "{} voice {v} at {reach}: {widest}", palette.id);
                    }
                }
            }
        }
    }

    /// Side by side, the same color is not the same on everyone.
    #[test]
    fn a_crowd_is_not_all_alike() {
        for palette in PALETTES {
            let family = Family::of(palette);
            for (i, set) in sets(4).iter().enumerate() {
                let far: [f32; 16] = std::array::from_fn(|t| {
                    let column = Column::new(&family, set, 0.5, t as f32 / 16.0);
                    let crowd: Vec<Lab> = (0..12)
                        .map(|i| (i as f32 * 0.618_034).fract())
                        .map(|who| seen(column.worn(&family, &Wearer::new(&family, who))))
                        .collect();
                    let pairs = crowd.iter().enumerate();
                    pairs
                        .map(|(i, a)| crowd[..i].iter().map(|b| apart(*a, *b)).sum::<f32>())
                        .sum::<f32>()
                        / 66.0
                });
                // (Of whites there are not many.)
                let least = far.into_iter().fold(f32::MAX, f32::min);
                let mean = far.iter().sum::<f32>() / 16.0;
                assert!(least > 0.004 && mean > 0.025, "{} set {i}: {far:?}", palette.id);
            }
        }
    }

    /// How much a color changes in one 128th of the way from `from` to `to`,
    /// the one it changes most in: next to nothing if it only changes fast,
    /// and as much as on the whole way if it jumps.
    fn sharpest(at: impl Fn(f32) -> Lab, mut from: f32, mut to: f32) -> f32 {
        let (mut a, mut b) = (at(from), at(to));
        for _ in 0..7 {
            let mid = 0.5 * (from + to);
            let m = at(mid);
            if apart(a, m) > apart(m, b) {
                (to, b) = (mid, m);
            } else {
                (from, a) = (mid, m);
            }
        }
        apart(a, b)
    }

    /// Colors next to each other in the palette are next to each other in a
    /// set. Some change fast on the way (a pure blue is a corner of what a
    /// screen can show), but the shorter the way, the less: there is no edge.
    #[test]
    fn no_set_has_an_edge() {
        const STEPS: usize = 4096;
        for palette in PALETTES {
            let family = Family::of(palette);
            for (i, set) in sets(6).iter().enumerate() {
                let at = |x: f32| seen(Column::new(&family, set, 1.0, x).worn(&family, &Wearer::new(&family, 0.3 + x)));
                let mut before = at(0.0);
                for k in 0..STEPS {
                    let [from, to] = [k, k + 1].map(|k| k as f32 / STEPS as f32);
                    let now = at(to);
                    let step = apart(before, now);
                    before = now;
                    if step < 0.002 {
                        continue;
                    }
                    let sharpest = sharpest(at, from, to);
                    assert!(
                        sharpest < 0.2 * step,
                        "{} set {i} at {from}: {sharpest} of {step}",
                        palette.id
                    );
                }
            }
        }
    }

    /// The rows come round without a seam.
    #[test]
    fn the_loop_has_no_seam() {
        for palette in PALETTES {
            let family = Family::of(palette);
            for set in &sets(3) {
                let t = texels(&family, set, 1.0);
                for r in std::iter::once(0).chain(SHADES_AT..ROWS) {
                    let row = row(&t, r);
                    for x in 0..PALETTE_TEXELS {
                        let step = off(row[x], row[(x + 1) % PALETTE_TEXELS]);
                        assert!(step < 0.2, "{} row {r} at {x}: {step}", palette.id);
                    }
                }
                assert_eq!(row(&t, SHEET_AT), row(&t, ROWS - 1));
            }
        }
    }

    /// One set goes over to another without a jump. Some colors change fast
    /// on the way, where the loop goes from one of its own to a very other
    /// one, but the shorter the time, the less.
    #[test]
    fn nothing_jumps() {
        const SETS: usize = 8;
        const STEPS: usize = 60;
        // Some of the columns, each as another of the crowd wears it.
        let columns: Vec<usize> = (0..PALETTE_TEXELS).step_by(3).collect();
        for palette in PALETTES {
            let family = Family::of(palette);
            let sets = &sets(SETS as u64)[..SETS];
            for (i, set) in sets.iter().enumerate() {
                let next = &sets[(i + 1) % SETS];
                let at = |f: f32, columns: &[usize]| -> Vec<Lab> {
                    let set = set.mix(next, f);
                    let xs = family.columns(&set, 1.0);
                    let color = |&c: &usize| {
                        let who = Wearer::new(&family, (c as f32 * 0.618_034).fract());
                        seen(Column::new(&family, &set, 1.0, xs[c]).worn(&family, &who))
                    };
                    columns.iter().map(color).collect()
                };
                let mut before = at(0.0, &columns);
                for k in 0..STEPS {
                    let [from, to] = [k, k + 1].map(|k| k as f32 / STEPS as f32);
                    let now = at(to, &columns);
                    for (&c, (a, b)) in columns.iter().zip(before.iter().zip(&now)) {
                        let step = apart(*a, *b);
                        if step < 0.05 {
                            continue;
                        }
                        let sharpest = sharpest(|f| at(f, &[c])[0], from, to);
                        assert!(
                            step < 0.3 && sharpest < 0.2 * step,
                            "{} from set {i} on, column {c} at {from}: {sharpest} of {step}",
                            palette.id
                        );
                    }
                    before = now;
                }
            }
        }
    }
}
