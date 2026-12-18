//! Writes out what the nets that weigh up a song are taught on: every
//! song of a folder, heard by the analyzer and summed up as looks
//! (looks.rs). The teaching itself is done by the scripts in `teach/`,
//! which read what is written here and write the weights the app reads.
//!
//!   BUTTERCANDY_FROM=~/buttercandy-teach/music BUTTERCANDY_TO=~/buttercandy-teach/looks/music \
//!     cargo test --release --locked write_looks -- --ignored --nocapture
//!
//! Every sound file under `BUTTERCANDY_FROM` (in folders within folders)
//! is written to the same place under `BUTTERCANDY_TO`, with `.looks`
//! after its name; one that is there already, whole, is left alone, so a
//! folder that has grown is caught up with (and one written when a look
//! held other numbers than it does now is written anew).
//! `BUTTERCANDY_ONLY=<name>` takes only
//! files of that name (`mix.flac`, for a set that keeps each song in a
//! folder with its parts beside it), and `BUTTERCANDY_RATE=<hertz>` hears
//! them at that sample rate (48000 if not given).
//!
//! Where `BUTTERCANDY_CAPTURE` names a capture condition (capture.rs), the
//! songs are heard through it, and a file `CAPTURE` in the folder says so:
//! no others are ever written among them. With `draw`, each song is heard
//! through a room, a speaker and a microphone drawn for it alone, as
//! `DRAWN.tsv` says beside them (a line for each song, in no order).
//!
//! `write_sound`, told the same two folders, writes each song out as the
//! app decodes it (a `.wav` at 44100 hertz, in stereo), for the outside
//! nets that mark a song's beats, chords and players (`teach/README.md`):
//! they then hear exactly what the looks were made from, to the sample.
//!
//! A `.looks` file is: the eight bytes `bclooks1`; how many numbers a
//! look holds and how many looks there are (two u32); how many looks
//! there are to a second, and the sample rate the song was heard at (two
//! f32); then the looks, each number an f32. All little-endian.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use super::analysis::Analysis;
use super::band::Rng;
use super::capture;
use super::changes::{self, How};
use super::drums;
use super::looks::{A_SECOND, Look, WIDTH};
use super::player;
use super::real::each;
use super::ring::Tap;

/// The sound files told by their names' endings.
const SOUNDS: [&str; 9] = ["mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "aiff", "aif"];

/// Every look of a piece of music (stereo, at `rate`), as the app would
/// take them: through the capture condition `BUTTERCANDY_CAPTURE` names, or
/// with `draw` through one drawn for the piece, if it names one.
pub fn looks_of(audio: &[f32], rate: u32) -> Vec<Look> {
    let mut a = Analysis::new();
    a.looks = Some(Vec::new());
    if let Some(c) = capture::for_teaching(audio) {
        capture::hand_over(&c, audio, rate, &mut a, 100.0, |_, _| {});
        return a.looks.take().unwrap_or_default();
    }
    let tap = Tap::new();
    tap.set_rate(rate);
    for chunk in audio.chunks(2 * rate as usize / 100) {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
    }
    a.looks.take().unwrap_or_default()
}

/// Whether a `.looks` file is there, of looks as they are now, and all of
/// it (not one of an older make, or cut short as it was written).
fn whole(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 16];
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    if file.read_exact(&mut head).is_err() {
        return false;
    }
    let word = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]) as u64;
    &head[..8] == b"bclooks1"
        && word(8) == WIDTH as u64
        && file
            .metadata()
            .is_ok_and(|m| m.len() == 24 + 4 * WIDTH as u64 * word(12))
}

/// A `.looks` file's bytes.
pub fn written(looks: &[Look], rate: u32) -> Vec<u8> {
    let mut bytes = b"bclooks1".to_vec();
    bytes.extend((WIDTH as u32).to_le_bytes());
    bytes.extend((looks.len() as u32).to_le_bytes());
    bytes.extend((A_SECOND as f32).to_le_bytes());
    bytes.extend((rate as f32).to_le_bytes());
    for look in looks {
        bytes.extend(look.iter().flat_map(|n| n.to_le_bytes()));
    }
    bytes
}

/// Every sound file under `dir`, as a path from it, in order.
fn sounds(dir: &Path, under: &Path, only: Option<&str>, found: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir.join(under)) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read.filter_map(|entry| Some(entry.ok()?.path())).collect();
    entries.sort();
    for path in entries {
        let Some(name) = path.file_name() else { continue };
        let here = under.join(name);
        if path.is_dir() {
            sounds(dir, &here, only, found);
            continue;
        }
        let ending = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let named = only.is_none_or(|only| name.to_str() == Some(only));
        if named && SOUNDS.contains(&ending.as_str()) {
            found.push(here);
        }
    }
}

/// Every sound file under `dir`, as a path from it, in order.
pub fn sounds_in(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    sounds(dir, Path::new(""), None, &mut found);
    found
}

/// Refuses to write looks into `to` unless it holds looks heard as they are
/// asked for now. Heard through a capture condition (`BUTTERCANDY_CAPTURE`,
/// `draw` among them), the folder is stamped with it in a file `CAPTURE`
/// (one with no stamp must be new or empty); heard with none, it must have
/// no stamp. So looks heard otherwise are never mixed in with these, nor
/// written over them.
pub(super) fn stamped(to: &Path) {
    let file = to.join("CAPTURE");
    match (capture::kept_as(), std::fs::read(&file).ok()) {
        (None, None) => {}
        (None, Some(_)) => panic!("{} holds looks heard through a capture condition", to.display()),
        (Some((_, stamp)), Some(have)) => {
            assert!(
                have == stamp,
                "{} holds looks heard through another condition",
                to.display()
            );
        }
        (Some((_, stamp)), None) => {
            let empty = std::fs::read_dir(to).map_or(true, |mut entries| entries.next().is_none());
            assert!(empty, "{} holds looks heard with no capture condition", to.display());
            std::fs::create_dir_all(to).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
            std::fs::write(&file, stamp).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        }
    }
}

fn folder(name: &str) -> PathBuf {
    let given = std::env::var(name).unwrap_or_else(|_| panic!("{name} names no folder"));
    match given.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(given),
    }
}

#[test]
#[ignore = "writes what the nets are taught on; needs BUTTERCANDY_FROM and BUTTERCANDY_TO"]
fn write_looks() {
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let only = std::env::var("BUTTERCANDY_ONLY").ok();
    let rate: u32 = std::env::var("BUTTERCANDY_RATE")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(48_000);
    stamped(&to);
    let mut found = Vec::new();
    sounds(&from, Path::new(""), only.as_deref(), &mut found);
    let out = |song: &Path| {
        let mut name = song.as_os_str().to_owned();
        name.push(".looks");
        to.join(name)
    };
    let all = found.len();
    found.retain(|song| !whole(&out(song)));
    println!(
        "{all} sound files under {}, {} still to hear",
        from.display(),
        found.len()
    );
    let done = std::sync::atomic::AtomicUsize::new(0);
    // (Where each song draws a condition of its own, which one is kept
    // beside the looks: a line each, before the song's looks are there.)
    let drawn = std::sync::Mutex::new(to.join("DRAWN.tsv"));
    let results = each(&found, |song| -> Result<f64, String> {
        let audio = player::decode(&from.join(song), rate)?;
        // (One song in thousands that the analyzer falls over on is named
        // with those that could not be read, and the others are heard.)
        let looks = catch_unwind(AssertUnwindSafe(|| looks_of(&audio, rate)))
            .map_err(|_| "the analyzer fell over on it".to_string())?;
        let path = out(song);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        if let Some(c) = capture::for_teaching(&audio).filter(|c| c.salt == capture::TEACH_SALT) {
            let line = format!("{}\t{}\t{c:?}\n", song.display(), c.name);
            let file = drawn.lock().unwrap();
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&*file)
                .and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()))
                .map_err(|e| e.to_string())?;
        }
        // (Written whole or not at all: under another name first.)
        let unfinished = path.with_extension("part");
        std::fs::write(&unfinished, written(&looks, rate)).map_err(|e| e.to_string())?;
        std::fs::rename(&unfinished, &path).map_err(|e| e.to_string())?;
        let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if n.is_multiple_of(100) {
            println!("{n} heard");
        }
        Ok(looks.len() as f64 / A_SECOND as f64)
    });
    let mut hours = 0.0;
    for (song, result) in found.iter().zip(&results) {
        match result {
            Ok(seconds) => hours += seconds / 3600.0,
            Err(why) => println!("{}: {why}", song.display()),
        }
    }
    println!(
        "{} heard, {:.1} hours of music; {} could not be read",
        results.iter().filter(|r| r.is_ok()).count(),
        hours,
        results.iter().filter(|r| r.is_err()).count(),
    );
}

/// A `.wav` file's bytes: `audio` (stereo, at `rate`) as sixteen-bit
/// samples.
pub fn wav_written(audio: &[f32], rate: u32) -> Vec<u8> {
    let data = (audio.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 4).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in audio {
        bytes.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    bytes
}

#[test]
#[ignore = "writes each song out as the app decodes it; needs BUTTERCANDY_FROM and BUTTERCANDY_TO"]
fn write_sound() {
    const RATE: u32 = 44_100;
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let mut found = Vec::new();
    sounds(&from, Path::new(""), None, &mut found);
    let out = |song: &Path| {
        let mut name = song.as_os_str().to_owned();
        name.push(".wav");
        to.join(name)
    };
    let all = found.len();
    found.retain(|song| !out(song).exists());
    println!(
        "{all} sound files under {}, {} still to write",
        from.display(),
        found.len()
    );
    let results = each(&found, |song| -> Result<(), String> {
        let audio = player::decode(&from.join(song), RATE)?;
        let path = out(song);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let unfinished = path.with_extension("part");
        std::fs::write(&unfinished, wav_written(&audio, RATE)).map_err(|e| e.to_string())?;
        std::fs::rename(&unfinished, &path).map_err(|e| e.to_string())
    });
    for (song, result) in found.iter().zip(&results) {
        if let Err(why) = result {
            println!("{}: {why}", song.display());
        }
    }
    println!(
        "{} written; {} could not be read",
        results.iter().filter(|r| r.is_ok()).count(),
        results.iter().filter(|r| r.is_err()).count(),
    );
}

/// A piece of music (stereo, at `rate`) as the one channel the drum net's
/// looks are taken of: as it is, or as it comes through the condition
/// `BUTTERCANDY_CAPTURE` names (`draw` draws one for each piece), at the same
/// rate whatever the device's own, so that the looks of the two are in step.
pub fn one_channel(audio: &[f32], rate: u32) -> Vec<f32> {
    let Some(mut c) = capture::for_teaching(audio) else {
        return super::train::mono(audio);
    };
    c.deliver.rate = rate;
    let heard = c.apply(audio, rate, capture::seed_of(audio));
    let channels = heard.channels as f32;
    let mean = |frame: &[f32]| frame.iter().sum::<f32>() / channels;
    heard.audio.chunks_exact(heard.channels).map(mean).collect()
}

/// A `.frames` file's bytes: what the drum net is shown of a piece of
/// music heard at `rate`, hop by hop (drums.rs). Each look's numbers in
/// the order: the bands of the short look, the same slowed, the long
/// look's, how like noise the new sound is, and the same lower down.
pub fn frames_written(frames: &[drums::Frame], rate: u32) -> Vec<u8> {
    let mut bytes = b"bcframe1".to_vec();
    bytes.extend((FRAME as u32).to_le_bytes());
    bytes.extend((frames.len() as u32).to_le_bytes());
    bytes.extend((1.0 / super::analysis::PACE as f32).to_le_bytes());
    bytes.extend((rate as f32).to_le_bytes());
    for f in frames {
        let parts: [&[f32]; 5] = [&f.short, &f.slow, &f.long, &f.noise, &f.low_noise];
        bytes.extend(parts.iter().flat_map(|part| part.iter()).flat_map(|n| n.to_le_bytes()));
    }
    bytes
}

/// How many numbers a look of the drum net's holds.
pub const FRAME: usize = 2 * drums::SHORT + drums::LONG + drums::NOISE + drums::LOW_NOISE;

/// Writes what the drum net is shown of every sound file under
/// `BUTTERCANDY_FROM` to the same place under `BUTTERCANDY_TO`, with
/// `.frames` after its name: for `teach/teach_drums.py`, which teaches
/// the net on recordings whose every hit is known. `BUTTERCANDY_ONLY` as
/// for `write_looks`; `BUTTERCANDY_EVERY=<n>` takes every nth file. One
/// file in three is heard at 44.1 kHz and the rest at 48 kHz, as devices
/// run at either (which, goes by the file's place in the list).
///
/// `BUTTERCANDY_LIST` names a file of those to hear, one to a line, each a
/// path under `BUTTERCANDY_FROM` and after a tab, if it is to be another
/// than its place would give, the rate it is heard at. And
/// `BUTTERCANDY_CAPTURE` names a condition they are heard through
/// (capture.rs; `draw` draws one for each), in step with the clean looks.
///
/// A `.frames` file is as a `.looks` file is, with `bcframe1` at its
/// head and two hundred looks to the second.
#[test]
#[ignore = "writes what the nets are taught on; needs BUTTERCANDY_FROM and BUTTERCANDY_TO"]
fn write_drum_frames() {
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let only = std::env::var("BUTTERCANDY_ONLY").ok();
    let every: usize = std::env::var("BUTTERCANDY_EVERY")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    let mut found = Vec::new();
    sounds(&from, Path::new(""), only.as_deref(), &mut found);
    let mut found: Vec<(usize, PathBuf)> = found.into_iter().enumerate().step_by(every.max(1)).collect();
    let list = std::env::var_os("BUTTERCANDY_LIST").map(|list| {
        let list = std::fs::read_to_string(list).expect("BUTTERCANDY_LIST names a file");
        let line = |line: &str| {
            let (song, rate) = line.split_once('\t').unwrap_or((line, ""));
            (PathBuf::from(song), rate.trim().parse::<u32>().ok())
        };
        list.lines().map(line).collect::<std::collections::HashMap<_, _>>()
    });
    found.retain(|(_, song)| list.as_ref().is_none_or(|list| list.contains_key(song)));
    stamped(&to);
    let out = |song: &Path| {
        let mut name = song.as_os_str().to_owned();
        name.push(".frames");
        to.join(name)
    };
    let all = found.len();
    let found: Vec<(usize, PathBuf)> = found.into_iter().filter(|(_, song)| !out(song).exists()).collect();
    println!(
        "{all} sound files of {} taken, {} still to hear",
        from.display(),
        found.len()
    );
    let results = each(&found, |(i, song)| -> Result<f64, String> {
        let said = list.as_ref().and_then(|list| *list.get(song)?);
        let rate = said.unwrap_or(if i % 3 == 0 { 44_100 } else { 48_000 });
        let audio = player::decode(&from.join(song), rate)?;
        let mono = one_channel(&audio, rate);
        let frames = super::train::looks(&mono, rate);
        let bytes = frames_written(&frames, rate);
        let path = out(song);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let unfinished = path.with_extension("part");
        std::fs::write(&unfinished, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&unfinished, &path).map_err(|e| e.to_string())?;
        Ok(frames.len() as f64 * super::analysis::PACE)
    });
    for ((_, song), result) in found.iter().zip(&results) {
        if let Err(why) = result {
            println!("{}: {why}", song.display());
        }
    }
    println!(
        "{} heard, {:.1} hours of music; {} could not be read",
        results.iter().filter(|r| r.is_ok()).count(),
        results.iter().flatten().sum::<f64>() / 3600.0,
        results.iter().filter(|r| r.is_err()).count(),
    );
}

/// Songs joined as sound, the way one follows another when music plays
/// (changes.rs has the ways), and heard as the app hears: what the mind's
/// teaching is checked against. Songs are summed up one by one for the
/// teaching, each by an analyzer that had heard nothing before it, and
/// laid end to end as looks; here the analyzer has been listening all
/// along, as it has in the app, so this is the truer test.
///
/// `BUTTERCANDY_LIST` names a file of songs, one to a line, each a path
/// under `BUTTERCANDY_FROM` (the songs kept back from the teaching:
/// `teach/joined.py` writes it). Each is joined to another of the list in
/// every way, and the looks written to a folder of that way's name under
/// `BUTTERCANDY_TO`, with a `.at` file beside each saying, in seconds,
/// where the song changes (`change`) or the same song goes on (`same`).
#[test]
#[ignore = "writes what the nets are checked on; needs BUTTERCANDY_FROM, BUTTERCANDY_LIST and BUTTERCANDY_TO"]
fn write_joined_looks() {
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let list = std::fs::read_to_string(folder("BUTTERCANDY_LIST")).expect("BUTTERCANDY_LIST names a file");
    let songs: Vec<PathBuf> = list.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    let n = songs.len();
    assert!(n >= 4, "a few songs to join");
    stamped(&to);
    const RATE: u32 = 48_000;
    let jobs: Vec<(How, usize)> = How::JOINED
        .iter()
        .flat_map(|&how| (0..n).map(move |i| (how, i)))
        .collect();
    let results = each(&jobs, |&(how, i)| -> Result<f64, String> {
        let a = player::decode(&from.join(&songs[i]), RATE)?;
        let b = match how {
            How::Sought | How::Paused => Vec::new(),
            _ => player::decode(&from.join(&songs[(i + n / 2 + 3) % n]), RATE)?,
        };
        let heard = changes::heard(how, &a, &b);
        let looks = looks_of(&heard.audio, RATE);
        let dir = to.join(how.name().replace(' ', "-"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let at: String = heard
            .changes
            .iter()
            .map(|t| format!("change {t:.3}\n"))
            .chain(heard.sought.iter().map(|t| format!("same {t:.3}\n")))
            .collect();
        std::fs::write(dir.join(format!("{i:04}.at")), at).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{i:04}.looks")), written(&looks, RATE)).map_err(|e| e.to_string())?;
        Ok(looks.len() as f64 / A_SECOND as f64)
    });
    for ((how, i), result) in jobs.iter().zip(&results) {
        if let Err(why) = result {
            println!("{} {}: {why}", how.name(), songs[*i].display());
        }
    }
    println!(
        "{} streams written, {:.1} hours; {} could not be",
        results.iter().filter(|r| r.is_ok()).count(),
        results.iter().flatten().sum::<f64>() / 3600.0,
        results.iter().filter(|r| r.is_err()).count(),
    );
}

/// Streams of music joined as sound for the mind to be taught on, beside
/// the songs laid end to end as looks: `BUTTERCANDY_STREAMS` of them (a
/// thousand, if not given), three minutes each, of the songs
/// `BUTTERCANDY_LIST` names under `BUTTERCANDY_FROM` (the songs taught on:
/// `teach/joined.py --taught` writes the list), following each other in
/// ways picked at random (`changes::mixed`), each stream heard through by
/// an analyzer that goes on listening. Written to `BUTTERCANDY_TO` as
/// numbered `.looks` files, with a `.at` file beside each: `change` and
/// the second a song takes over, `fade` and the seconds one fades in from
/// and to, `same` and the second the same song goes on. A stream already
/// written is left alone.
#[test]
#[ignore = "writes what the nets are taught on; needs BUTTERCANDY_FROM, BUTTERCANDY_LIST and BUTTERCANDY_TO"]
fn write_mixed_looks() {
    let (from, to) = (folder("BUTTERCANDY_FROM"), folder("BUTTERCANDY_TO"));
    let list = std::fs::read_to_string(folder("BUTTERCANDY_LIST")).expect("BUTTERCANDY_LIST names a file");
    let songs: Vec<PathBuf> = list.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    let number = |name: &str, or: usize| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (streams, seed) = (number("BUTTERCANDY_STREAMS", 1000), number("BUTTERCANDY_SEED", 1));
    const RATE: u32 = 48_000;
    stamped(&to);
    std::fs::create_dir_all(&to).expect("BUTTERCANDY_TO can be made");
    let todo: Vec<usize> = (0..streams)
        .filter(|i| !to.join(format!("{i:05}.looks")).exists())
        .collect();
    println!(
        "{streams} streams of {} songs, {} still to write",
        songs.len(),
        todo.len()
    );
    let hours = each(&todo, |&i| {
        let mut rng = Rng((seed as u32).wrapping_mul(0x9E37_79B9) ^ (i as u32 + 1).wrapping_mul(0x85EB_CA6B) | 1);
        let heard = changes::mixed(181.0, songs.len(), &mut rng, |which| {
            player::decode(&from.join(&songs[which]), RATE).ok()
        });
        let looks = looks_of(&heard.audio, RATE);
        let at: String = heard
            .changes
            .iter()
            .map(|t| format!("change {t:.3}\n"))
            .chain(heard.fades.iter().map(|(a, b)| format!("fade {a:.3} {b:.3}\n")))
            .chain(heard.sought.iter().map(|t| format!("same {t:.3}\n")))
            .collect();
        std::fs::write(to.join(format!("{i:05}.at")), at).expect("written");
        let unfinished = to.join(format!("{i:05}.part"));
        std::fs::write(&unfinished, written(&looks, RATE)).expect("written");
        std::fs::rename(&unfinished, to.join(format!("{i:05}.looks"))).expect("written");
        looks.len() as f64 / A_SECOND as f64 / 3600.0
    });
    println!(
        "{} streams written, {:.1} hours",
        hours.len(),
        hours.iter().sum::<f64>()
    );
}

/// The same of the test band's made-up songs (band.rs), into the folder
/// `band` under `BUTTERCANDY_TO`: enough to try the teaching scripts on
/// with no music at hand.
#[test]
#[ignore = "writes what the nets are taught on; needs BUTTERCANDY_TO"]
fn write_band_looks() {
    let to = folder("BUTTERCANDY_TO").join("band");
    stamped(&to);
    std::fs::create_dir_all(&to).expect("a folder to write to");
    each(&super::band::SONGS, |name| {
        let track = super::band::song(name);
        let looks = looks_of(&track.audio, super::band::RATE);
        std::fs::write(to.join(format!("{name}.looks")), written(&looks, super::band::RATE)).expect("written");
    });
    println!("{} songs written to {}", super::band::SONGS.len(), to.display());
}

#[test]
fn looks_are_written_as_they_are_read() {
    // A second of a tone: twenty looks, give or take the one under way.
    let audio: Vec<f32> = (0..48_000)
        .flat_map(|i| {
            let s = 0.3 * (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin();
            [s, s]
        })
        .collect();
    let looks = looks_of(&audio, 48_000);
    assert!((19..=20).contains(&looks.len()), "{} looks of a second", looks.len());
    let bytes = written(&looks, 48_000);
    assert_eq!(&bytes[..8], b"bclooks1");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!((word(8) as usize, word(12) as usize), (WIDTH, looks.len()));
    assert_eq!(bytes.len(), 24 + 4 * WIDTH * looks.len());
    let last = f32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
    assert_eq!(last, looks.last().unwrap()[WIDTH - 1]);
    // And the tone is in them: its band stands far above the rest.
    let look = looks.last().unwrap();
    let loudest = look[..super::looks::BANDS].iter().cloned().fold(0.0, f32::max);
    let all: f32 = look[..super::looks::BANDS].iter().sum();
    assert!(loudest > 0.3 * all && all > 1e-3, "loudest {loudest} of {all}");
}
