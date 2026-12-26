//! Who is heard: a net (net.rs, `who.bin`) that says, of every look of the
//! music, which of twenty instruments are in it, the singing voice among
//! them. It was taught by `teach/teach_who.py` on clips of real recordings
//! that people marked for their instruments, on pieces whose every part is
//! known, and on songs taken apart into their voice, their drums and their
//! bass (`teach/README.md`).
//!
//! The app shows one thing of it, whether somebody sings: on recordings
//! that taught it nothing it tells sung stretches from unsung ones about
//! nineteen times in twenty. It also answers for each kind of instrument
//! (`mind::WHO`: a kind is heard if any of its instruments is), which is
//! here for presets to come and is not shown: measured on real songs it
//! tells the drums and the bass no better than the mind does, and on
//! rendered ones worse.

use std::sync::{Arc, LazyLock};

use super::mind::WHO;
use super::net::{Follower, Net};

/// Which of the net's answers is the voice (they are in the order of the
/// set the net was taught on: `teach/openmic.py`).
pub const VOICE: usize = 19;
/// What is added to the net's answer for the voice before it is taken as
/// a likelihood, for the net is sparing with the voice. Leaning so, on the
/// RWC songs, which taught it nothing, it is over half sure in 93% of what
/// is sung and 16% of what is not, as the net before it was (the half of
/// them the lean was chosen on); and through a microphone in a living room
/// in 94% and 25%, where that net was in 94% and 39%.
pub const VOICE_LEAN: f32 = 1.375;
fn voice_lean() -> f32 {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_VOICE_LEAN")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(VOICE_LEAN)
    }
    #[cfg(not(test))]
    VOICE_LEAN
}
/// Which of them each kind may be: the drums (and cymbals), the bass, a
/// guitar (or banjo, mandolin, ukulele), keys (a piano, an organ, an
/// accordion, mallets), strings (a violin, a cello), winds (a flute, a
/// clarinet, a saxophone, a trumpet, a trombone) and a synth.
pub const KINDS: [&[usize]; WHO.len()] = [
    &[5, 6],
    &[2],
    &[8, 1, 10, 17],
    &[12, 11, 0, 9],
    &[18, 3],
    &[7, 4, 13, 16, 15],
    &[14],
];

/// The net as it was taught (`who.bin`, written by `teach/teach_who.py`).
pub fn net() -> Option<Follower> {
    // (A test may do without it, or name another to try.)
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_WHO").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            return Some(Follower::read(&std::fs::read(path).expect("BUTTERCANDY_WHO names a file")).expect("a net"));
        }
        None => {}
    }
    static NET: LazyLock<Arc<Net>> = LazyLock::new(|| Net::read(include_bytes!("who.bin")).expect("who.bin is no net"));
    Some(Follower::of(&NET))
}

/// From the net's answers at a look: how likely it is that somebody
/// sings (leaning as `VOICE_LEAN` says), and that each kind of instrument
/// plays, 0..1.
///
/// Each answer is taken as how much of that instrument is heard (never
/// less than none), as the net was taught: that nothing of a kind is
/// heard is then as likely as nothing of each of its instruments at once.
pub fn heard(answers: &[f32]) -> (f32, [f32; WHO.len()]) {
    let much = |x: f32| if x > 20.0 { x } else { x.exp().ln_1p() };
    let any = |of: &[usize]| 1.0 - (-of.iter().map(|&i| much(answers[i])).sum::<f32>()).exp();
    let voice = 1.0 - (-much(answers[VOICE] + voice_lean())).exp();
    (voice, KINDS.map(any))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_heard_if_any_of_its_instruments_is() {
        // Nothing heard of anything.
        let mut answers = [-9.0f32; 20];
        let (voice, kinds) = heard(&answers);
        assert!(voice < 1e-3 && kinds.iter().all(|&k| k < 1e-2));
        // A trumpet alone is winds, and nothing else.
        answers[16] = 6.0;
        let (voice, kinds) = heard(&answers);
        assert!(kinds[5] > 0.99 && voice < 1e-3);
        assert!(kinds.iter().enumerate().all(|(k, &sure)| k == 5 || sure < 1e-2));
        // Two instruments of a kind, each as likely as not, make the kind
        // likelier than either; and the voice is as likely as it is said,
        // leaned.
        answers = [-9.0; 20];
        (answers[8], answers[1], answers[VOICE]) = (0.0, 0.0, -VOICE_LEAN);
        let (voice, kinds) = heard(&answers);
        assert!((voice - 0.5).abs() < 1e-6 && (kinds[2] - 0.75).abs() < 1e-3);
    }

    #[test]
    fn every_instrument_is_of_one_kind_or_the_voice() {
        let mut seen = [0; 20];
        seen[VOICE] += 1;
        for kind in KINDS {
            for &i in kind {
                seen[i] += 1;
            }
        }
        assert_eq!(seen, [1; 20]);
    }
}
