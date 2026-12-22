//! What the analyzer understands of music, measured: one file for each
//! thing it is taught to hear (the room and the microphone, the grid's
//! hold, songs back to back, the tempo's level, the song's arc, phrases
//! and parts, the pull of the harmony, who plays what, and what presets
//! show of it), and here what they share. Like real.rs, these only
//! measure, on recordings that are not this project's to give out.

mod arc;
mod capture;
mod changes;
mod drums;
mod grid;
mod level;
mod phrase;
mod presets;
mod pull;
mod roles;
mod tells;

use super::analysis::Analysis;
use super::band::{self, RATE, Track};
use super::judge::Score;
use super::player;
use super::real::{self, each};
use super::ring::Tap;

/// What each piece keeps of one of the band's songs heard at one frame rate
/// for the scoreboard (judge.rs), in its own file: what it gathered frame
/// by frame, and its score against the band's truth, which it reads from
/// the song (`Track`) itself.
#[derive(Default)]
pub(super) struct Band {
    arc: arc::Band,
    changes: changes::Band,
    grid: grid::Band,
    level: level::Band,
    phrase: phrase::Band,
    presets: presets::Band,
    pull: pull::Band,
    roles: roles::Band,
}

/// The analyzer after each frame of a song of the band's, `t` seconds in.
pub(super) fn band_frame(band: &mut Band, t: f64, a: &Analysis) {
    arc::band_frame(&mut band.arc, t, a);
    changes::band_frame(&mut band.changes, t, a);
    grid::band_frame(&mut band.grid, t, a);
    level::band_frame(&mut band.level, t, a);
    phrase::band_frame(&mut band.phrase, t, a);
    presets::band_frame(&mut band.presets, t, a);
    pull::band_frame(&mut band.pull, t, a);
    roles::band_frame(&mut band.roles, t, a);
}

/// The song heard through: each piece scores it against its truth.
pub(super) fn band_song(band: &mut Band, track: &Track) {
    arc::band_song(&mut band.arc, track);
    changes::band_song(&mut band.changes, track);
    grid::band_song(&mut band.grid, track);
    level::band_song(&mut band.level, track);
    phrase::band_song(&mut band.phrase, track);
    presets::band_song(&mut band.presets, track);
    pull::band_song(&mut band.pull, track);
    roles::band_song(&mut band.roles, track);
}

/// Each piece's lines for the band's songs heard at one frame rate (`set`,
/// as their scores are kept), which the scoreboard prints after its own,
/// below a line `-- new --`.
pub(super) fn band_lines(set: &str, songs: &[&Score], lines: &mut Vec<String>) {
    let songs: Vec<(&Score, &Band)> = songs.iter().map(|s| (*s, &s.trials)).collect();
    arc::band_lines(set, &songs.iter().map(|(s, b)| (*s, &b.arc)).collect::<Vec<_>>(), lines);
    changes::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.changes)).collect::<Vec<_>>(),
        lines,
    );
    grid::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.grid)).collect::<Vec<_>>(),
        lines,
    );
    level::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.level)).collect::<Vec<_>>(),
        lines,
    );
    phrase::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.phrase)).collect::<Vec<_>>(),
        lines,
    );
    presets::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.presets)).collect::<Vec<_>>(),
        lines,
    );
    pull::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.pull)).collect::<Vec<_>>(),
        lines,
    );
    roles::band_lines(
        set,
        &songs.iter().map(|(s, b)| (*s, &b.roles)).collect::<Vec<_>>(),
        lines,
    );
}

/// A running hash of numbers, bit for bit (FNV-1a, 64 bits): two hearings
/// hash alike only if every number in them is the same.
#[derive(Clone, Copy)]
struct Hash(u64);

impl Hash {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn f32s(&mut self, numbers: &[f32]) {
        for n in numbers {
            self.bytes(&n.to_bits().to_le_bytes());
        }
    }

    fn u64(&mut self, n: u64) {
        self.bytes(&n.to_le_bytes());
    }
}

/// What a hearing of a piece of music comes to: a hash of every number the
/// grid is told at every hop (`Told`), of the frames at which a song was
/// told, and of what is shown each frame; and how many songs were told.
#[derive(Clone, Copy)]
struct Digest {
    told: u64,
    tells: u64,
    shown: u64,
    songs: usize,
}

/// What is shown of the music at a frame: what the picture, the readout
/// and the presets are given of it, but for the spectrum (`tex`, which is
/// hashed too), and for some that no digest sees: the chord and the key
/// before this one, the bass's note, the feel, the spectrum's history, and
/// what is sensed beyond these (`sense`). A change in one of those alone
/// must be looked for by itself. (They are not added here, so that a digest
/// stays one to compare with those kept from before.)
fn shown(a: &Analysis) -> Vec<f32> {
    let (form, grid, chords) = (&a.form, &a.grid, &a.chords);
    let mut out = vec![
        form.songs,
        form.song_age,
        form.song_for,
        form.part as f32,
        form.part_for,
        form.changes,
        form.age,
        form.build,
        form.drops,
        form.drop_age,
        form.next_in,
        form.drop_in,
        form.kind as f32,
        form.kind_sure,
        form.coming,
        form.told_late,
        grid.tempo,
        grid.beat,
        grid.bar,
        grid.lock,
        grid.bars,
        grid.beat_of_bar,
        grid.meter() as f32,
        grid.first() as f32,
        chords.chord.root as f32,
        chords.chord.minor as u8 as f32,
        chords.sure,
        chords.held,
        chords.key.root as f32,
        chords.key.minor as u8 as f32,
        chords.key_sure,
        a.bass,
        a.mid,
        a.treb,
        a.level,
        a.bassline,
        a.melody,
        a.pitch,
        a.centroid,
        a.energy,
        a.harmony,
        a.tonal,
        a.phase,
        a.idle,
        a.singing,
        a.width,
        a.balance,
        a.stereo,
    ];
    let beats = grid.beats().to_bits();
    out.extend([(beats >> 32) as u32, beats as u32].map(f32::from_bits));
    for onset in a.onsets.iter().chain([&a.beat, &a.note]) {
        out.extend([onset.pulse, onset.count]);
        out.extend(onset.ages);
        out.extend(onset.hits);
    }
    out.extend(a.note_pitch);
    out.extend(a.chroma);
    out.extend(a.playing);
    if let Some(mind) = a.mind() {
        out.extend(mind.answers);
        out.push(mind.alike());
    }
    out
}

/// `audio` (48 kHz stereo) as `a` hears it, ten milliseconds of it a frame;
/// and where `follow`, shown where the music is each frame as the app does
/// for music from elsewhere.
fn digest(audio: &[f32], mut a: Analysis, follow: bool) -> Digest {
    let tap = Tap::new();
    a.told = Some(Vec::new());
    let (mut told, mut tells, mut seen) = (Hash::new(), Hash::new(), Hash::new());
    let (mut songs, mut count) = (a.form.songs, 0);
    for (frame, chunk) in audio.chunks(2 * RATE as usize / 100).enumerate() {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
        if follow {
            a.follow(None);
        }
        for hop in a.told.as_mut().expect("kept").drain(..) {
            told.f32s(&hop.numbers());
        }
        if a.form.songs != songs {
            (songs, count) = (a.form.songs, count + 1);
            tells.u64(frame as u64);
        }
        seen.f32s(&shown(&a));
        seen.bytes(&a.tex);
    }
    Digest {
        told: told.0,
        tells: tells.0,
        shown: seen.0,
        songs: count,
    }
}

/// A piece heard twice: by the analyzer alone, as real.rs hears what it
/// keeps (`BUTTERCANDY_CACHE`), and as the app hears music from elsewhere,
/// with the mind telling of songs and the music followed each frame.
fn both(audio: &[f32]) -> [Digest; 2] {
    [
        digest(audio, Analysis::new(), false),
        digest(audio, Analysis::new().mindful(), true),
    ]
}

/// Where a piece of music to digest is.
enum Source {
    File(std::path::PathBuf),
    Band(&'static str),
}

impl Source {
    fn audio(&self) -> Vec<f32> {
        match self {
            Source::File(path) => player::decode(path, RATE).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
            Source::Band(name) => band::song(name).audio,
        }
    }
}

/// Every `n`th of a set, from the first: `n` even, so that all are of the
/// half that choices are made on.
fn spread<T>(all: Vec<T>, count: usize) -> Vec<T> {
    let step = (all.len() / count) & !1;
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| step > 0 && i % step == 0 && i / step < count)
        .map(|(_, piece)| piece)
        .collect()
}

/// What the analyzer makes of some music heard afresh, nothing kept: a
/// hash of every number the grid is told at every hop, of every song told
/// and of what is shown each frame, a set at a time and for all of them.
/// The measures that replay what was heard once (real.rs, with
/// `BUTTERCANDY_CACHE`) cannot see a change to the hearing; this can. A
/// change meant to leave the hearing as it was must leave every hash here
/// as it was. Heard: 20 Ballroom excerpts and 5 RWC songs, spread across
/// each set (all of the half that choices are made on), and the band's
/// songs.
///
///   cargo test --release --locked hearing_digest -- --ignored --nocapture
#[test]
#[ignore = "needs the recordings; prints a digest"]
fn hearing_digest() {
    let sets: [(&str, Vec<Source>); 3] = [
        (
            "ballroom",
            spread(real::ballroom(), 20)
                .into_iter()
                .map(|(_, _, audio, _)| Source::File(audio))
                .collect(),
        ),
        (
            "rwc-p",
            spread(real::rwc(), 5)
                .into_iter()
                .map(|(_, audio, _)| Source::File(audio))
                .collect(),
        ),
        ("band", band::SONGS.iter().map(|&name| Source::Band(name)).collect()),
    ];
    println!(
        "the hearing, heard afresh (nothing kept): for each set, a hash of every number the grid is told at every hop, of the frames songs were told at, and of what is shown each frame; by the analyzer alone, then as the app hears music from elsewhere"
    );
    println!(
        "{:9} {:>6} {:>7} | {:16} {:16} {:16} | {:16} {:16} {:16} | songs told | all",
        "set", "pieces", "minutes", "told", "tells", "shown", "told (app)", "tells (app)", "shown (app)"
    );
    let mut all = Hash::new();
    for (name, pieces) in &sets {
        if pieces.is_empty() {
            println!("{name}: not there (looked in {})", real::root().display());
            continue;
        }
        let heard: Vec<(f64, [Digest; 2])> = each(pieces, |piece| {
            let audio = piece.audio();
            (audio.len() as f64 / 2.0 / RATE as f64 / 60.0, both(&audio))
        });
        let minutes: f64 = heard.iter().map(|(m, _)| m).sum();
        let mut hashes = [Hash::new(); 6];
        let mut songs = [0; 2];
        for (_, digests) in &heard {
            for (k, d) in digests.iter().enumerate() {
                hashes[3 * k].u64(d.told);
                hashes[3 * k + 1].u64(d.tells);
                hashes[3 * k + 2].u64(d.shown);
                songs[k] += d.songs;
            }
        }
        let mut set = Hash::new();
        for h in &hashes {
            set.u64(h.0);
        }
        all.u64(set.0);
        let [told, tells, seen, told_app, tells_app, seen_app] = hashes.map(|h| h.0);
        println!(
            "{name:9} {:>6} {minutes:>7.1} | {told:016x} {tells:016x} {seen:016x} | {told_app:016x} {tells_app:016x} {seen_app:016x} | {:>4} {:>5} | {:016x}",
            pieces.len(),
            songs[0],
            songs[1],
            set.0
        );
    }
    println!("all {:016x}", all.0);
}
