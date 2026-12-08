//! Unpacking a release download.
//!
//! A Windows build is the program itself. The others are gzipped tarballs,
//! which go through the `tar` crate.

use std::path::Path;

use flate2::read::GzDecoder;

/// Unpack the download at `file` into the directory `dest`, which then holds
/// a `buttercandy` folder with the program in it, as the tarballs do.
pub fn unpack(file: &Path, dest: &Path) -> Result<(), String> {
    let name = file.to_string_lossy();
    if name.ends_with(".exe") {
        // Copied rather than moved, which only reads the fresh download, as
        // a virus scanner may still be doing.
        let folder = dest.join("buttercandy");
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let program = folder.join("buttercandy.exe");
        std::fs::copy(file, &program).map_err(|e| format!("{}: {e}", program.display()))?;
        Ok(())
    } else if name.ends_with(".tar.gz") {
        untar_gz(file, dest)
    } else {
        Err(format!("{}: not a download buttercandy can install", file.display()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::tests::scratch;

    #[test]
    fn a_windows_download_is_the_program() {
        let dir = scratch("exe");
        let file = dir.join("buttercandy-windows-amd64.exe");
        std::fs::write(&file, b"MZ program bytes").unwrap();
        let out = dir.join("out");
        std::fs::create_dir(&out).unwrap();
        unpack(&file, &out).unwrap();
        assert_eq!(
            std::fs::read(out.join("buttercandy/buttercandy.exe")).unwrap(),
            b"MZ program bytes"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_downloads_are_refused() {
        let dir = scratch("refused");
        // 0.1.0 shipped Windows builds as zips; nothing reads them now.
        let file = dir.join("buttercandy-windows-amd64.zip");
        std::fs::write(&file, b"PK\x03\x04").unwrap();
        assert!(unpack(&file, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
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
