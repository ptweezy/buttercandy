//! Unpacking a release download.
//!
//! The Windows builds ship as zip files, the others as gzipped tarballs. The
//! tarballs go through the `tar` crate. The zips are read here: they are our
//! own (PowerShell's `Compress-Archive` makes them), their digest has been
//! checked against the signed manifest before they are opened, and all they
//! hold is a folder of a few files, stored or deflated. A reader for that much
//! is short, and saves a large dependency that changes every week.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

use flate2::read::{DeflateDecoder, GzDecoder};

/// Unpack the archive at `file` into the directory `dest`.
pub fn unpack(file: &Path, dest: &Path) -> Result<(), String> {
    let name = file.to_string_lossy();
    if name.ends_with(".zip") {
        let data = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        unzip(&data, dest)
    } else if name.ends_with(".tar.gz") {
        untar_gz(file, dest)
    } else {
        Err(format!("{}: not an archive buttercandy can unpack", file.display()))
    }
}

fn untar_gz(file: &Path, dest: &Path) -> Result<(), String> {
    let f = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut archive = tar::Archive::new(GzDecoder::new(std::io::BufReader::new(f)));
    archive.set_preserve_permissions(true);
    archive.set_preserve_mtime(true);
    archive.set_overwrite(true);
    // `unpack` refuses entries that would land outside `dest`.
    archive
        .unpack(dest)
        .map_err(|e| format!("could not unpack {}: {e}", file.display()))
}

/// Little-endian fields at an offset, or `None` past the end.
fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const DIRECTORY_ENTRY: u32 = 0x0201_4b50;
const LOCAL_HEADER: u32 = 0x0403_4b50;

/// The relative path an entry names, if it stays inside the archive's folder.
/// Windows PowerShell 5 wrote backslashes, so both separators count.
fn entry_path(name: &str) -> Option<PathBuf> {
    // No drive letters, whatever system this is.
    if name.contains(':') {
        return None;
    }
    let name = name.replace('\\', "/");
    let path = PathBuf::from(name.trim_end_matches('/'));
    let inside = path.components().all(|c| matches!(c, Component::Normal(_)));
    (inside && path.components().next().is_some()).then_some(path)
}

/// Unpack a zip archive held in memory into `dest`. Every entry is found
/// through the central directory, which always knows its sizes, and its
/// CRC-32 is checked.
fn unzip(data: &[u8], dest: &Path) -> Result<(), String> {
    let bad = |what: &str| format!("damaged zip archive: {what}");
    // The end-of-directory record is the last thing in the file, followed
    // only by a comment of up to 64 KiB.
    let earliest = data.len().saturating_sub(22 + 0xffff);
    let end = (earliest..=data.len().saturating_sub(22))
        .rev()
        .find(|&at| u32_at(data, at) == Some(END_OF_DIRECTORY))
        .ok_or_else(|| bad("no central directory"))?;
    let count = u16_at(data, end + 10).ok_or_else(|| bad("short record"))?;
    let mut at = u32_at(data, end + 16).ok_or_else(|| bad("short record"))? as usize;
    if count == 0xffff || at == 0xffff_ffff {
        return Err(bad("zip64 archives are not supported"));
    }

    for _ in 0..count {
        if u32_at(data, at) != Some(DIRECTORY_ENTRY) {
            return Err(bad("directory entry expected"));
        }
        let field = |offset| u16_at(data, at + offset).ok_or_else(|| bad("short directory entry"));
        let flags = field(8)?;
        let method = field(10)?;
        let crc = u32_at(data, at + 16).ok_or_else(|| bad("short directory entry"))?;
        let packed = u32_at(data, at + 20).ok_or_else(|| bad("short directory entry"))? as usize;
        let size = u32_at(data, at + 24).ok_or_else(|| bad("short directory entry"))? as usize;
        let (name_len, extra_len, comment_len) = (field(28)?, field(30)?, field(32)?);
        let local = u32_at(data, at + 42).ok_or_else(|| bad("short directory entry"))? as usize;
        let name = data
            .get(at + 46..at + 46 + name_len)
            .ok_or_else(|| bad("short directory entry"))?;
        let name = String::from_utf8_lossy(name).into_owned();
        at += 46 + name_len + extra_len + comment_len;

        let path = entry_path(&name).ok_or(format!("zip entry '{name}' points outside the archive"))?;
        let out = dest.join(&path);
        if name.ends_with('/') || name.ends_with('\\') {
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            continue;
        }
        if flags & 1 != 0 {
            return Err(format!("zip entry '{name}' is encrypted"));
        }

        // The data follows the entry's local header, whose name and extra
        // field may differ in length from the directory's copy.
        if u32_at(data, local) != Some(LOCAL_HEADER) {
            return Err(bad("local header expected"));
        }
        let start = local
            + 30
            + u16_at(data, local + 26).ok_or_else(|| bad("short local header"))?
            + u16_at(data, local + 28).ok_or_else(|| bad("short local header"))?;
        let raw = data
            .get(start..start + packed)
            .ok_or_else(|| bad("entry runs past the end"))?;
        let mut bytes = Vec::with_capacity(size);
        match method {
            0 => bytes.extend_from_slice(raw),
            8 => {
                DeflateDecoder::new(raw)
                    .take(size as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("zip entry '{name}': {e}"))?;
            }
            m => return Err(format!("zip entry '{name}' uses compression method {m}")),
        }
        let mut sum = flate2::Crc::new();
        sum.update(&bytes);
        if bytes.len() != size || sum.sum() != crc {
            return Err(format!("zip entry '{name}' is damaged"));
        }

        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::tests::scratch;

    /// A zip archive made the way .NET makes them: local headers, then the
    /// central directory, then the end record. `deflate` picks the method.
    fn make_zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        use flate2::write::DeflateEncoder;
        use std::io::Write;
        let mut out = Vec::new();
        let mut directory = Vec::new();
        for (name, body) in entries {
            let mut crc = flate2::Crc::new();
            crc.update(body);
            let packed = if deflate {
                let mut e = DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(body).unwrap();
                e.finish().unwrap()
            } else {
                body.to_vec()
            };
            let offset = out.len() as u32;
            let method: u16 = if deflate { 8 } else { 0 };
            // A local header with an extra field the directory does not have.
            out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
            out.extend_from_slice(&[20, 0, 0, 0]);
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&crc.sum().to_le_bytes());
            out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&4u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&[0xfe, 0xca, 0, 0]);
            out.extend_from_slice(&packed);

            directory.extend_from_slice(&DIRECTORY_ENTRY.to_le_bytes());
            directory.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
            directory.extend_from_slice(&method.to_le_bytes());
            directory.extend_from_slice(&[0; 4]);
            directory.extend_from_slice(&crc.sum().to_le_bytes());
            directory.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(body.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&[0; 12]);
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(name.as_bytes());
        }
        let dir_at = out.len() as u32;
        out.extend_from_slice(&directory);
        out.extend_from_slice(&END_OF_DIRECTORY.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        out.extend_from_slice(&dir_at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn zips_unpack_stored_and_deflated() {
        let exe: Vec<u8> = (0..50_000u32).map(|i| (i * 7 % 251) as u8).collect();
        for deflate in [false, true] {
            let zip = make_zip(
                &[
                    ("buttercandy/", b""),
                    ("buttercandy/buttercandy.exe", &exe),
                    ("buttercandy\\LICENSE", b"AGPL"),
                ],
                deflate,
            );
            let dir = scratch(&format!("unzip-{deflate}"));
            unzip(&zip, &dir).unwrap();
            assert_eq!(std::fs::read(dir.join("buttercandy/buttercandy.exe")).unwrap(), exe);
            assert_eq!(std::fs::read(dir.join("buttercandy/LICENSE")).unwrap(), b"AGPL");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_damaged_zip_is_refused() {
        let zip = make_zip(&[("buttercandy/buttercandy.exe", b"MZ program bytes")], false);
        let dir = scratch("unzip-damaged");
        // A flipped byte in the stored data (after a 30-byte header, the
        // 27-byte name and a 4-byte extra field) fails its CRC.
        let mut flipped = zip.clone();
        flipped[30 + 27 + 4 + 3] ^= 1;
        assert!(unzip(&flipped, &dir).is_err());
        // A cut-off archive has no directory.
        assert!(unzip(&zip[..zip.len() - 10], &dir).is_err());
        assert!(unzip(b"", &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_entries_stay_inside() {
        for name in ["../evil", "buttercandy/../../evil", "/etc/evil", "C:\\evil", "\\evil"] {
            let zip = make_zip(&[(name, b"x")], false);
            let dir = scratch("unzip-escape");
            assert!(unzip(&zip, &dir).is_err(), "{name}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        assert_eq!(
            entry_path("buttercandy/README.md"),
            Some(PathBuf::from("buttercandy/README.md"))
        );
        assert_eq!(
            entry_path("buttercandy\\README.md"),
            Some(PathBuf::from("buttercandy/README.md"))
        );
    }

    #[test]
    fn tarballs_unpack_with_their_modes() {
        let dir = scratch("untar");
        let file = dir.join("test.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(&file).unwrap(), flate2::Compression::fast());
            let mut tar = tar::Builder::new(gz);
            let mut header = tar::Header::new_gnu();
            header.set_size(5);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, "buttercandy/buttercandy", &b"\x7fELF!"[..])
                .unwrap();
            tar.into_inner().unwrap().finish().unwrap();
        }
        let out = dir.join("out");
        std::fs::create_dir(&out).unwrap();
        unpack(&file, &out).unwrap();
        let exe = out.join("buttercandy/buttercandy");
        assert_eq!(std::fs::read(&exe).unwrap(), b"\x7fELF!");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
