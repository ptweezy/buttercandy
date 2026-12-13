//! The ID3v2 tags at the head of a file, read again a frame at a time.
//!
//! Symphonia passes over an ID3v2 frame it cannot read, a compressed one,
//! and loses its way in a tag whose frame sizes iTunes wrote the ID3v2.3
//! way in an ID3v2.4 tag, missing the frames after; over some frames it
//! gives up on the whole file, its audio too. When it does, the player
//! (player.rs) probes the audio from where the tags end; and when it does
//! or misses anything, it has the tags read here: walked a frame at a time,
//! each frame mended where it can be (its size read the way that leads to
//! the next frame, a compressed body inflated) and then read by symphonia
//! as a tag of its own, so that a frame that still cannot be read is all
//! that is lost.

use std::borrow::Cow;
use std::io::{Cursor, Read, Seek, SeekFrom};

use flate2::read::ZlibDecoder;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataReader, MetadataRevision};
use symphonia::default::meta::Id3v2Reader;

/// The largest tag that is read: a larger one is passed over unread.
const MOST: u64 = 64 << 20;

/// What may still be made of a file's tags, so that no file, however it is
/// made, takes long or much memory to open.
struct Left {
    /// Frames to look at (and read each as a tag of its own, if it can be).
    frames: usize,
    /// Bytes that compressed frames may inflate to, in all.
    inflated: u64,
}

/// The ID3v2 tags a file begins with.
pub struct Tags {
    /// Where they end, in bytes from the start of the file: the audio
    /// begins here (or after junk, which the probe passes over).
    pub end: u64,
    /// Each frame that could be read, as a tag of its own, in the order the
    /// frames come.
    pub frames: Vec<MetadataRevision>,
}

/// The ID3v2 tags at the head of `file`; None if it begins with none, or
/// they run past its end.
pub fn read(file: &mut (impl Read + Seek)) -> Option<Tags> {
    let mut tags = Tags {
        end: 0,
        frames: Vec::new(),
    };
    let mut left = Left {
        frames: 1 << 12,
        inflated: MOST,
    };
    let mut header = [0u8; 10];
    // (One tag can follow another.)
    while file.seek(SeekFrom::Start(tags.end)).is_ok()
        && file.read_exact(&mut header).is_ok()
        && header.starts_with(b"ID3")
    {
        let (major, flags) = (header[3], header[5]);
        let size = u64::from(syncsafe(&header[6..]));
        if size <= MOST {
            let mut body = vec![0; size as usize];
            file.read_exact(&mut body).ok()?;
            tags.frames.extend(
                frames(major, flags, &body, &mut left)
                    .into_iter()
                    .filter_map(read_frame),
            );
        }
        // An ID3v2.4 tag can end in a footer, a copy of its header.
        let footer = if major == 4 && flags & 0x10 != 0 { 10 } else { 0 };
        tags.end += 10 + size + footer;
    }
    (tags.end > 0).then_some(tags)
}

/// The frames in the `body` of a tag of ID3v2.`major` whose header has
/// `flags`, each made a tag of its own that symphonia can read, of as many
/// as are `left` to look at. Those that cannot be made one are left out.
fn frames(major: u8, flags: u8, body: &[u8], left: &mut Left) -> Vec<Vec<u8>> {
    // How long a frame's id is, and its header.
    let (id, head) = match major {
        // (ID3v2.2 could compress a whole tag, in a way it never named.)
        2 if flags & 0x40 == 0 => (3, 6),
        3 | 4 => (4, 10),
        _ => return Vec::new(),
    };
    // ID3v2.2 and 2.3 unsynchronise a whole tag; 2.4 each frame, which
    // symphonia undoes itself (and mend does, for a frame it inflates).
    let body = if major < 4 && flags & 0x80 != 0 {
        Cow::Owned(resync(body))
    } else {
        Cow::Borrowed(body)
    };
    // An extended header (2.3 and 2.4) is passed over.
    let mut at = 0;
    if major > 2 && flags & 0x40 != 0 {
        let Some(size) = body.get(..4) else { return Vec::new() };
        at = if major == 3 {
            4 + plain(size)
        } else {
            syncsafe(size) as usize
        };
    }
    let mut tags = Vec::new();
    while left.frames > 0
        && let Some(header) = body.get(at..at.saturating_add(head))
        && is_id(&header[..id])
        && let Some(size) = frame_size(major, &body, at)
    {
        left.frames -= 1;
        if let Some(frame) = mend(major, &body[at..at + head + size], &mut left.inflated) {
            let mut tag = b"ID3".to_vec();
            tag.extend([major, 0, 0]);
            tag.extend(to_syncsafe(frame.len()));
            tag.extend(frame);
            tags.push(tag);
        }
        at += head + size;
    }
    tags
}

/// The size of the body of the frame at `at` in a tag's `body`, of
/// ID3v2.`major`; None if it would run past the tag.
fn frame_size(major: u8, body: &[u8], at: usize) -> Option<usize> {
    let head = if major == 2 { 6 } else { 10 };
    let size = match major {
        2 => plain(&body[at + 3..at + 6]),
        3 => plain(&body[at + 4..at + 8]),
        _ => {
            // ID3v2.4 writes a size syncsafe, seven bits to the byte, where
            // 2.3 used all eight; and iTunes wrote some 2.4 tags the 2.3
            // way. So syncsafe, unless it cannot be (a byte has its top bit
            // set), or the size read with eight bits leads to the next frame
            // and the one with seven does not; as TagLib reads them.
            let bytes = &body[at + 4..at + 8];
            let (seven, eight) = (syncsafe(bytes) as usize, plain(bytes));
            let leads = |size: usize| {
                (at + head)
                    .checked_add(size)
                    .and_then(|next| body.get(next..)?.get(..4))
                    .is_some_and(is_id)
            };
            if bytes.iter().any(|b| b & 0x80 != 0) || (!leads(seven) && leads(eight)) {
                eight
            } else {
                seven
            }
        }
    };
    (size <= body.len() - (at + head)).then_some(size)
}

/// The `frame` (header and body) of a tag of ID3v2.`major` made one that
/// symphonia can read: its size written the way the version has it, and a
/// compressed body inflated, by no more than is `left` to inflate. None if
/// it cannot be: encrypted (which nothing here can read), not inflating, or
/// inflating to more than is left (and then no compressed frame after it
/// is).
fn mend(major: u8, frame: &[u8], left: &mut u64) -> Option<Vec<u8>> {
    if major == 2 {
        return Some(frame.to_vec());
    }
    let (header, body) = frame.split_at(10);
    let flags = u16::from_be_bytes([header[8], header[9]]);
    // The same flags in 2.3 and 2.4, in other bits.
    let (grouped, compressed, encrypted) = if major == 3 {
        (0x0020, 0x0080, 0x0040)
    } else {
        (0x0040, 0x0008, 0x0004)
    };
    if flags & encrypted != 0 {
        return None;
    }
    let (body, flags) = if flags & compressed != 0 {
        // 2.4 can unsynchronise all that follows a frame's header.
        let body = if major == 4 && flags & 0x0002 != 0 {
            Cow::Owned(resync(body))
        } else {
            Cow::Borrowed(body)
        };
        // Ahead of the compressed data: a group (one byte) if grouped, and
        // the size inflated (four bytes), which 2.3 always writes and 2.4
        // flags (and requires with compression).
        let sized = major == 3 || flags & 0x0001 != 0;
        let data = body.get(usize::from(flags & grouped != 0) + 4 * usize::from(sized)..)?;
        let mut inflated = Vec::new();
        let inflating = ZlibDecoder::new(data).take(*left + 1).read_to_end(&mut inflated);
        let Some(rest) = left.checked_sub(inflated.len() as u64) else {
            *left = 0;
            return None;
        };
        *left = rest;
        inflating.ok()?;
        // A plain frame now, with no flags.
        (Cow::Owned(inflated), 0)
    } else {
        (Cow::Borrowed(body), flags)
    };
    let mut out = header[..4].to_vec();
    out.extend(if major == 3 {
        (body.len() as u32).to_be_bytes()
    } else {
        to_syncsafe(body.len())
    });
    out.extend(flags.to_be_bytes());
    out.extend_from_slice(&body);
    Some(out)
}

/// A tag of one frame, read by symphonia's own ID3v2 reader.
fn read_frame(tag: Vec<u8>) -> Option<MetadataRevision> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(tag)), Default::default());
    let mut reader = Id3v2Reader::try_new(mss, MetadataOptions::default()).ok()?;
    reader.read_all().ok().map(|read| read.revision)
}

/// Whether these are the characters of a frame's id, A to Z and 0 to 9.
/// Anything else (padding, most often) ends the frames.
fn is_id(id: &[u8]) -> bool {
    id.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// A big-endian number, eight bits to the byte.
fn plain(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |n, &b| (n << 8) | usize::from(b))
}

/// A syncsafe number, seven bits to the byte (the top one clear).
fn syncsafe(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |n, &b| (n << 7) | u32::from(b & 0x7f))
}

fn to_syncsafe(n: usize) -> [u8; 4] {
    [21, 14, 7, 0].map(|shift| (n >> shift) as u8 & 0x7f)
}

/// Undo unsynchronisation, which put a zero after every 0xff.
fn resync(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut after = false;
    for &b in data {
        if !(after && b == 0) {
            out.push(b);
        }
        after = b == 0xff;
    }
    out
}

/// Tags made in tests, here and in player.rs.
#[cfg(test)]
pub mod tests {
    use std::io::Write;

    use flate2::write::ZlibEncoder;
    use symphonia::core::meta::StandardTag;

    use super::*;

    /// A frame of ID3v2.`major` (3 or 4), its size written as the version
    /// has it.
    pub fn frame(major: u8, id: &str, flags: u16, body: &[u8]) -> Vec<u8> {
        let size = if major == 3 {
            (body.len() as u32).to_be_bytes()
        } else {
            to_syncsafe(body.len())
        };
        [id.as_bytes(), &size[..], &flags.to_be_bytes()[..], body].concat()
    }

    /// An ID3v2.4 frame with its size written as iTunes wrote some, the
    /// ID3v2.3 way.
    pub fn itunes(id: &str, body: &[u8]) -> Vec<u8> {
        [id.as_bytes(), &(body.len() as u32).to_be_bytes()[..], &[0, 0][..], body].concat()
    }

    /// A frame of ID3v2.`major` (3 or 4) with its body compressed, the way
    /// the version has it.
    pub fn compressed(major: u8, id: &str, body: &[u8]) -> Vec<u8> {
        let mut zlib = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        zlib.write_all(body).unwrap();
        let zlib = zlib.finish().unwrap();
        // Its size inflated comes first: 2.3 writes it plainly, flagging
        // only the compression; 2.4 writes it syncsafe, as its data length,
        // which it flags too.
        let (flags, size) = if major == 3 {
            (0x0080, (body.len() as u32).to_be_bytes())
        } else {
            (0x0009, to_syncsafe(body.len()))
        };
        frame(major, id, flags, &[&size[..], &zlib[..]].concat())
    }

    /// A tag of ID3v2.`major` with `flags` in its header, of `frames` and
    /// some padding after them.
    pub fn tag(major: u8, flags: u8, frames: &[Vec<u8>]) -> Vec<u8> {
        let body = [frames.concat(), vec![0; 64]].concat();
        [
            &b"ID3"[..],
            &[major, 0, flags][..],
            &to_syncsafe(body.len())[..],
            &body[..],
        ]
        .concat()
    }

    /// The body of a text frame, in Latin-1.
    pub fn text(text: &str) -> Vec<u8> {
        [&[0][..], text.as_bytes()].concat()
    }

    /// The body of a picture frame (APIC): a front cover in PNG.
    pub fn picture(png: &[u8]) -> Vec<u8> {
        [&b"\0image/png\0\x03\0"[..], png].concat()
    }

    /// `data` unsynchronised: a zero put after every 0xff.
    fn unsynchronise(data: &[u8]) -> Vec<u8> {
        data.iter()
            .flat_map(|&b| if b == 0xff { vec![b, 0] } else { vec![b] })
            .collect()
    }

    /// The text of the first tag with `key` among `frames`.
    fn find(frames: &[MetadataRevision], key: fn(&StandardTag) -> Option<&str>) -> Option<String> {
        frames
            .iter()
            .flat_map(|frame| &frame.media.tags)
            .find_map(|tag| tag.std.as_ref().and_then(key))
            .map(str::to_string)
    }

    fn title(tag: &StandardTag) -> Option<&str> {
        match tag {
            StandardTag::TrackTitle(title) => Some(title),
            _ => None,
        }
    }

    fn artist(tag: &StandardTag) -> Option<&str> {
        match tag {
            StandardTag::Artist(artist) => Some(artist),
            _ => None,
        }
    }

    /// A tag that unsynchronises the whole of itself and has an extended
    /// header, as ID3v2.3 can, is walked frame by frame all the same; and a
    /// frame that cannot be read even so (an encrypted one) is left out,
    /// not the frames after it.
    #[test]
    fn frames_are_found_in_an_unsynchronised_tag_with_an_extended_header() {
        // The title has 0xff in it in Latin-1 (ÿ), as does the picture.
        let png = [0x89, b'P', b'N', b'G', 0xff, 0x00, 0xff, 0xe0, 0xff];
        let frames = [
            frame(3, "TIT2", 0, &[&[0, 0xff][..], &b"Title"[..], &[0xff][..]].concat()),
            frame(3, "TCOP", 0x0040, &[0x80, 1, 2, 3]),
            compressed(3, "APIC", &picture(&png)),
            frame(3, "TPE1", 0, &text("Artist")),
        ];
        // The extended header: its size, flags, and the padding's size.
        let body = [&[0, 0, 0, 6, 0, 0, 0, 0, 0, 0][..], &frames.concat()[..]].concat();
        let unsynced = unsynchronise(&body);
        let file = [
            &b"ID3"[..],
            &[3, 0, 0xc0][..],
            &to_syncsafe(unsynced.len())[..],
            &unsynced[..],
            &b"audio"[..],
        ]
        .concat();

        let tags = read(&mut Cursor::new(&file)).expect("tags");
        assert_eq!(tags.end, file.len() as u64 - 5);
        assert_eq!(tags.frames.len(), 3, "the encrypted frame is left out");
        assert_eq!(find(&tags.frames, title).as_deref(), Some("ÿTitleÿ"));
        assert_eq!(find(&tags.frames, artist).as_deref(), Some("Artist"));
        let visual = tags.frames.iter().find_map(|frame| frame.media.visuals.first());
        assert_eq!(visual.map(|v| &v.data[..]), Some(&png[..]));
    }

    /// An ID3v2.4 frame is inflated however its compression is flagged:
    /// grouped (a byte ahead of the size inflated) and unsynchronised after
    /// its header, or without the size inflated, which 2.4 requires but a
    /// writer can leave out.
    #[test]
    fn id3v24_frames_are_inflated_however_flagged() {
        let png = [0x89, b'P', b'N', b'G', 0xff, 0xff, 0x00, 0xe0, 0xff];
        let body = picture(&png);
        let mut zlib = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        zlib.write_all(&body).unwrap();
        let zlib = zlib.finish().unwrap();
        // In the group 0xff, which unsynchronising puts a zero after.
        let grouped = [&[0xff][..], &to_syncsafe(body.len())[..], &zlib[..]].concat();
        let frames = [
            frame(4, "APIC", 0x004b, &unsynchronise(&grouped)),
            frame(4, "APIC", 0x0008, &zlib),
        ];
        let tags = read(&mut Cursor::new(tag(4, 0, &frames))).expect("tags");
        assert_eq!(tags.frames.len(), 2);
        for frame in &tags.frames {
            assert_eq!(frame.media.visuals.first().map(|v| &v.data[..]), Some(&png[..]));
        }
    }

    /// Compressed frames inflate to no more than is left, in all: one that
    /// would inflate to more is left out, and so is every compressed frame
    /// after it. And no more frames are looked at than are left. So no file
    /// can take much memory or long to open.
    #[test]
    fn tags_are_read_no_further_than_is_left() {
        let body = text(&"a title ".repeat(20));
        let title = compressed(3, "TIT2", &body);
        let mut left = 200;
        assert!(mend(3, &title, &mut left).is_some());
        assert_eq!(left, 200 - body.len() as u64);
        assert!(mend(3, &title, &mut left).is_none(), "more than is left");
        assert_eq!(left, 0);
        assert!(mend(3, &compressed(3, "TIT2", &text("A")), &mut left).is_none());

        let tag = tag(
            3,
            0,
            &[
                frame(3, "TIT2", 0, &text("Title")),
                frame(3, "TPE1", 0, &text("Artist")),
                frame(3, "TALB", 0, &text("Album")),
            ],
        );
        let mut left = Left {
            frames: 2,
            inflated: MOST,
        };
        assert_eq!(frames(3, 0, &tag[10..], &mut left).len(), 2);
        assert_eq!(left.frames, 0);
    }

    /// A file that does not begin with a tag has none to read.
    #[test]
    fn a_file_without_a_tag_has_none() {
        assert!(read(&mut Cursor::new(b"\xff\xfb\x10\xc0 and the rest")).is_none());
        assert!(read(&mut Cursor::new(b"ID3")).is_none());
    }
}
