//! File playback: a decoder thread streams resampled stereo into a lock-free
//! ring that the output callback drains. The demo synth plays through it
//! too. Each piece decoded (or synthesised) is first heard by the scorer
//! (ahead.rs), a few seconds before the speakers have it.

use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3};
use symphonia::core::codecs::audio::{AudioCodecId, AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::FORMAT_ID_OGG;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::well_known::{METADATA_ID_APEV1, METADATA_ID_APEV2, METADATA_ID_ID3V1};
use symphonia::core::meta::{MetadataId, MetadataOptions, MetadataRevision, StandardTag};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase, Timestamp};

use super::AudioEvent;
use super::ahead::{self, Hit, Score, Scorer};
use super::demo::DemoSynth;
use super::id3;
use super::resample::Resampler;
use super::ring::SpscRing;
use super::survey::{self, Song, Surveyor};

/// Size of the decoded cover art handed to the UI.
pub const ART_SIZE: u32 = 256;

#[derive(Default, Clone)]
pub struct TrackInfo {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<f64>,
}

/// State shared between the decoder thread and the audio callback.
pub struct PlayerShared {
    pub ring: SpscRing,
    /// Decoder asks the callback to drop everything queued (load / seek).
    pub flush: AtomicBool,
    /// Id of the track whose final samples the decoder has queued (0 = none).
    pub eof: AtomicU64,
    /// Id of the track the callback has played to the end (0 = none).
    pub finished: AtomicU64,
    /// Frames played since the last flush.
    pub played: AtomicU64,
    /// Stream time (f64 bits) at the last flush.
    pub base: AtomicU64,
    /// Track length in seconds (f64 bits), 0 when unknown.
    pub duration: AtomicU64,
    /// Output device sample rate.
    pub rate: AtomicU32,
    /// How many frames the analyser's tap had been given when the callback
    /// last honoured a flush: the frame of the tap the stream since begins
    /// at.
    pub origin: AtomicU64,
    /// The score of the stream since the last flush, written by the decoder
    /// thread as it decodes and read by the render thread (never by the
    /// callback).
    pub score: Mutex<Score>,
    /// The file being played as it was heard through when it was loaded
    /// (survey.rs), as far as that has got: written by a thread of its
    /// own, read by the render thread.
    pub song: Mutex<Song>,
}

impl PlayerShared {
    pub fn new() -> Self {
        Self {
            // Room for over five seconds of stereo at 48 kHz, of which the
            // decoder keeps `ahead::REACH` queued.
            ring: SpscRing::new(1 << 20),
            flush: AtomicBool::new(false),
            eof: AtomicU64::new(0),
            finished: AtomicU64::new(0),
            played: AtomicU64::new(0),
            base: AtomicU64::new(0),
            duration: AtomicU64::new(0),
            rate: AtomicU32::new(48_000),
            origin: AtomicU64::new(0),
            score: Mutex::new(Score::default()),
            song: Mutex::new(Song::default()),
        }
    }

    /// For the audio callback, before it takes anything from the ring: if
    /// the decoder has asked, drop everything queued and restart the clock,
    /// noting that the stream now begins at frame `tap_at` of the tap.
    pub fn honour_flush(&self, tap_at: u64) {
        if self.flush.load(Ordering::Acquire) {
            self.ring.clear();
            self.played.store(0, Ordering::Relaxed);
            self.origin.store(tap_at, Ordering::Relaxed);
            self.flush.store(false, Ordering::Release);
        }
    }

    pub fn position(&self) -> f64 {
        let rate = self.rate.load(Ordering::Relaxed).max(1) as f64;
        f64::from_bits(self.base.load(Ordering::Relaxed)) + self.played.load(Ordering::Relaxed) as f64 / rate
    }

    pub fn duration(&self) -> f64 {
        f64::from_bits(self.duration.load(Ordering::Relaxed))
    }
}

pub enum Cmd {
    Load {
        id: u64,
        path: PathBuf,
    },
    /// Play the demo from its start.
    Demo,
    Seek(f64),
    Stop,
}

struct Stream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    resampler: Resampler,
    in_rate: u32,
    out_rate: u32,
    /// The last packet decoded, its channels interleaved.
    interleaved: Vec<f32>,
    stereo: Vec<f32>,
    /// Input frames still to discard after a seek landed early.
    skip: u64,
    done: bool,
    /// Whether the stream is MP3 (MPEG Layer III).
    mp3: bool,
    /// Whether the stream is MPEG audio, Layers I to III.
    mpeg: bool,
    /// Whether the decoder cuts what the file says to cut (see `Opened`).
    gapless: bool,
}

/// Take the title, artist, album and cover from `rev` that `info` and `art`
/// do not have yet: from the tags of the media as a whole, then of its
/// tracks.
fn read_tags(rev: &MetadataRevision, info: &mut TrackInfo, art: &mut Option<Vec<u8>>) {
    let tracks = rev.per_track.iter().map(|track| &track.metadata);
    for meta in std::iter::once(&rev.media).chain(tracks) {
        for tag in &meta.tags {
            let (slot, value) = match &tag.std {
                Some(StandardTag::TrackTitle(value)) => (&mut info.title, value),
                Some(StandardTag::Artist(value)) => (&mut info.artist, value),
                Some(StandardTag::Album(value)) => (&mut info.album, value),
                _ => continue,
            };
            let value = value.trim();
            if !value.is_empty() {
                slot.get_or_insert_with(|| value.to_string());
            }
        }
        if art.is_none()
            && let Some(visual) = meta.visuals.first()
        {
            *art = Some(visual.data.to_vec());
        }
    }
}

/// Tags kept at the end of a file, ID3v1 and APE: what they hold, an MP3's
/// ID3v2 tag holds too, and more (ID3v1 cuts every name at 30 letters).
const END_TAGS: [MetadataId; 3] = [METADATA_ID_ID3V1, METADATA_ID_APEV1, METADATA_ID_APEV2];

/// All of `format`'s tags, oldest first: any read while it was probed for
/// (at the end of the file, then at its start), then its own.
fn revisions(format: &mut dyn FormatReader) -> Vec<MetadataRevision> {
    let mut log = format.metadata();
    let mut revisions = Vec::new();
    while let Some(rev) = log.pop() {
        revisions.push(rev);
    }
    revisions.extend(log.current().cloned());
    revisions
}

struct Opened {
    format: Box<dyn FormatReader>,
    track_id: u32,
    params: AudioCodecParameters,
    time_base: Option<TimeBase>,
    /// The length the file gives, in frames.
    num_frames: Option<u64>,
    /// The encoder's delay the file gives, in frames.
    delay: Option<u32>,
    /// Whether the decoder cuts what the file says to cut: an encoder's
    /// delay and padding, and anything past the length it gives.
    gapless: bool,
    info: TrackInfo,
    art: Option<Vec<u8>>,
}

/// Append `decoded` to `stereo` as interleaved stereo (copied through
/// `interleaved`), and give its sample rate.
fn to_stereo(decoded: GenericAudioBufferRef<'_>, interleaved: &mut Vec<f32>, stereo: &mut Vec<f32>) -> u32 {
    let rate = decoded.spec().rate();
    let channels = decoded.spec().channels().count().max(1);
    decoded.copy_to_vec_interleaved(interleaved);
    match channels {
        1 => stereo.extend(interleaved.iter().flat_map(|&s| [s, s])),
        2 => stereo.extend_from_slice(interleaved),
        _ => stereo.extend(interleaved.chunks_exact(channels).flat_map(|f| [f[0], f[1]])),
    }
    rate
}

/// `dur` in `time_base`, in seconds.
fn in_seconds(dur: u64, time_base: TimeBase) -> f64 {
    dur as f64 * f64::from(time_base.numer.get()) / f64::from(time_base.denom.get())
}

/// The most silence one refused packet stands for, in frames: as long as
/// the longest packet of any format (a FLAC block), whatever a broken file
/// claims.
const MOST_SILENCE: u64 = 1 << 16;

/// The frames, at `rate`, of a packet that lasts `dur` in `time_base`.
fn silence(dur: u64, time_base: Option<TimeBase>, rate: u32) -> usize {
    let frames = match time_base {
        Some(tb) => (in_seconds(dur, tb) * f64::from(rate)).round() as u64,
        None => dur,
    };
    frames.min(MOST_SILENCE) as usize
}

/// MPEG audio, Layers I to III: symphonia reads all three with the one
/// reader, which guesses the length of a file that does not give it.
const MPEG: [AudioCodecId; 3] = [CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3];

/// The frames (samples per channel) in an MPEG audio frame, by its header:
/// 384 in Layer I, 1152 in Layer II, and in Layer III 1152 at the rates of
/// MPEG-1 and 576 at those of MPEG-2 and 2.5.
fn mpeg_frames(frame: &[u8]) -> Option<u64> {
    let &[0xff, bits, ..] = frame else { return None };
    match (bits >> 5, (bits >> 1) & 3, (bits >> 3) & 3) {
        (7, 3, _) => Some(384),
        (7, 2, _) | (7, 1, 3) => Some(1152),
        (7, 1, 0 | 2) => Some(576),
        _ => None,
    }
}

/// The delay of an MPEG audio decoder, in frames. Symphonia adds it to the
/// encoder's delay a LAME header gives, and gives it alone for a LAME
/// header whose delay was never filled in, as LAME wrote them before 3.90.
const DECODER_DELAY: u32 = 529;

impl Opened {
    /// An MPEG audio file that gives no encoder delay (in a LAME header) may
    /// give no length either (in a Xing, Info or VBRI header), or one it
    /// cannot be held to (old encoders wrote some wrong). Symphonia then
    /// guesses the length from the first frames, and with gapless playback on
    /// it ends the audio where the guess does: often a frame early, and far
    /// off either way if the bitrate varies. So the frames of such a file are
    /// counted, and if they are not what symphonia says, the file is decoded
    /// with nothing cut, and its length is theirs.
    fn needs_counting(&self) -> bool {
        MPEG.contains(&self.params.codec) && self.delay.is_none_or(|delay| delay <= DECODER_DELAY)
    }
}

fn open(path: &Path) -> Result<Opened, String> {
    let mut opened = open_with(path)?;
    if opened.needs_counting() {
        let counted = length(opened.format.as_mut(), opened.track_id);
        let right = counted.is_none() || counted == opened.num_frames;
        opened = open_with(path)?;
        if let (false, Some(frames), Some(rate)) = (right, counted, opened.params.sample_rate) {
            opened.gapless = false;
            opened.num_frames = counted;
            opened.info.duration = Some(frames as f64 / f64::from(rate));
        }
    }
    Ok(opened)
}

/// The length in frames (samples per channel) of the MPEG audio track
/// `track`, as its frames hold it, nothing cut, read through to the end;
/// None if the stream breaks off before its end.
fn length(format: &mut dyn FormatReader, track: u32) -> Option<u64> {
    let mut frames = 0;
    loop {
        match format.next_packet() {
            Ok(Some(packet)) if packet.track_id == track => frames += mpeg_frames(&packet.data)?,
            Ok(Some(_)) => {}
            Ok(None) => return Some(frames),
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Some(frames),
            Err(_) => return None,
        }
    }
}

/// `path` opened, to be decoded with gapless playback (an encoder's delay
/// and padding cut off, and the audio ended at the length the file gives);
/// `open` may turn that off.
fn open_with(path: &Path) -> Result<Opened, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    // The container, from where `mss` is, and any tags met on the way and
    // at the end of the file.
    let find =
        |mss| symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default());
    let mut frames = None;
    let mut format = match find(MediaSourceStream::new(Box::new(file), Default::default())) {
        Ok(format) => format,
        // Symphonia refuses a whole file over some ID3v2 frames it cannot
        // read. Then the audio is looked for from where the tags end, and
        // the tags are read a frame at a time (id3.rs).
        Err(e) => {
            let refused = format!("unsupported file ({e})");
            let mut file = File::open(path).map_err(|_| refused.clone())?;
            let Some(tags) = id3::read(&mut file) else {
                return Err(refused);
            };
            let mut mss = MediaSourceStream::new(Box::new(file), Default::default());
            mss.seek(SeekFrom::Start(tags.end)).map_err(|_| refused.clone())?;
            frames = Some(tags.frames);
            find(mss).map_err(|_| refused)?
        }
    };

    let mut info = TrackInfo::default();
    let mut art = None;
    // Tags live in the container, or around it: ID3v2 at the start of the
    // file, read while probing, or ID3v1 and APE at its end, read last. The
    // newest are read first: the container's own, then those at the start.
    let (end_tags, tags): (Vec<_>, Vec<_>) = revisions(format.as_mut())
        .into_iter()
        .rev()
        .partition(|rev| END_TAGS.contains(&rev.info.metadata));
    for rev in &tags {
        read_tags(rev, &mut info, &mut art);
    }
    // Symphonia passes over ID3v2 frames it cannot read (compressed ones,
    // as iTunes wrote some covers), or gives up on the rest of the tag. So
    // what is still missing is looked for in the frames of the tag, read a
    // frame at a time.
    let missing = info.title.is_none() || info.artist.is_none() || info.album.is_none() || art.is_none();
    let frames = match frames {
        Some(frames) => frames,
        None if missing => File::open(path)
            .ok()
            .and_then(|mut file| id3::read(&mut file))
            .map_or_else(Vec::new, |tags| tags.frames),
        None => Vec::new(),
    };
    for rev in frames.iter().chain(&end_tags) {
        read_tags(rev, &mut info, &mut art);
    }

    let track = format
        .first_track_known_codec(TrackType::Audio)
        .ok_or("no audio track")?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or("no audio track")?
        .clone();
    let (track_id, time_base, num_frames, delay) = (track.id, track.time_base, track.num_frames, track.delay);
    // How long the track lasts: in its own time, or in frames, or as the
    // file as a whole gives it. Symphonia's Ogg reader gives where a stream
    // ends as both, which is its length only if what plays begins at 0. What
    // plays begins where the stream's first page does (its start), past what
    // the decoder discards there (its delay), and never before 0: later in a
    // stream cut from a longer one.
    let start = if format.format_info().format == FORMAT_ID_OGG {
        u64::try_from(track.start_ts.get().saturating_add(i64::from(delay.unwrap_or(0)))).unwrap_or(0)
    } else {
        0
    };
    let media = format.media_info();
    info.duration = track
        .duration
        .zip(time_base)
        .map(|(dur, tb)| in_seconds(dur.get().saturating_sub(start), tb))
        .or_else(|| Some(num_frames?.saturating_sub(start) as f64 / f64::from(params.sample_rate?)))
        .or_else(|| Some(in_seconds(media.duration?.get(), media.time_base?)));
    Ok(Opened {
        format,
        track_id,
        params,
        time_base,
        num_frames,
        delay,
        gapless: true,
        info,
        art,
    })
}

/// How many songs of a list `scan` measures as it names them: as many as a
/// queue shows at once.
const SHOWN: usize = 50;

/// Read the tags and the duration of files without decoding any audio, and
/// send them on. A file that has to be read to its end for its duration can
/// take a hundred times as long as one that has not. So in a long list only
/// the first are, before all others have their names, and the rest in the end.
pub fn scan(items: Vec<(u64, PathBuf)>, events: &Sender<AudioEvent>) {
    let tell = |id, info| events.send(AudioEvent::Meta { id, info }).is_ok();
    let mut later = Vec::new();
    for (i, (id, path)) in items.into_iter().enumerate() {
        let opened = if i < SHOWN { open(&path) } else { open_with(&path) };
        let Ok(mut opened) = opened else { continue };
        if i >= SHOWN && opened.needs_counting() {
            opened.info.duration = None;
            later.push((id, path));
        }
        if !tell(id, opened.info) {
            return;
        }
    }
    for (id, path) in later {
        if let Ok(opened) = open(&path)
            && !tell(id, opened.info)
        {
            return;
        }
    }
}

/// Decode a whole file to interleaved stereo at `rate`.
pub fn decode(path: &Path, rate: u32) -> Result<Vec<f32>, String> {
    let mut stream = Stream::new(open(path)?, rate)?;
    let mut out = Vec::new();
    while stream.pump(rate, &mut out)? {}
    Ok(out)
}

fn decode_art(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = img.resize_to_fill(ART_SIZE, ART_SIZE, image::imageops::FilterType::Triangle);
    Some(img.to_rgba8().into_raw())
}

/// The cover of the file `id`, as it is in the file, if there is one.
struct Cover {
    id: u64,
    art: Option<Vec<u8>>,
}

impl Cover {
    /// Decode it and send it on.
    fn show(self, events: &Sender<AudioEvent>) {
        let rgba = self.art.as_deref().and_then(decode_art);
        let _ = events.send(AudioEvent::Art { id: self.id, rgba });
    }
}

/// A thread that decodes the covers it is sent: a large one takes longer than
/// all else there is to do before a file's first sound, and the music does
/// not wait for it. (Where there is no such thread, none can be sent, and
/// whoever tries decodes that cover itself.)
fn covers(events: Sender<AudioEvent>) -> Sender<Cover> {
    let (covers, waiting) = channel::<Cover>();
    let _ = std::thread::Builder::new().name("covers".into()).spawn(move || {
        while let Ok(cover) = waiting.recv() {
            // (Those of songs that were skipped meanwhile are not wanted.)
            waiting.try_iter().last().unwrap_or(cover).show(&events);
        }
    });
    covers
}

/// No file is at so low a rate but a broken one. (At a rate of nothing, what
/// is made of its first samples would never end.)
const LEAST_RATE: u32 = 1000;

fn playable(rate: u32) -> Result<u32, String> {
    match rate {
        ..LEAST_RATE => Err(format!("unsupported file (a sample rate of {rate} Hz)")),
        _ => Ok(rate),
    }
}

impl Stream {
    fn new(opened: Opened, out_rate: u32) -> Result<Self, String> {
        let options = AudioDecoderOptions::default().gapless(opened.gapless);
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&opened.params, &options)
            .map_err(|e| format!("unsupported codec ({e})"))?;
        let in_rate = playable(opened.params.sample_rate.unwrap_or(44_100))?;
        Ok(Self {
            format: opened.format,
            decoder,
            track_id: opened.track_id,
            time_base: opened.time_base,
            resampler: Resampler::new(in_rate, out_rate),
            in_rate,
            out_rate,
            interleaved: Vec::new(),
            stereo: Vec::new(),
            skip: 0,
            done: false,
            mp3: opened.params.codec == CODEC_ID_MP3,
            mpeg: MPEG.contains(&opened.params.codec),
            gapless: opened.gapless,
        })
    }

    /// Decode one packet, appending output-rate stereo to `out`.
    /// Returns `Ok(false)` at end of stream.
    fn pump(&mut self, out_rate: u32, out: &mut Vec<f32>) -> Result<bool, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(SymError::ResetRequired) => return Ok(false),
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            self.stereo.clear();
            let rate = match self.decoder.decode(&packet) {
                Ok(decoded) => Some(to_stereo(decoded, &mut self.interleaved, &mut self.stereo)),
                Err(SymError::DecodeError(_)) | Err(SymError::IoError(_)) => None,
                Err(e) => return Err(e.to_string()),
            };
            // A packet the decoder will not take, a corrupt one or one
            // symphonia wrongly refuses, is not fatal. It is heard as silence
            // as long as the packet, so that what follows keeps its time (the
            // seek bar, and the song as heard through); in MP3, as a silent
            // frame in its place, so that the sound before it dies away.
            let rate = match rate.or_else(|| self.stand_in(&packet)) {
                Some(rate) => playable(rate)?,
                None => {
                    let frames = silence(self.heard_dur(&packet), self.time_base, self.in_rate);
                    if frames == 0 {
                        continue;
                    }
                    self.stereo.resize(2 * frames, 0.0);
                    self.in_rate
                }
            };
            if rate != self.in_rate || out_rate != self.out_rate {
                self.in_rate = rate;
                self.out_rate = out_rate;
                self.resampler = Resampler::new(rate, out_rate);
            }
            if self.skip > 0 {
                let drop = (self.skip as usize).min(self.stereo.len() / 2);
                self.stereo.drain(..drop * 2);
                self.skip -= drop as u64;
                if self.stereo.is_empty() {
                    continue;
                }
            }
            self.resampler.process(&self.stereo, out);
            return Ok(true);
        }
    }

    /// How long `packet` would be heard, in its track's time: its duration,
    /// less what gapless playback cuts from it. Symphonia's MPEG audio
    /// reader gives each packet the duration of its whole frame, however
    /// much is to be cut, so that is read from the frame's header and the
    /// cuts taken off here: a frame past the end of the song (junk after
    /// it, as some files have) is heard not at all.
    fn heard_dur(&self, packet: &Packet) -> u64 {
        if !self.mpeg {
            return packet.dur.get();
        }
        let whole = mpeg_frames(&packet.data).unwrap_or(packet.dur.get());
        if !self.gapless {
            return whole;
        }
        whole
            .saturating_sub(packet.trim_start.get())
            .saturating_sub(packet.trim_end.get())
    }

    /// In place of an MP3 frame the decoder refused, decode a silent frame:
    /// the same header with nothing after it, which plays out what the
    /// frame before left sounding, as a frame of silence would. Appends it
    /// to `self.stereo` and gives its rate; then resets the decoder, whose
    /// bit reservoir now holds the stand-in's empty bytes and would lend
    /// them to the next frame. None for any other codec, or if the decoder
    /// refuses the stand-in too.
    fn stand_in(&mut self, packet: &Packet) -> Option<u32> {
        if !self.mp3 || packet.data.len() < 4 {
            return None;
        }
        let mut silent = vec![0; packet.data.len()];
        silent[..4].copy_from_slice(&packet.data[..4]);
        let mut stand_in = packet.as_packet_ref();
        stand_in.data = &silent;
        let rate = match self.decoder.decode_ref(&stand_in) {
            Ok(decoded) => to_stereo(decoded, &mut self.interleaved, &mut self.stereo),
            Err(_) => return None,
        };
        self.decoder.reset();
        Some(rate)
    }

    fn seek(&mut self, seconds: f64) -> Option<f64> {
        let to = SeekTo::Time {
            time: Time::try_from_secs_f64(seconds.max(0.0))?,
            track_id: Some(self.track_id),
        };
        let seeked = self.format.seek(SeekMode::Accurate, to).ok()?;
        self.decoder.reset();
        self.resampler.reset();
        self.done = false;
        self.skip = 0;
        let Some(tb) = self.time_base else { return Some(seconds) };
        // What comes before a track's start (an encoder's delay) is cut, so
        // what is heard begins at the start at the earliest.
        let secs = |ts: Timestamp| in_seconds(ts.get().max(0) as u64, tb);
        let (actual, required) = (secs(seeked.actual_ts), secs(seeked.required_ts));
        // Readers land on the packet boundary at or before the target; drop
        // the difference so playback resumes exactly where it was asked to.
        self.skip = ((required - actual).max(0.0) * self.in_rate as f64).round() as u64;
        Some(required.max(actual))
    }
}

/// Ask the audio callback to drop queued audio and restart its clock at
/// `base`; then the score begins again. Returns whether the callback
/// acknowledged in time (it does unless no output is running).
fn flush(shared: &PlayerShared, base: f64, scorer: &mut Scorer) -> bool {
    shared.eof.store(0, Ordering::Relaxed);
    shared.finished.store(0, Ordering::Relaxed);
    shared.base.store(base.to_bits(), Ordering::Relaxed);
    shared.flush.store(true, Ordering::Release);
    // The callback runs continuously; give it a moment to acknowledge so the
    // new audio we are about to queue is not the audio it throws away.
    let start = Instant::now();
    while shared.flush.load(Ordering::Acquire) && start.elapsed() < Duration::from_millis(250) {
        std::thread::sleep(Duration::from_millis(1));
    }
    let acked = !shared.flush.load(Ordering::Acquire);
    // The stream's frames are counted afresh, from the frame of the tap the
    // callback had reached (if it said).
    let rate = shared.rate.load(Ordering::Relaxed);
    if scorer.rate() != rate {
        *scorer = Scorer::new(rate);
    }
    scorer.begin();
    let origin = acked.then(|| shared.origin.load(Ordering::Acquire));
    if let Ok(mut score) = shared.score.lock() {
        score.begin(origin);
    }
    acked
}

/// Hear a piece of the stream before it is queued, and write what was heard
/// into the score.
fn score(shared: &PlayerShared, scorer: &mut Scorer, piece: &[f32], hits: &mut Vec<Hit>) {
    let rate = shared.rate.load(Ordering::Relaxed);
    if scorer.rate() != rate {
        // The output changed its rate under the stream: its frames no
        // longer count the tap's, and the score waits for the next flush.
        *scorer = Scorer::new(rate);
        if let Ok(mut score) = shared.score.lock() {
            score.begin(None);
        }
    }
    if let Ok(score) = shared.score.lock() {
        scorer.tune(score.sensitivity, score.reactivity);
    }
    hits.clear();
    scorer.hear(piece, hits);
    if let Ok(mut score) = shared.score.lock() {
        score.hits.extend(hits.iter().copied());
        score.heard = scorer.heard();
        score.forget(shared.played.load(Ordering::Relaxed), rate);
    }
}

/// Begin hearing the file at `path` through, on a thread of its own, for
/// `shared.song` (which is of the file `id` from now on); or, with no
/// path, have no song. Whatever was being heard through before stops:
/// `stop` is its sign to, and is made anew for this one.
fn survey(shared: &Arc<PlayerShared>, stop: &mut Arc<AtomicBool>, file: Option<(u64, &Path)>) {
    stop.store(true, Ordering::Relaxed);
    let id = file.map_or(0, |f| f.0);
    if let Ok(mut song) = shared.song.lock() {
        *song = Song::new(id);
    }
    let Some((_, path)) = file else { return };
    *stop = Arc::new(AtomicBool::new(false));
    let (shared, stop, path) = (shared.clone(), stop.clone(), path.to_path_buf());
    let _ = std::thread::Builder::new().name("survey".into()).spawn(move || {
        let Ok(mut stream) = open(&path).and_then(|opened| Stream::new(opened, survey::RATE)) else {
            return;
        };
        let mut surveyor = Surveyor::new();
        // (Written here, and handed over a piece at a time: the render
        // thread never waits on the hearing.)
        let mut heard = Song::new(id);
        let mut piece = Vec::new();
        while !heard.done {
            piece.clear();
            let more = matches!(stream.pump(survey::RATE, &mut piece), Ok(true));
            surveyor.hear(&piece, &mut heard);
            if !more {
                surveyor.finish(&mut heard);
            }
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match shared.song.lock() {
                // (The same file may have been begun again since the sign was
                // looked for: the song is another one then, of the same id.)
                Ok(mut song) if song.id == id && !stop.load(Ordering::Relaxed) => song.take(&heard),
                _ => return,
            }
        }
    });
}

/// What the decoder is playing.
enum Playing {
    File { id: u64, stream: Stream },
    Demo(Box<DemoSynth>),
}

impl Playing {
    fn done(&self) -> bool {
        matches!(self, Playing::File { stream, .. } if stream.done)
    }
}

pub fn run(shared: Arc<PlayerShared>, commands: Receiver<Cmd>, events: Sender<AudioEvent>) {
    let mut current: Option<Playing> = None;
    let mut chunk: Vec<f32> = Vec::with_capacity(1 << 15);
    let mut offset = 0;
    let mut scorer = Scorer::new(shared.rate.load(Ordering::Relaxed));
    let mut hits = Vec::new();
    let mut surveying = Arc::new(AtomicBool::new(false));
    let covers = covers(events.clone());

    loop {
        let idle = current.as_ref().is_none_or(Playing::done) && offset >= chunk.len();
        let cmd = if idle {
            match commands.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => return,
            }
        } else {
            match commands.try_recv() {
                Ok(cmd) => Some(cmd),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        };

        match cmd {
            Some(Cmd::Load { id, path }) => {
                chunk.clear();
                offset = 0;
                current = None;
                survey(&shared, &mut surveying, Some((id, &path)));
                flush(&shared, 0.0, &mut scorer);
                let out_rate = shared.rate.load(Ordering::Relaxed);
                let result = open(&path).and_then(|mut opened| {
                    let info = opened.info.clone();
                    let art = opened.art.take();
                    Stream::new(opened, out_rate).map(|s| (s, info, art))
                });
                match result {
                    Ok((stream, info, art)) => {
                        shared
                            .duration
                            .store(info.duration.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
                        current = Some(Playing::File { id, stream });
                        let _ = events.send(AudioEvent::Loaded { id, info });
                        if let Err(SendError(cover)) = covers.send(Cover { id, art }) {
                            cover.show(&events);
                        }
                    }
                    Err(error) => {
                        let _ = events.send(AudioEvent::Failed { id, error });
                    }
                }
                continue;
            }
            Some(Cmd::Demo) => {
                chunk.clear();
                offset = 0;
                shared.duration.store(0f64.to_bits(), Ordering::Relaxed);
                survey(&shared, &mut surveying, None);
                flush(&shared, 0.0, &mut scorer);
                let rate = shared.rate.load(Ordering::Relaxed);
                current = Some(Playing::Demo(Box::new(DemoSynth::new(rate))));
                continue;
            }
            Some(Cmd::Seek(seconds)) => {
                if let Some(Playing::File { stream, .. }) = current.as_mut()
                    && let Some(actual) = stream.seek(seconds)
                {
                    chunk.clear();
                    offset = 0;
                    flush(&shared, actual, &mut scorer);
                }
                continue;
            }
            Some(Cmd::Stop) => {
                chunk.clear();
                offset = 0;
                current = None;
                survey(&shared, &mut surveying, None);
                flush(&shared, 0.0, &mut scorer);
                continue;
            }
            None => {}
        }

        // Push whatever is left of the last piece, keeping no more than
        // `REACH` queued (the score reaches as far as is decoded).
        if offset < chunk.len() {
            let rate = shared.rate.load(Ordering::Relaxed) as f64;
            let most = ((ahead::REACH * rate) as usize * 2).min(shared.ring.capacity());
            let room = most.saturating_sub(shared.ring.len());
            let n = shared
                .ring
                .push(&chunk[offset..offset + room.min(chunk.len() - offset)]);
            offset += n;
            if offset < chunk.len() {
                std::thread::sleep(Duration::from_millis(4));
            }
            continue;
        }

        let Some(playing) = current.as_mut() else { continue };
        if playing.done() {
            continue;
        }
        chunk.clear();
        offset = 0;
        let out_rate = shared.rate.load(Ordering::Relaxed);
        match playing {
            Playing::Demo(synth) => {
                if synth.rate() != out_rate {
                    // A new output, at another rate: the demo starts over at it.
                    **synth = DemoSynth::new(out_rate);
                }
                chunk.resize(2048, 0.0);
                synth.render(&mut chunk);
            }
            Playing::File { id, stream } => match stream.pump(out_rate, &mut chunk) {
                Ok(true) => {}
                Ok(false) => {
                    stream.done = true;
                    shared.eof.store(*id, Ordering::Release);
                }
                Err(error) => {
                    stream.done = true;
                    shared.eof.store(*id, Ordering::Release);
                    let _ = events.send(AudioEvent::Failed { id: *id, error });
                }
            },
        }
        if !chunk.is_empty() {
            score(&shared, &mut scorer, &chunk, &mut hits);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::mpsc;

    const RATE_IN: u32 = 44_100;
    const RATE_OUT: u32 = 48_000;
    const PEAK: f32 = 30_000.0 / 32_768.0;
    /// How long a test waits for a whole song to be heard before it gives up.
    /// Long: on a small machine that runs the other tests beside it, that
    /// takes many times what it does alone. (The wait is only there so that
    /// a hearing that never ends is told of.)
    const PATIENCE: Duration = Duration::from_secs(300);

    /// A mono 16-bit WAV whose samples ramp from zero to `PEAK`, so the value
    /// of a sample says where in the file it came from.
    fn ramp_wav(path: &Path, seconds: f32) {
        let n = (RATE_IN as f32 * seconds) as u32;
        let mut bytes = Vec::with_capacity(44 + n as usize * 2);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + n * 2).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&RATE_IN.to_le_bytes());
        bytes.extend_from_slice(&(RATE_IN * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(n * 2).to_le_bytes());
        for i in 0..n {
            bytes.extend_from_slice(&((i as f32 / n as f32 * 30_000.0) as i16).to_le_bytes());
        }
        File::create(path).unwrap().write_all(&bytes).unwrap();
    }

    /// `seconds` of the demo as a stereo 16-bit WAV at `RATE_IN`.
    fn demo_wav(path: &Path, seconds: f32) {
        let n = (RATE_IN as f32 * seconds) as u32;
        let mut audio = vec![0.0f32; n as usize * 2];
        DemoSynth::new(RATE_IN).render(&mut audio);
        let mut bytes = Vec::with_capacity(44 + n as usize * 4);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + n * 4).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
        bytes.extend_from_slice(&RATE_IN.to_le_bytes());
        bytes.extend_from_slice(&(RATE_IN * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(n * 4).to_le_bytes());
        for s in audio {
            bytes.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
        }
        File::create(path).unwrap().write_all(&bytes).unwrap();
    }

    /// Stand in for the audio callback: honor flush requests, pull samples.
    fn pull(shared: &PlayerShared, out: &mut [f32]) -> usize {
        shared.honour_flush(0);
        let n = shared.ring.pop(out);
        shared.played.fetch_add((n / 2) as u64, Ordering::Relaxed);
        n
    }

    /// Keep pulling until `done` says so (given the latest chunk); panics on timeout.
    fn pull_until(shared: &PlayerShared, mut done: impl FnMut(&[f32]) -> bool) {
        let mut buf = [0.0f32; 960];
        let start = Instant::now();
        loop {
            let n = pull(shared, &mut buf);
            if done(&buf[..n]) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out waiting for the decoder"
            );
            if n == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Interleaved stereo at `RATE_IN` as a 16-bit WAV.
    fn stereo_wav(path: &Path, audio: &[f32]) {
        let n = (audio.len() / 2) as u32;
        let mut bytes = Vec::with_capacity(44 + audio.len() * 2);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + n * 4).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
        bytes.extend_from_slice(&RATE_IN.to_le_bytes());
        bytes.extend_from_slice(&(RATE_IN * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(n * 4).to_le_bytes());
        for s in audio {
            bytes.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
        }
        File::create(path).unwrap().write_all(&bytes).unwrap();
    }

    /// A broken file whose header gives it a rate of nothing is refused. (It
    /// was resampled without end, into all the memory there is.)
    #[test]
    fn a_file_at_no_rate_is_refused() {
        let path = std::env::temp_dir().join(format!("buttercandy-no-rate-{}.wav", std::process::id()));
        ramp_wav(&path, 0.1);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[24..28].fill(0);
        std::fs::write(&path, &bytes).unwrap();
        let refused = decode(&path, RATE_OUT).expect_err("a rate of nothing");
        assert!(refused.starts_with("unsupported file ("), "{refused}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_file_is_heard_through_when_it_is_loaded() {
        let track = crate::audio::band::song("house");
        let path = std::env::temp_dir().join(format!("buttercandy-survey-{}.wav", std::process::id()));
        // (File and output are at a rate at which a hop is no whole number of
        // samples: what is told of the song keeps time with it all the same.)
        let mut audio = Vec::new();
        Resampler::new(RATE_OUT, RATE_IN).process(&track.audio, &mut audio);
        stereo_wav(&path, &audio);

        let shared = Arc::new(PlayerShared::new());
        shared.rate.store(RATE_IN, Ordering::Relaxed);
        let (commands, command_rx) = mpsc::channel();
        let (events, _event_rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let decoder = std::thread::spawn(move || run(thread_shared, command_rx, events));
        commands
            .send(Cmd::Load {
                id: 3,
                path: path.clone(),
            })
            .unwrap();
        // Nothing is played (no one pulls), and the whole song is heard.
        let start = Instant::now();
        loop {
            shared.honour_flush(0);
            if shared.song.lock().unwrap().done {
                break;
            }
            assert!(start.elapsed() < PATIENCE, "the survey never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        {
            let song = shared.song.lock().unwrap();
            assert_eq!(song.id, 3);
            assert!((song.heard - track.truth.seconds).abs() < 0.5, "heard {} s", song.heard);
            let known = song.at(1.0).expect("the song's time, a second in");
            assert!((60.0 / known.time.period - 124.0).abs() < 1.5);
            assert!(song.at(track.truth.seconds - 2.0).is_some());
            // Its beats are the ones found in the whole of it: in the
            // intro, where only what falls between the beats sounds, they
            // are where the kick has them once it comes in. And in its last
            // seconds they are still where the song has them.
            let end = track.truth.seconds;
            let looked_at = |b: &&f64| (1.0..7.0).contains(*b) || (end - 7.0..end - 1.0).contains(*b);
            for &beat in track.truth.beats.iter().filter(looked_at) {
                let on = song.at(beat).expect("known at both its ends").time.beats;
                assert!((on - on.round()).abs() < 0.12, "the beat at {beat:.2} s is at {on:.2}");
            }
        }
        // Stopped, there is no song.
        commands.send(Cmd::Stop).unwrap();
        let start = Instant::now();
        while shared.song.lock().unwrap().id != 0 {
            shared.honour_flush(0);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(shared.song.lock().unwrap().at(1.0).is_none());
        drop(commands);
        decoder.join().unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn loads_seeks_and_reaches_the_end() {
        let path = std::env::temp_dir().join(format!("buttercandy-test-{}.wav", std::process::id()));
        ramp_wav(&path, 2.0);

        let shared = Arc::new(PlayerShared::new());
        shared.rate.store(RATE_OUT, Ordering::Relaxed);
        let (commands, command_rx) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let decoder = std::thread::spawn(move || run(thread_shared, command_rx, events));

        // Load: playback starts at the beginning of the ramp.
        commands
            .send(Cmd::Load {
                id: 7,
                path: path.clone(),
            })
            .unwrap();
        let mut first = None;
        let mut frames = 0;
        pull_until(&shared, |chunk| {
            if first.is_none() && !chunk.is_empty() {
                first = Some((chunk[0], chunk[1]));
            }
            frames += chunk.len() / 2;
            frames >= RATE_OUT as usize / 10
        });
        let (l, r) = first.unwrap();
        assert!(
            l.abs() < 0.01 && l == r,
            "starts at the start, mono on both channels: {l} {r}"
        );
        match event_rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            AudioEvent::Loaded { id, info } => {
                assert_eq!(id, 7);
                assert!((info.duration.unwrap() - 2.0).abs() < 0.01);
            }
            _ => panic!("expected Loaded first"),
        }
        assert!((shared.position() - frames as f64 / RATE_OUT as f64).abs() < 1e-6);

        // Seek to the middle: queued audio is dropped and the clock restarts there.
        commands.send(Cmd::Seek(1.0)).unwrap();
        let mut after = 0;
        let mut landed = None;
        pull_until(&shared, |chunk| {
            let seeked =
                f64::from_bits(shared.base.load(Ordering::Relaxed)) > 0.5 && !shared.flush.load(Ordering::Acquire);
            if seeked && !chunk.is_empty() {
                landed.get_or_insert(chunk[0]);
                after += chunk.len() / 2;
            }
            landed.is_some()
        });
        let landed = landed.unwrap();
        assert!(
            (landed - 0.5 * PEAK).abs() < 0.01,
            "first sample after seeking to 1.0 s of 2.0 s: {landed}"
        );

        // Play out the rest: about one more second, then end of stream.
        pull_until(&shared, |chunk| {
            after += chunk.len() / 2;
            shared.eof.load(Ordering::Acquire) == 7 && shared.ring.len() == 0
        });
        let expected = RATE_OUT as i64;
        assert!((after as i64 - expected).abs() < 400, "{after} frames after the seek");
        assert!(
            (shared.position() - 2.0).abs() < 0.02,
            "position at the end: {}",
            shared.position()
        );

        drop(commands);
        decoder.join().unwrap();
        let _ = std::fs::remove_file(&path);
    }

    /// Played from a file, the music's score lines up with what the analyser
    /// hears of it as it plays, before a seek and after: the hits the scorer
    /// heard ahead are where the analyser, hearing the played sound a frame
    /// at a time, places them in the tap.
    #[test]
    fn the_score_lines_up_with_what_plays() {
        use crate::audio::analysis::{AGE_CAP, Analysis};
        use crate::audio::grid::WAITS;
        use crate::audio::ring::Tap;
        use std::collections::HashSet;

        let path = std::env::temp_dir().join(format!("buttercandy-score-test-{}.wav", std::process::id()));
        // (Forty-four seconds of the demo: its clap comes in at 23.)
        demo_wav(&path, 44.0);
        let shared = Arc::new(PlayerShared::new());
        shared.rate.store(RATE_OUT, Ordering::Relaxed);
        let mut a = Analysis::new();
        a.reactivity = 0.5;
        shared.score.lock().unwrap().reactivity = 0.5;
        let (commands, command_rx) = mpsc::channel();
        let (events, _event_rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let decoder = std::thread::spawn(move || run(thread_shared, command_rx, events));
        commands
            .send(Cmd::Load {
                id: 1,
                path: path.clone(),
            })
            .unwrap();

        // The callback's part, sixty times a second's worth: what it plays
        // goes to the tap, which the analyser hears; and what the score holds
        // about where the analyser has heard to, read each time.
        let tap = Tap::new();
        tap.set_rate(RATE_OUT);
        let rate = RATE_OUT as f64;
        let mut buf = vec![0.0f32; (RATE_OUT / 60 * 2) as usize];
        let mut heard: Vec<(usize, u64)> = Vec::new();
        let mut scored: HashSet<(usize, u64)> = HashSet::new();
        let mut counts = [0.0f32; 4];
        let (mut sought, mut since) = (false, 0u64);
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < PATIENCE, "timed out");
            shared.honour_flush(tap.written());
            let n = shared.ring.pop(&mut buf);
            if n == 0 {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            shared.played.fetch_add((n / 2) as u64, Ordering::Relaxed);
            tap.push_interleaved(&buf[..n], 2);
            a.update(Some(&tap), (n / 2) as f32 / RATE_OUT as f32);
            let now = tap.written();
            let onsets = [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note];
            for (v, o) in onsets.into_iter().enumerate() {
                let new = (o.count - counts[v]).clamp(0.0, 4.0) as usize;
                counts[v] = o.count;
                for &age in o.ages.iter().take(new) {
                    if age < AGE_CAP {
                        heard.push((
                            v,
                            now.saturating_add_signed(-(((age + WAITS[v]) as f64 * rate).round() as i64)),
                        ));
                    }
                }
            }
            if let Some(ahead) = shared.score.lock().unwrap().ahead(now, RATE_OUT) {
                assert!(ahead.reach >= now, "the score is behind what plays");
                scored.extend(ahead.hits.iter().map(|h| (h.voice, h.at)));
            }
            if sought {
                since += (n / 2) as u64;
                if since as f64 >= 16.0 * rate {
                    break;
                }
            } else if shared.position() >= 36.0 {
                commands.send(Cmd::Seek(24.0)).unwrap();
                sought = true;
            }
        }
        drop(commands);
        decoder.join().unwrap();
        let _ = std::fs::remove_file(&path);

        // Where the seek began the stream again, in the tap; the analyser's
        // hits are compared from four seconds in, and from a second past the
        // seek (the jump in the sound is no hit of the music's).
        let seek = shared.origin.load(Ordering::Relaxed) as f64;
        let near = |v: usize, at: u64| {
            scored
                .iter()
                .any(|&(w, s)| w == v && (s as f64 - at as f64).abs() <= 0.025 * rate)
        };
        // Two analysers, each hearing from where it began, now and then
        // differ over a soft clap or hat (one in twelve or so), and seldom
        // over a kick; but a score out of line with what plays would miss
        // nearly every hit.
        for (part, range) in [
            ("before the seek", 4.0 * rate..seek - 0.2 * rate),
            ("after it", seek + rate..f64::MAX),
        ] {
            let (mut all, mut all_found) = (0, 0);
            for (v, name) in ["kicks", "snares", "hats"].iter().enumerate() {
                let ours: Vec<u64> = heard
                    .iter()
                    .filter(|h| h.0 == v && range.contains(&(h.1 as f64)))
                    .map(|h| h.1)
                    .collect();
                let found = ours.iter().filter(|&&at| near(v, at)).count();
                println!("{part}: {found} of {} {name} heard were in the score", ours.len());
                assert!(ours.len() >= 5, "{part}: only {} {name}", ours.len());
                let least = if v == 0 { 0.9 } else { 2.0 / 3.0 };
                assert!(
                    found as f64 >= least * ours.len() as f64,
                    "{part}: only {found} of {} {name} were in the score",
                    ours.len()
                );
                all += ours.len();
                all_found += found;
            }
            assert!(
                all_found as f64 >= 0.85 * all as f64,
                "{part}: only {all_found} of {all} hits were in the score"
            );
        }
    }

    /// How many frames of MP3 the files of the tests below have.
    const MP3_FRAMES: usize = 40;

    /// A frame of MPEG-1 Layer III, 44.1 kHz, mono: silence, all of it zero
    /// but the header. At 32 kbit/s it is 104 bytes, or 105 `padded`; at
    /// 64 kbit/s, 208.
    fn mpeg_frame(kbits: u8, padded: bool) -> Vec<u8> {
        let index = match kbits {
            32 => 1,
            64 => 5,
            _ => unreachable!("no test needs {kbits} kbit/s"),
        };
        let mut frame = vec![0; 144_000 * usize::from(kbits) / 44_100 + usize::from(padded)];
        frame[..4].copy_from_slice(&[0xff, 0xfb, (index << 4) | (u8::from(padded) << 1), 0xc0]);
        frame
    }

    /// `n` frames of MPEG-1 Layer III, 44.1 kHz, mono, 32 kbit/s: silence,
    /// 104 bytes to the frame.
    fn mp3(n: usize) -> Vec<u8> {
        mpeg_frame(32, false).repeat(n)
    }

    /// A file of `bytes` as symphonia's probe finds it, by itself.
    fn probed(bytes: &[u8]) -> Result<Box<dyn FormatReader>, SymError> {
        let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes.to_vec())), Default::default());
        symphonia::default::get_probe().probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
    }

    /// The length symphonia gives a file of `bytes`, in frames.
    fn given_length(bytes: &[u8]) -> Option<u64> {
        let format = probed(bytes).ok()?;
        format.tracks().first()?.num_frames
    }

    /// A small cover, in PNG.
    fn cover() -> Vec<u8> {
        let image = image::RgbaImage::from_fn(8, 8, |x, y| image::Rgba([x as u8 * 32, y as u8 * 32, 160, 255]));
        let mut png = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png
    }

    /// What the player makes of a file: its tags, its cover, and its audio
    /// at 44.1 kHz.
    struct Played {
        info: TrackInfo,
        art: Option<Vec<u8>>,
        audio: Vec<f32>,
    }

    fn play(path: &Path) -> Result<Played, String> {
        let Opened { info, art, .. } = open(path)?;
        let audio = decode(path, 44_100)?;
        Ok(Played { info, art, audio })
    }

    /// `play` a file of `bytes`.
    fn play_bytes(name: &str, bytes: &[u8]) -> Result<Played, String> {
        let path = std::env::temp_dir().join(format!("buttercandy-{name}-{}.mp3", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let played = play(&path);
        let _ = std::fs::remove_file(&path);
        played
    }

    /// `play` a file of `tag` and then `MP3_FRAMES` frames of MP3.
    fn play_mp3(name: &str, tag: &[u8]) -> Result<Played, String> {
        play_bytes(name, &[tag, &mp3(MP3_FRAMES)[..]].concat())
    }

    /// A file of MP3 after an ID3v2 tag that symphonia by itself cannot
    /// read all of (it passes over some frames, and refuses the whole file
    /// over others) opens and plays through all the same, with the tags and
    /// the cover it would have with the tag written `plain`. Returns the
    /// cover it has.
    fn opens_as_if_plain(name: &str, plain: &[u8], refused: &[u8]) -> Option<Vec<u8>> {
        // What symphonia makes of a tag by itself, if it opens the file.
        let alone = |tag: &[u8]| {
            let mut format = probed(&[tag, &mp3(MP3_FRAMES)[..]].concat()).ok()?;
            let (mut info, mut art) = (TrackInfo::default(), None);
            for rev in revisions(format.as_mut()).iter().rev() {
                read_tags(rev, &mut info, &mut art);
            }
            Some((info.title, info.artist, info.album, art))
        };
        let read = alone(plain);
        assert!(
            read.as_ref()
                .is_some_and(|(title, ..)| title.as_deref() == Some("Title")),
            "{name}: symphonia reads the plain tag"
        );
        assert_ne!(alone(refused), read, "{name}: symphonia misses something by itself");

        let plain = play_mp3(&format!("{name}-plain"), plain).unwrap();
        assert_eq!(plain.info.title.as_deref(), Some("Title"));
        assert_eq!(plain.audio.len(), MP3_FRAMES * 1152 * 2, "{name}: all of the audio");
        let mended = play_mp3(&format!("{name}-refused"), refused).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tags = |info: &TrackInfo| {
            (
                info.title.clone(),
                info.artist.clone(),
                info.album.clone(),
                info.duration,
            )
        };
        assert_eq!(tags(&mended.info), tags(&plain.info), "{name}");
        assert_eq!(mended.art, plain.art, "{name}: the cover");
        assert!(mended.audio == plain.audio, "{name}: the same audio");
        mended.art
    }

    /// An MP3 whose ID3v2 tag has a compressed frame in it (iTunes
    /// compressed some covers), which symphonia passes over, and an
    /// encrypted one, opens and plays through, with its tags and its cover.
    #[test]
    fn mp3s_with_compressed_tag_frames_open() {
        use crate::audio::id3::tests::{compressed, frame, picture, tag, text};
        let cover = cover();
        for major in [3, 4] {
            let title = frame(major, "TIT2", 0, &text("Title"));
            let rest = [
                frame(major, "TPE1", 0, &text("Artist")),
                frame(major, "TALB", 0, &text("Album")),
            ];
            let plain = [title.clone(), frame(major, "APIC", 0, &picture(&cover))];
            // The cover compressed, and a frame encrypted (its method, then
            // its data), which is left out.
            let encrypted = if major == 3 { 0x0040 } else { 0x0004 };
            let refused = [
                title,
                compressed(major, "APIC", &picture(&cover)),
                frame(major, "TCOP", encrypted, &[0x80, 1, 2, 3]),
            ];
            let (plain, refused) = (
                tag(major, 0, &[&plain[..], &rest[..]].concat()),
                tag(major, 0, &[&refused[..], &rest[..]].concat()),
            );
            let art = opens_as_if_plain(&format!("compressed-{major}"), &plain, &refused);
            assert_eq!(art.as_deref(), Some(&cover[..]));
            assert!(art.as_deref().and_then(decode_art).is_some());

            // With no audio after the tag, the file is refused, as before.
            let path = std::env::temp_dir().join(format!("buttercandy-no-audio-{major}-{}.mp3", std::process::id()));
            std::fs::write(&path, [&refused[..], &b"and no audio after it"[..]].concat()).unwrap();
            let Err(error) = open(&path) else { panic!("opened") };
            assert!(error.starts_with("unsupported file ("), "{error}");
            let _ = std::fs::remove_file(&path);
        }
    }

    /// An MP3 whose ID3v2.4 tag has frame sizes written the ID3v2.3 way,
    /// as iTunes wrote some, which leads symphonia astray in the tag, opens
    /// and plays through, with its tags.
    #[test]
    fn mp3s_with_id3v23_sizes_in_an_id3v24_tag_open() {
        use crate::audio::id3::tests::{frame, itunes, tag, text};
        // Comments of 130 bytes, a size no syncsafe one can be (0x82 has the
        // top bit set), and of 300 (0x01 0x2c), which read syncsafe is 172
        // bytes, after which comes no frame.
        let comment = |len: usize| [&b"\0eng\0"[..], &b"a comment ".repeat(len)[..len - 5]].concat();
        let rest = [
            frame(4, "TIT2", 0, &text("Title")),
            frame(4, "TPE1", 0, &text("Artist")),
            frame(4, "TALB", 0, &text("Album")),
        ];
        let plain = [frame(4, "COMM", 0, &comment(130)), frame(4, "COMM", 0, &comment(300))];
        let refused = [itunes("COMM", &comment(130)), itunes("COMM", &comment(300))];
        let art = opens_as_if_plain(
            "itunes",
            &tag(4, 0, &[&plain[..], &rest[..]].concat()),
            &tag(4, 0, &[&refused[..], &rest[..]].concat()),
        );
        assert!(art.is_none(), "it has no cover");
    }

    /// An MP3 that gives no length (no Xing header), which symphonia
    /// guesses from its first frames, plays every frame and has their
    /// length: when the guess is a frame short (the first frames padded, as
    /// an encoder pads some to keep its bitrate), and when the bitrate
    /// changes and the guess is far short (where the audio was cut) or far
    /// long.
    #[test]
    fn mp3s_that_give_no_length_have_their_own() {
        let (padded, plain, loud) = (mpeg_frame(32, true), mpeg_frame(32, false), mpeg_frame(64, false));
        for (name, frames) in [
            ("padded", [vec![padded.clone(); 17], vec![plain.clone(); 23]].concat()),
            (
                "louder-first",
                [vec![loud.clone(); 20], vec![plain.clone(); 40]].concat(),
            ),
            (
                "quieter-first",
                [vec![plain.clone(); 20], vec![loud.clone(); 40]].concat(),
            ),
        ] {
            let bytes = frames.concat();
            let length = frames.len() * 1152;
            assert_ne!(
                given_length(&bytes),
                Some(length as u64),
                "{name}: symphonia guesses wrong"
            );
            let played = play_bytes(name, &bytes).unwrap();
            assert_eq!(played.audio.len(), length * 2, "{name}: every frame");
            assert_eq!(
                played.info.duration,
                Some(length as f64 / 44_100.0),
                "{name}: its length"
            );
        }
    }

    /// A first frame like `mpeg_frame(32, false)` that holds, after its
    /// header and 17 bytes of side information, a Xing tag that gives
    /// `frames` as the frame count, and its LAME extension: `encoder`, its
    /// revision, lowpass, three replay gains, flags and bitrate, then the
    /// encoder's delay and padding: `delay` and `padding` (12 bits each,
    /// counted from 529), or both left empty.
    fn xing_frame(frames: usize, encoder: &[u8; 9], delay_padding: Option<(u32, u32)>) -> Vec<u8> {
        let trim = delay_padding.map_or(0, |(delay, padding)| ((delay - 529) << 12) | (padding + 529));
        let tag = [
            &b"Xing"[..],
            &1u32.to_be_bytes()[..],
            &(frames as u32).to_be_bytes()[..],
            &encoder[..],
            &[0; 12][..],
            &trim.to_be_bytes()[1..],
        ]
        .concat();
        let mut first = mpeg_frame(32, false);
        first[21..21 + tag.len()].copy_from_slice(&tag);
        first
    }

    /// An MP3 that gives its encoder's delay and padding (in a LAME header,
    /// here as FFmpeg writes it) has them cut off as ever, and the length it
    /// gives.
    #[test]
    fn mp3s_that_give_an_encoder_delay_have_it_cut() {
        let (delay, padding) = (1105, 1000);
        let first = xing_frame(MP3_FRAMES, b"Lavf58.76", Some((delay, padding)));
        let played = play_bytes("lame", &[first, mp3(MP3_FRAMES)].concat()).unwrap();
        let length = MP3_FRAMES * 1152 - (delay + padding) as usize;
        assert_eq!(played.audio.len(), length * 2);
        assert_eq!(played.info.duration, Some(length as f64 / 44_100.0));
    }

    /// An MP3 whose LAME header leaves the encoder's delay empty, as LAME
    /// wrote them before 3.90, and gives a frame count that is wrong, as
    /// some old encoders wrote it, plays every frame and has their length:
    /// it is counted, as an MP3 that gives no delay is.
    #[test]
    fn mp3s_with_an_empty_lame_delay_have_their_frames_counted() {
        let first = xing_frame(MP3_FRAMES + 4, b"LAME3.89 ", None);
        let bytes = [first, mp3(MP3_FRAMES)].concat();
        let length = MP3_FRAMES * 1152;
        assert_ne!(
            given_length(&bytes),
            Some(length as u64),
            "symphonia believes the count"
        );
        let played = play_bytes("empty-lame", &bytes).unwrap();
        assert_eq!(played.audio.len(), length * 2, "every frame");
        assert_eq!(played.info.duration, Some(length as f64 / 44_100.0), "their length");
    }

    /// Frames the decoder refuses after the end an MP3 gives, as junk after
    /// the song in some files is, are not heard: the song plays to its
    /// length and no further.
    #[test]
    fn refused_mp3_frames_after_the_end_are_not_heard() {
        let (delay, padding) = (1105, 1000);
        let first = xing_frame(MP3_FRAMES, b"Lavf58.76", Some((delay, padding)));
        // Frames at 48 kHz, 32 kbit/s and so 96 bytes long, which the
        // decoder of a 44.1 kHz song will not take, silent or not.
        let mut junk = [0; 96];
        junk[..4].copy_from_slice(&[0xff, 0xfb, 0x14, 0xc0]);
        let bytes = [first, mp3(MP3_FRAMES), junk.repeat(5)].concat();
        assert_eq!(refusals(&bytes), 5, "the decoder refuses the junk");
        let played = play_bytes("junk-after", &bytes).unwrap();
        let length = MP3_FRAMES * 1152 - (delay + padding) as usize;
        assert_eq!(played.audio.len(), length * 2);
        assert_eq!(played.info.duration, Some(length as f64 / 44_100.0));
    }

    /// An MP3 whose only tag is an ID3v1 tag at its end, as old rippers
    /// wrote them, shows that tag's title, artist and album, and plays
    /// every frame and nothing of the tag.
    #[test]
    fn mp3s_with_only_an_id3v1_tag_show_it() {
        let field = |text: &str, len: usize| {
            let mut bytes = text.as_bytes().to_vec();
            bytes.resize(len, 0);
            bytes
        };
        // "TAG", the title, artist and album, the year, a comment, and the
        // genre (none).
        let tag = [
            b"TAG".to_vec(),
            field("Old Song", 30),
            field("Old Band", 30),
            field("Old Album", 30),
            field("1999", 4),
            field("", 30),
            vec![255],
        ]
        .concat();
        let played = play_bytes("id3v1", &[mp3(MP3_FRAMES), tag].concat()).unwrap();
        assert_eq!(played.info.title.as_deref(), Some("Old Song"));
        assert_eq!(played.info.artist.as_deref(), Some("Old Band"));
        assert_eq!(played.info.album.as_deref(), Some("Old Album"));
        assert_eq!(played.audio.len(), MP3_FRAMES * 1152 * 2);
    }

    /// A frame like `mpeg_frame(32, false)` with `fields` of its side
    /// information set, each a bit offset into it, a width in bits and a
    /// value. Mono side information begins with 18 bits (main_data_begin,
    /// private bits, scfsi), then each granule's 59: part2_3_length (12
    /// bits), big_values (9) and so on, to count1table_select (the last).
    fn mpeg_frame_with(fields: &[(usize, usize, u32)]) -> Vec<u8> {
        let mut frame = mpeg_frame(32, false);
        for &(at, width, value) in fields {
            for i in 0..width {
                if (value >> (width - 1 - i)) & 1 == 1 {
                    let bit = 32 + at + i;
                    frame[bit / 8] |= 0x80 >> (bit % 8);
                }
            }
        }
        frame
    }

    /// How many packets of `bytes` symphonia's decoder refuses.
    fn refusals(bytes: &[u8]) -> usize {
        let mut format = probed(bytes).unwrap();
        let params = format.tracks()[0]
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .unwrap()
            .clone();
        let mut decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .unwrap();
        let mut refused = 0;
        while let Ok(Some(packet)) = format.next_packet() {
            refused += usize::from(decoder.decode(&packet).is_err());
        }
        refused
    }

    /// Frames the decoder refuses are heard as silence as long as they are,
    /// so the song keeps its length, and what follows them its time.
    #[test]
    fn frames_the_decoder_refuses_are_heard_as_silence() {
        // Frames whose first granule's data fills them to the last bit (in
        // count1 quadruples of table B, eight bits each), so that the second
        // granule, which has none, begins at their very end. LAME writes such
        // frames in the silence of 320 kbit/s songs, and symphonia refused
        // them before 0.6.1.
        let full = mpeg_frame_with(&[(18, 12, 8 * (104 - 4 - 17)), (76, 1, 1)]);
        // A frame with more big_values than a granule has room for, which
        // no decoder takes.
        let corrupt = mpeg_frame_with(&[(30, 9, 289)]);
        let plain = mpeg_frame(32, false);
        let frames = [
            vec![plain.clone(); 10],
            vec![full; 2],
            vec![plain.clone(); 10],
            vec![corrupt],
            vec![plain; 17],
        ]
        .concat();
        let bytes = frames.concat();
        assert_eq!(
            refusals(&bytes),
            1,
            "the decoder refuses the corrupt frame, and only it"
        );
        let played = play_bytes("refused", &bytes).unwrap();
        assert_eq!(played.audio.len(), frames.len() * 1152 * 2);
        assert!(played.audio.iter().all(|s| s.abs() < 1e-6));
    }

    /// An MP3 frame the decoder refuses plays as a silent frame in its
    /// place would: the sound of the frame before it dies away there, and
    /// none of it is left over to sound a frame late.
    #[test]
    fn refused_mp3_frames_play_as_silent_frames_would() {
        // A frame with one loud pair of lines in each granule: big_values 1,
        // global_gain 210, Huffman table 1, in which five zero bits are the
        // pair (1, 1) and its two plus signs.
        let loud = mpeg_frame_with(&[
            (18, 12, 5),
            (30, 9, 1),
            (39, 8, 210),
            (52, 5, 1),
            (77, 12, 5),
            (89, 9, 1),
            (98, 8, 210),
            (111, 5, 1),
        ]);
        let corrupt = mpeg_frame_with(&[(30, 9, 289)]);
        let plain = mpeg_frame(32, false);
        let after_loud = |second: &[u8]| [loud.clone(), second.to_vec(), plain.repeat(38)].concat();
        assert_eq!(refusals(&after_loud(&corrupt)), 1);
        let silent = play_bytes("silent-second", &after_loud(&plain)).unwrap().audio;
        let refused = play_bytes("refused-second", &after_loud(&corrupt)).unwrap().audio;
        assert!(
            silent[2 * 1152..4 * 1152].iter().any(|s| s.abs() > 1e-3),
            "the loud frame sounds on into the second"
        );
        assert_eq!(refused.len(), silent.len());
        assert!(refused.iter().zip(&silent).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn unreadable_files_fail_cleanly() {
        let path = std::env::temp_dir().join(format!("buttercandy-test-{}.mp3", std::process::id()));
        std::fs::write(&path, b"this is not audio").unwrap();
        let shared = Arc::new(PlayerShared::new());
        let (commands, command_rx) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let decoder = std::thread::spawn(move || run(thread_shared, command_rx, events));
        // Nothing is acknowledging flushes here; the decoder must not hang on that.
        commands
            .send(Cmd::Load {
                id: 3,
                path: path.clone(),
            })
            .unwrap();
        match event_rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            AudioEvent::Failed { id, .. } => assert_eq!(id, 3),
            _ => panic!("expected Failed"),
        }
        let (events, event_rx) = mpsc::channel();
        scan(vec![(4, path.clone())], &events);
        assert!(event_rx.try_recv().is_err(), "nothing to tell of it");
        drop(commands);
        decoder.join().unwrap();
        let _ = std::fs::remove_file(&path);
    }

    /// In a long list, those that a queue shows at once are told whole, one
    /// by one. Of the others, each tells its name and what else it gives
    /// before any is read to its end for its length, and that comes in the
    /// end: the length the file has when it is loaded.
    #[test]
    fn names_do_not_wait_for_lengths_that_take_counting() {
        let id3v1 = |title: &str| {
            let mut tag = [0u8; 128];
            tag[..3].copy_from_slice(b"TAG");
            tag[3..3 + title.len()].copy_from_slice(title.as_bytes());
            tag
        };
        let given = xing_frame(MP3_FRAMES, b"Lavf58.76", Some((1105, 1000)));
        let [counted, given] = [
            ("Counted", [&mp3(MP3_FRAMES)[..], &id3v1("Counted")].concat()),
            ("Given", [&given[..], &mp3(MP3_FRAMES), &id3v1("Given")].concat()),
        ]
        .map(|(name, bytes)| {
            let path = std::env::temp_dir().join(format!("buttercandy-scan-{name}-{}.mp3", std::process::id()));
            std::fs::write(&path, bytes).unwrap();
            path
        });
        let [of_counted, of_given] = [&counted, &given].map(|path| open(path).unwrap().info.duration);
        assert!(of_counted.is_some() && of_given.is_some());
        let shown = SHOWN as u64;
        let mut list: Vec<_> = (0..=shown).map(|id| (id, counted.clone())).collect();
        list.push((shown + 1, given.clone()));
        let (events, event_rx) = mpsc::channel();
        scan(list, &events);
        let told: Vec<_> = event_rx
            .try_iter()
            .map(|event| match event {
                AudioEvent::Meta { id, info } => (id, info.title.unwrap(), info.duration),
                _ => panic!("expected Meta"),
            })
            .collect();
        for path in [counted, given] {
            let _ = std::fs::remove_file(path);
        }
        let name = |name: &str| name.to_string();
        let mut expected: Vec<_> = (0..shown).map(|id| (id, name("Counted"), of_counted)).collect();
        expected.push((shown, name("Counted"), None));
        expected.push((shown + 1, name("Given"), of_given));
        expected.push((shown, name("Counted"), of_counted));
        assert_eq!(told, expected);
    }

    /// However many songs are skipped while a cover is decoded, covers come
    /// in the order of their songs, the last song's always does, and the
    /// thread ends with whoever sends to it.
    #[test]
    fn the_last_songs_cover_always_comes() {
        let (events, told) = mpsc::channel();
        let covers = covers(events);
        for id in 1..=100 {
            covers.send(Cover { id, art: None }).unwrap();
        }
        drop(covers);
        let ids: Vec<u64> = told
            .iter()
            .map(|event| match event {
                AudioEvent::Art { id, .. } => id,
                _ => panic!("expected Art"),
            })
            .collect();
        assert!(ids.is_sorted_by(|a, b| a < b) && ids.last() == Some(&100), "{ids:?}");
    }
}
