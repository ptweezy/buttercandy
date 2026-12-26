//! Finding audio files and naming them.

use std::path::{Path, PathBuf};

/// Extensions we can decode (see the symphonia features in Cargo.toml).
pub const EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "oga", "m4a", "m4b", "mp4", "aac", "aiff", "aif", "caf", "mka", "mp2", "mp1",
];

/// Whether `path` names a file we can decode, by its extension. A file whose
/// name begins with `._` is not one, whatever its extension: it is where a
/// Mac keeps the metadata of the file it is named after, beside that file on
/// a drive that cannot hold it (FAT, exFAT, a network share), and in a
/// `__MACOSX` folder in the zips it makes.
pub fn is_audio(path: &Path) -> bool {
    let sidecar = path
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"._"));
    !sidecar
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    // (The listing itself says which of them are folders, and on a slow disk,
    // or one across a network, asking after every song again would take long.
    // What a link leads to it does not say, and some network shares list a
    // link as a file: so all else is asked after.)
    let mut entries: Vec<(PathBuf, bool)> = entries
        .flatten()
        .map(|e| {
            let path = e.path();
            let folder = match e.file_type() {
                Ok(kind) if kind.is_dir() => true,
                Ok(kind) if kind.is_file() && is_audio(&path) => false,
                _ => path.is_dir(),
            };
            (path, folder)
        })
        .collect();
    entries.sort_by_cached_key(|(p, _)| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    for (path, folder) in entries {
        if folder {
            if depth > 0 {
                walk(&path, depth - 1, out);
            }
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

/// Turn dropped or picked paths into a flat list of audio files; folders are
/// searched a few levels deep, in name order.
pub fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_dir() {
            walk(&path, 4, &mut out);
        } else if is_audio(&path) {
            out.push(path);
        }
    }
    out
}

/// A (title, artist) guess from a file name, used until tags are read.
/// Understands `Artist - Title` and leading track numbers.
pub fn display_name(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut name = stem.replace('_', " ");
    name = name.trim().to_string();

    // Strip "07 ", "07. ", "07 - ", "1-07 " and friends.
    let digits = name.chars().take_while(|c| c.is_ascii_digit() || *c == '-').count();
    if (1..=5).contains(&digits) && name[..digits].chars().any(|c| c.is_ascii_digit()) {
        let rest = name[digits..].trim_start_matches(['.', ' ', '-']);
        let separated = name[digits..].starts_with(['.', ' ', '-']) || name[..digits].ends_with('-');
        if separated && !rest.is_empty() && rest.chars().any(|c| c.is_alphabetic()) {
            name = rest.to_string();
        }
    }

    match name.split_once(" - ") {
        Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => {
            (title.trim().to_string(), artist.trim().to_string())
        }
        _ if name.is_empty() => ("Unknown track".to_string(), String::new()),
        _ => (name, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> (String, String) {
        display_name(Path::new(s))
    }

    #[test]
    fn names_from_files() {
        assert_eq!(name("Daft Punk - Voyager.mp3"), ("Voyager".into(), "Daft Punk".into()));
        assert_eq!(name("07 - Voyager.flac"), ("Voyager".into(), "".into()));
        assert_eq!(
            name("07. Daft Punk - Voyager.flac"),
            ("Voyager".into(), "Daft Punk".into())
        );
        assert_eq!(name("1-07 Voyager.m4a"), ("Voyager".into(), "".into()));
        assert_eq!(name("some_song_name.wav"), ("some song name".into(), "".into()));
        // A name that is only a number stays as it is.
        assert_eq!(name("1979.mp3"), ("1979".into(), "".into()));
    }

    #[test]
    fn audio_extensions() {
        assert!(is_audio(Path::new("a/b/Song.MP3")));
        assert!(is_audio(Path::new("x.flac")));
        assert!(!is_audio(Path::new("cover.jpg")));
        assert!(!is_audio(Path::new("noext")));
    }

    /// The files a Mac keeps a song's metadata in, named `._` and the song's
    /// name, beside it on some drives and under `__MACOSX` in its zips, are
    /// not songs: a folder that has them lists each song once, and one
    /// dropped by itself adds nothing.
    #[test]
    fn a_macs_sidecar_files_are_not_songs() {
        assert!(!is_audio(Path::new("Album/._01 Song.mp3")));
        assert!(is_audio(Path::new("Album/01 Song.mp3")));
        let dir = std::env::temp_dir().join(format!("buttercandy-sidecars-{}", std::process::id()));
        let (album, zipped) = (dir.join("Album"), dir.join("__MACOSX").join("Album"));
        for folder in [&album, &zipped] {
            std::fs::create_dir_all(folder).unwrap();
        }
        for name in ["01 Song.mp3", "._01 Song.mp3", "02 Other.m4a", "._02 Other.m4a"] {
            std::fs::write(album.join(name), b"").unwrap();
        }
        std::fs::write(zipped.join("._01 Song.mp3"), b"").unwrap();
        let listed = expand(vec![dir.clone()]);
        let dropped = expand(vec![album.join("._01 Song.mp3")]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(listed, vec![album.join("01 Song.mp3"), album.join("02 Other.m4a")]);
        assert!(dropped.is_empty());
    }

    /// A link in a folder counts as what it leads to: a folder is searched, a
    /// song is a song, and one that leads nowhere is neither.
    #[cfg(unix)]
    #[test]
    fn links_are_followed() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("buttercandy-links-{}", std::process::id()));
        let (album, elsewhere) = (dir.join("Album"), dir.join("Elsewhere"));
        for folder in [&album, &elsewhere] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(elsewhere.join("one.mp3"), b"").unwrap();
        symlink(&elsewhere, album.join("a folder")).unwrap();
        symlink("../Elsewhere/one.mp3", album.join("b.mp3")).unwrap();
        symlink("nowhere", album.join("c")).unwrap();
        let listed = expand(vec![album.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(listed, [album.join("a folder/one.mp3"), album.join("b.mp3")]);
    }
}
