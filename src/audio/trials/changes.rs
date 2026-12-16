//! Songs back to back, measured: where one ends and another begins.

use super::super::analysis::{Analysis, PACE};
use super::super::band::{self, RATE, Track};
use super::super::judge::Score;
use super::super::ring::Tap;
use super::super::scores;

/// What is kept of a song of the band's as it is heard for the scoreboard,
/// and its score (trials/mod.rs).
#[derive(Default)]
pub struct Band {}

/// The analyzer after a frame of the song, `t` seconds in.
pub fn band_frame(_band: &mut Band, _t: f64, _a: &Analysis) {}

/// The song heard through, against what is known of it (`track.truth`).
pub fn band_song(_band: &mut Band, _track: &Track) {}

/// The lines for the band's songs heard at one frame rate (`set`), after
/// the scoreboard's own.
pub fn band_lines(_set: &str, _songs: &[(&Score, &Band)], _lines: &mut Vec<String>) {}

/// What a hop of the music costs while a told song is heard again from the
/// furthest back there is (again.rs), beside one at any other time: two of
/// the band's songs heard a hop at a time, with another song told every
/// eleven seconds that began twelve back.
#[test]
#[ignore = "a measurement, not a check"]
fn the_cost_of_hearing_again() {
    // (Each hop's microseconds: with nothing heard again, at a hop at which
    // a look is made and at one at which none is, and while nets are behind;
    // and how many hops each catching up took.)
    let (mut look, mut none, mut again, mut lasted) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let behind = |a: &Analysis| {
        [&a.pulse, &a.form_net]
            .iter()
            .any(|net| net.as_ref().is_some_and(|net| net.behind > 0))
    };
    for name in ["rock", "house"] {
        let track = band::song(name);
        let tap = Tap::new();
        let mut a = Analysis::new().told_by_the_test();
        a.looks = Some(Vec::new());
        let hop = (RATE as f64 * PACE).round() as usize;
        let mut told = 0;
        for (i, samples) in track.audio.chunks_exact(2 * hop).enumerate() {
            if i as f64 * PACE > 13.0 + 11.0 * told as f64 {
                told += 1;
                a.tell_another_song(12.0);
                lasted.push(0);
            }
            let catching_up = behind(&a);
            let looks = a.looks.as_ref().map_or(0, Vec::len);
            tap.push_interleaved(samples, 2);
            let start = std::time::Instant::now();
            a.update(Some(&tap), PACE as f32);
            let took = 1e6 * start.elapsed().as_secs_f64();
            let made = a.looks.as_ref().map_or(0, Vec::len) > looks;
            match (catching_up, made) {
                (true, false) => again.push(took),
                (false, true) => look.push(took),
                (false, false) => none.push(took),
                (true, true) => {}
            }
            if catching_up && let Some(hops) = lasted.last_mut() {
                *hops += 1;
            }
        }
    }
    let of = |took: &mut Vec<f64>| {
        took.sort_by(f64::total_cmp);
        let at = |share: f64| took[((took.len() - 1) as f64 * share) as usize];
        [at(0.5), at(0.99), at(1.0)]
    };
    for (name, took) in [
        ("with a look", &mut look),
        ("with none", &mut none),
        ("while a song is heard again", &mut again),
    ] {
        let hops = took.len();
        let [mid, high, most] = of(took);
        println!("a hop {name:27} {mid:6.0} us in the middle, {high:6.0} at 99%, {most:6.0} the most ({hops} hops)");
        scores::row("the_cost_of_hearing_again", name, "us a hop", mid);
        scores::row("the_cost_of_hearing_again", name, "us a hop at 99%", high);
    }
    lasted.sort();
    println!(
        "heard again {} times, over {} to {} hops",
        lasted.len(),
        lasted[0],
        lasted[lasted.len() - 1]
    );
}
