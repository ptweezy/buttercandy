//! The drums through a microphone, measured: what is told of them where
//! there are none, and what there was to tell them by, written out so that
//! another net, or another way to take its word, can be tried on recordings
//! heard once. (How well they are heard where they are marked is
//! `real_drums`, real.rs.)
//!
//! - `hits_without_drums`: the hits told a minute in sound that has no
//!   drums in it: a guitar alone, a voice, a piano, somebody talking.
//!   `BUTTERCANDY_FROM` names a folder of folders of recordings, one for
//!   each kind.
//! - `write_drum_hearing`: every hop of the drum recordings as the drums'
//!   ears had it (`Noted`, drums.rs), written to `BUTTERCANDY_TO`; and
//!   `write_hops`, the same of any folder of recordings.
//! - `the_cost_of_a_microphone`: how long hearing takes where it listens to
//!   one, and where it does not.

use std::path::{Path, PathBuf};

use super::super::ahead::tests::demo_audio;
use super::super::analysis::Analysis;
use super::super::band::{self, RATE, Track};
use super::super::drums::{FRAMES, NOTED, Noted};
use super::super::real::{self, each};
use super::super::resample::Resampler;
use super::super::ring::Tap;
use super::super::{Source, capture, player, scores, teach, train};

/// How much of each recording without drums is heard, seconds.
const HEARD: usize = 60;

/// Plays stereo music at `RATE` to an analyzer as the app would hear it
/// through the condition `BUTTERCANDY_CAPTURE` names (`draw` draws one for
/// it, for teaching pieces only), as reactive as the app is set to begin
/// with, and returns what was noted of every hop, each at the time in the
/// music at which it ends.
fn noted(audio: &[f32]) -> Vec<Noted> {
    NOTED.set(Some(Vec::new()));
    let mut a = Analysis::new();
    a.reactivity = 0.5;
    let Some(c) = capture::for_teaching(audio) else {
        // (`BUTTERCANDY_SOURCE=mic`: what a real microphone has recorded.)
        if std::env::var("BUTTERCANDY_SOURCE").as_deref() == Ok("mic") {
            a.heard_by(Source::Mic);
        }
        let tap = Tap::new();
        for frame in audio.chunks(2 * RATE as usize / 60) {
            tap.push_interleaved(frame, 2);
            a.update(Some(&tap), 1.0 / 60.0);
        }
        return NOTED.take().unwrap_or_default();
    };
    // (The analyzer counts what it has heard, and a stream that stalls while
    // the player is silent hands over less than has gone by.)
    let mut done = 0;
    capture::hand_over(&c, audio, RATE, &mut a, 60.0, |a, now| {
        let late = now - a.est.max(a.fed as f64) / a.rate as f64;
        NOTED.with_borrow_mut(|hops| {
            let hops = hops.as_mut().expect("they are being noted");
            hops[done..].iter_mut().for_each(|hop| hop.at += late);
            done = hops.len();
        });
    });
    NOTED.take().unwrap_or_default()
}

/// How long the analyzer takes over a second of music, on one core, from
/// the system's sound and from a microphone (where the net for rooms is
/// asked as well, if there is one). In turn, and the quickest time of each:
/// what else the computer does only ever makes it slower.
#[test]
#[ignore = "a measurement, not a check"]
fn the_cost_of_a_microphone() {
    let (track, sources) = (band::song("rock"), [Source::System, Source::Mic]);
    let mut quickest = [f64::MAX; 2];
    for _ in 0..7 {
        for (source, least) in sources.into_iter().zip(&mut quickest) {
            let (tap, mut a) = (Tap::new(), Analysis::new().mindful());
            a.heard_by(source);
            tap.set_rate(RATE);
            let start = std::time::Instant::now();
            for frame in track.audio.chunks(2 * RATE as usize / 60) {
                tap.push_interleaved(frame, 2);
                a.update(Some(&tap), 1.0 / 60.0);
            }
            *least = least.min(1000.0 * start.elapsed().as_secs_f64() / track.truth.seconds);
        }
    }
    let [system, mic] = quickest;
    println!("from the system {system:.2} ms a second of music, from a microphone {mic:.2} ms");
}

/// The folder `name` names.
fn folder(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} names a folder")))
}

#[test]
#[ignore = "a measurement, not a check; needs BUTTERCANDY_FROM"]
fn hits_without_drums() {
    let from = folder("BUTTERCANDY_FROM");
    let mut kinds: Vec<PathBuf> = std::fs::read_dir(&from)
        .unwrap_or_else(|e| panic!("{}: {e}", from.display()))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    kinds.sort();
    for kind in &kinds {
        let name = kind.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let pieces = teach::sounds_in(kind);
        let told = each(&pieces, |piece| -> Result<(f64, [usize; 3]), String> {
            let mut audio = player::decode(&kind.join(piece), RATE)?;
            audio.truncate(2 * HEARD * RATE as usize);
            let seconds = (audio.len() / 2) as f64 / RATE as f64;
            let hops = noted(&audio);
            Ok((seconds, [0, 1, 2].map(|v| hops.iter().filter(|h| h.told[v]).count())))
        });
        for (piece, why) in pieces
            .iter()
            .zip(&told)
            .filter_map(|(p, t)| Some((p, t.as_ref().err()?)))
        {
            println!("{}: {why}", piece.display());
        }
        let heard: Vec<(f64, [usize; 3])> = told.into_iter().flatten().collect();
        let minutes = heard.iter().map(|h| h.0).sum::<f64>() / 60.0;
        let rate = [0, 1, 2].map(|v| heard.iter().map(|h| h.1[v]).sum::<usize>() as f64 / minutes);
        println!(
            "{name:10} {:3} recordings, {minutes:5.1} min | told a minute: kicks {:5.1}, snares {:5.1}, hats {:5.1}",
            heard.len(),
            rate[0],
            rate[1],
            rate[2]
        );
        for (voice, rate) in ["kicks", "snares", "hats"].into_iter().zip(rate) {
            scores::row("hits_without_drums", name, &format!("{voice}, a minute"), rate);
        }
    }
}

/// A hop as it is written: when it ended, what was told, what the net made
/// of it, what the kick's detector had to go by, and the net's look.
fn numbers(hop: &Noted) -> Vec<f32> {
    let mut out = vec![hop.at as f32];
    out.extend(hop.told.map(|told| told as u8 as f32));
    out.extend(hop.likely);
    out.push(hop.near);
    out.extend(hop.new.iter().chain(&hop.all));
    let f = &hop.frame;
    let parts: [&[f32]; 5] = [&f.short, &f.slow, &f.long, &f.noise, &f.low_noise];
    out.extend(parts.iter().flat_map(|part| part.iter()));
    out
}

/// What is written of a piece's hops: `bchops01`, how many numbers a hop has
/// and how many hops there are (32 bits each), then the numbers.
fn written(hops: &[Noted]) -> Vec<u8> {
    let rows: Vec<Vec<f32>> = hops.iter().map(numbers).collect();
    let mut bytes = b"bchops01".to_vec();
    bytes.extend((rows.first().map_or(0, Vec::len) as u32).to_le_bytes());
    bytes.extend((rows.len() as u32).to_le_bytes());
    bytes.extend(rows.iter().flatten().flat_map(|n| n.to_le_bytes()));
    bytes
}

/// Writes `bytes` to `path`, and the folders it lies in.
fn put(path: &Path, bytes: &[u8]) {
    let done = std::fs::create_dir_all(path.parent().expect("a folder")).and_then(|()| std::fs::write(path, bytes));
    done.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// Writes every hop of the sound files under `BUTTERCANDY_FROM`, as they
/// are heard through `BUTTERCANDY_CAPTURE`, to the same place under
/// `BUTTERCANDY_TO` with `.hops` after their names: of pieces that may
/// teach, to fit on what is then only checked on the drum recordings.
#[test]
#[ignore = "writes what there is to tell the drums by; needs BUTTERCANDY_FROM and BUTTERCANDY_TO"]
fn write_hops() {
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let pieces = teach::sounds_in(&from);
    let hops = each(&pieces, |piece| {
        let audio = player::decode(&from.join(piece), RATE).unwrap_or_else(|e| panic!("{}: {e}", piece.display()));
        let hops = noted(&audio);
        put(&to.join(format!("{}.hops", piece.display())), &written(&hops));
        hops.len()
    });
    println!("{} recordings, {} hops", pieces.len(), hops.iter().sum::<usize>());
}

/// Writes every hop of a song whose drums are known to `<name>.hops` in
/// `to`, and to `<name>.hits` a line for each marked hit (when, which drum,
/// how hard; `other` for a tom or a crash). Returns how many hops.
fn note_track(to: &Path, track: &Track) -> usize {
    let hops = noted(&track.audio);
    put(&to.join(format!("{}.hops", track.name)), &written(&hops));
    let t = &track.truth;
    let voices = [("kick", &t.kicks), ("snare", &t.snares), ("hat", &t.hats)];
    let mut hits: Vec<(f64, &str, f32)> = voices
        .iter()
        .flat_map(|(voice, hits)| hits.iter().map(move |&(at, hard)| (at, *voice, hard)))
        .chain(t.other.iter().map(|&at| (at, "other", 1.0)))
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lines: String = hits
        .iter()
        .map(|(at, voice, hard)| format!("{at:.4}\t{voice}\t{hard}\n"))
        .collect();
    put(&to.join(format!("{}.hits", track.name)), lines.as_bytes());
    hops.len()
}

/// The same of the drum recordings (`BUTTERCANDY_SETS`,
/// `BUTTERCANDY_PLACES`), to `<set>/<name>.hops` and `.hits`; of the band's
/// own songs, where the sets name `band`; and where they name `demo`, of the
/// first minute of the demo and of its kicks alone (with no marks).
#[test]
#[ignore = "writes what there is to tell the drums by; needs the recordings and BUTTERCANDY_TO"]
fn write_drum_hearing() {
    let to = folder("BUTTERCANDY_TO");
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let asked = |set: &str| only.split(',').any(|o| o == set);
    let say = |set: &str, hops: &[usize]| println!("{set}: {} songs, {} hops", hops.len(), hops.iter().sum::<usize>());
    for set in real::SETS.into_iter().filter(|set| only.is_empty() || asked(set)) {
        let hops = each(&real::wanted(set), |piece| {
            let track = piece.track().unwrap_or_else(|e| panic!("{}: {e}", piece.name));
            note_track(&to.join(set), &track)
        });
        say(set, &hops);
    }
    if asked("band") {
        say(
            "band",
            &each(&band::SONGS, |name| note_track(&to.join("band"), &band::song(name))),
        );
    }
    if asked("demo") {
        let voices = [("demo", None), ("kicks", Some(0))];
        let hops = voices.map(|(name, solo)| {
            let hops = noted(&demo_audio(solo, 60.0));
            put(&to.join(format!("demo/{name}.hops")), &written(&hops));
            hops.len()
        });
        say("demo", &hops);
    }
}

/// Holds what the nets were shown of every hop to what their lessons would
/// have shown them of the same sound.
fn as_in_the_lessons(hops: &[Noted], audio: &[f32], rate: u32) {
    let shown = train::looks(&train::mono(audio), rate);
    let far = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    for (i, hop) in hops.iter().enumerate().skip(FRAMES) {
        assert!(far(&hop.frame.short, &shown[i].short) < 1e-3, "{rate} Hz, hop {i}");
        assert!(far(&hop.frame.long, &shown[i].long) < 1e-3, "{rate} Hz, hop {i}");
    }
}

/// What is noted is what was told and shown: as many hops as the sound has,
/// each with the net's own look, and nothing once nobody asks.
#[test]
fn every_hop_is_noted_where_it_is_asked_for() {
    let track = band::song("rock");
    let audio = &track.audio[..2 * 4 * RATE as usize];
    let hops = noted(audio);
    assert!(
        (hops.len() as i64 - 800).abs() <= 2,
        "{} hops in four seconds",
        hops.len()
    );
    assert!(hops.windows(2).all(|w| w[1].at > w[0].at) && (hops.last().unwrap().at - 4.0).abs() < 0.02);
    as_in_the_lessons(&hops, audio, RATE);
    assert!(
        (0..3).all(|v| hops.iter().any(|h| h.told[v])),
        "a kick, a snare and a hat"
    );
    assert!(NOTED.take().is_none(), "nothing is kept once it has been taken");
    assert_eq!(numbers(&hops[0]).len(), 8 + 2 * hops[0].new.len() + teach::FRAME);
}

/// On a device slower than usual, such as a headset's microphone, the nets
/// are shown what their lessons showed them at its rate, though all else
/// goes by a shorter stretch of the sound.
#[test]
fn a_slow_device_shows_the_nets_what_their_lessons_did() {
    let song = &band::song("rock").audio[..2 * 3 * RATE as usize];
    for rate in [8_000, 16_000, 24_000] {
        let mut audio = Vec::new();
        Resampler::new(RATE, rate).process(song, &mut audio);
        NOTED.set(Some(Vec::new()));
        let (tap, mut a) = (Tap::new(), Analysis::new());
        tap.set_rate(rate);
        for piece in audio.chunks(2 * rate as usize / 100) {
            tap.push_interleaved(piece, 2);
            a.update(Some(&tap), 0.01);
        }
        let hops = NOTED.take().unwrap_or_default();
        assert!(hops.len() > 500, "{rate} Hz: {} hops in three seconds", hops.len());
        as_in_the_lessons(&hops, &audio, rate);
    }
}
