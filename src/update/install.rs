//! Putting a new release where the running one is.
//!
//! The new release is unpacked beside the old, in a staging directory on the
//! same file system, and checked there: on macOS its code signature, and on
//! every system that it starts and reports the version the manifest promised.
//! Only then does it move into place, by renaming, so that a copy is never
//! left half-written:
//!
//! - **macOS**: the new app bundle and the old swap places in one atomic
//!   rename, and the old one is deleted. The running process carries on from
//!   the files it already has open.
//! - **Linux**: the new program is renamed over the old, which the running
//!   process keeps open until it exits.
//! - **Windows**: a running program cannot be overwritten, but it can be
//!   moved: the old one moves into the staging directory and the new one
//!   takes its place. What cannot be deleted then is deleted on a later run.
//!
//! The next launch runs the new release.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::Version;
use super::archive;

/// What the staging directories beside the program are called, followed by
/// the process id of the run that made one.
const STAGING_PREFIX: &str = ".buttercandy-update-";

/// Hints for the user when a copy cannot update itself.
pub const DOWNLOAD: &str = "get it from github.com/ptweezy/buttercandy";
const MOVE_TO_APPLICATIONS: &str = "move buttercandy to Applications to update it";

/// Where this copy of buttercandy is, and who looks after it.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// This copy replaces itself. The path is the program, or on macOS the
    /// app bundle that holds it.
    Own(PathBuf),
    /// A package manager installed this copy, and updates it: how.
    Managed(&'static str),
    /// This copy cannot be replaced where it is: what to do instead.
    Stuck(&'static str),
}

/// Find this copy of buttercandy.
pub fn locate() -> Place {
    let Ok(exe) = std::env::current_exe() else {
        return Place::Stuck(DOWNLOAD);
    };
    // Through any symbolic link, to the file itself. (Not on Windows, where
    // that would make it a `\\?\` path, and links to programs are rare.)
    #[cfg(unix)]
    let exe = exe.canonicalize().unwrap_or(exe);
    let sandbox = if std::env::var_os("FLATPAK_ID").is_some() {
        Some("flatpak update")
    } else if std::env::var_os("SNAP").is_some() {
        Some("snap refresh buttercandy")
    } else {
        None
    };
    classify(&exe.to_string_lossy(), std::env::consts::OS, sandbox)
}

/// Who looks after the program at `exe` on the system `os`, by where it is.
/// A copy a package manager installed is left to the package manager, or
/// the two would disagree about what is installed.
fn classify(exe: &str, os: &str, sandbox: Option<&'static str>) -> Place {
    if let Some(how) = sandbox {
        return Place::Managed(how);
    }
    match os {
        "macos" => {
            if exe.contains("/Cellar/") {
                return Place::Managed("brew upgrade buttercandy");
            }
            // An app opened straight from the Downloads folder runs from a
            // read-only copy somewhere random (App Translocation).
            if exe.contains("/AppTranslocation/") {
                return Place::Stuck(MOVE_TO_APPLICATIONS);
            }
            // The program is Contents/MacOS/<name> inside the bundle, and the
            // bundle (wherever it is, whatever it is called) is what is
            // replaced. The Homebrew cask's copy is one of these too.
            let path = Path::new(exe);
            let bundle = path.parent().and_then(Path::parent).and_then(Path::parent);
            match bundle {
                Some(b)
                    if b.extension().is_some_and(|e| e == "app")
                        && path.parent().is_some_and(|p| p.ends_with("Contents/MacOS")) =>
                {
                    Place::Own(b.to_path_buf())
                }
                _ => Place::Stuck(DOWNLOAD),
            }
        }
        "windows" => {
            let lower = exe.to_lowercase().replace('/', "\\");
            if lower.contains("\\scoop\\apps\\") {
                Place::Managed("scoop update buttercandy")
            } else if lower.contains("\\winget\\packages\\") || lower.contains("\\winget\\links\\") {
                Place::Managed("winget upgrade buttercandy")
            } else if lower.contains("\\chocolatey\\") {
                Place::Managed("choco upgrade buttercandy")
            } else {
                Place::Own(PathBuf::from(exe))
            }
        }
        _ => {
            if exe.starts_with("/nix/store/") {
                Place::Managed("update it through Nix")
            } else if exe.contains("/Cellar/") || exe.contains("/.linuxbrew/") {
                Place::Managed("brew upgrade buttercandy")
            } else if exe.starts_with("/usr/") && !exe.starts_with("/usr/local/") {
                Place::Managed("update it with your package manager")
            } else {
                Place::Own(PathBuf::from(exe))
            }
        }
    }
}

/// Why a new release could not be put in place.
#[derive(Debug)]
pub enum Failure {
    /// This copy cannot be replaced where it is: what to do instead.
    Stuck(&'static str),
    /// Something went wrong that may go right next time.
    Error(String),
}

impl From<String> for Failure {
    fn from(e: String) -> Self {
        Failure::Error(e)
    }
}

/// A directory beside the copy being replaced, where the new release is
/// downloaded, unpacked and checked. It goes away when dropped, as far as it
/// can (on Windows it holds the program that was running).
pub struct Staging {
    dir: PathBuf,
    target: PathBuf,
}

impl Staging {
    /// Make one beside `target`, or find out that nothing can be written
    /// there.
    pub fn new(target: &Path) -> Result<Self, Failure> {
        let parent = target.parent().ok_or(Failure::Stuck(DOWNLOAD))?;
        let dir = parent.join(format!("{STAGING_PREFIX}{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        match std::fs::create_dir(&dir) {
            Ok(()) => Ok(Self {
                dir,
                target: target.to_path_buf(),
            }),
            // Running from the disk image, say.
            #[cfg(target_os = "macos")]
            Err(e) if e.kind() == std::io::ErrorKind::ReadOnlyFilesystem => Err(Failure::Stuck(MOVE_TO_APPLICATIONS)),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
                ) =>
            {
                log::info!("cannot update {}: {e}", target.display());
                Err(Failure::Stuck(DOWNLOAD))
            }
            Err(e) => Err(Failure::Error(format!("{}: {e}", dir.display()))),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Unpack the release in `archive`, check it, and put it in place of
    /// the old one.
    pub fn install(&self, archive: &Path, version: &Version) -> Result<(), Failure> {
        let unpacked = self.dir.join("new");
        std::fs::create_dir(&unpacked).map_err(|e| format!("{}: {e}", unpacked.display()))?;
        archive::unpack(archive, &unpacked)?;
        let _ = std::fs::remove_file(archive);
        #[cfg(target_os = "macos")]
        {
            self.swap_bundle(&unpacked.join("buttercandy.app"), version)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.swap_files(&unpacked.join("buttercandy"), version)?;
            // A copy the Windows installer put here is listed with its
            // version, which is no longer the one it was installed as.
            #[cfg(windows)]
            if let Some(dir) = self.target.parent() {
                super::listing::record_version(dir, &version.to_string());
            }
            Ok(())
        }
    }

    /// Put the app bundle at `new` in place of the old one.
    #[cfg(target_os = "macos")]
    fn swap_bundle(&self, new: &Path, version: &Version) -> Result<(), Failure> {
        let signed = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(new)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("could not run codesign: {e}"))?;
        if !signed.success() {
            return Err(Failure::Error("the new app's code signature does not check out".into()));
        }
        reports_version(&new.join("Contents/MacOS/buttercandy"), version)?;
        // Finder and Launch Services notice a bundle has changed by its date.
        if let Ok(dir) = std::fs::File::open(new) {
            let _ = dir.set_modified(std::time::SystemTime::now());
        }
        swap_dirs(new, &self.target, &self.dir.join("old.app")).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                Failure::Stuck(DOWNLOAD)
            } else {
                Failure::Error(format!("could not replace {}: {e}", self.target.display()))
            }
        })
    }

    /// Put the program in the folder `new` in place of the old one, and
    /// the documents that travel with it in place of theirs, if the program
    /// is still in a folder of its own (one called buttercandy-something),
    /// not one it shares with other people's READMEs.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn swap_files(&self, new: &Path, version: &Version) -> Result<(), Failure> {
        let name = if cfg!(windows) {
            "buttercandy.exe"
        } else {
            "buttercandy"
        };
        let program = new.join(name);
        reports_version(&program, version)?;
        let dir = self.target.parent().ok_or(Failure::Stuck(DOWNLOAD))?;
        let own_folder = dir
            .file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("buttercandy"));
        if own_folder && let Ok(entries) = std::fs::read_dir(new) {
            for entry in entries.flatten() {
                let old = dir.join(entry.file_name());
                if entry.file_name() != name
                    && entry.path().is_file()
                    && old.is_file()
                    && let Err(e) = retry(|| std::fs::rename(entry.path(), &old))
                {
                    log::warn!("could not update {}: {e}", old.display());
                }
            }
        }
        replace_program(&program, &self.target, &self.dir.join("old")).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                Failure::Stuck(DOWNLOAD)
            } else {
                Failure::Error(format!("could not replace {}: {e}", self.target.display()))
            }
        })
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Remove the staging directories earlier updates left beside `target`. The
/// caller holds the update lock, so none of them is in use.
pub fn clean_up(target: &Path) {
    let Some(Ok(entries)) = target.parent().map(std::fs::read_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(STAGING_PREFIX) && entry.path().is_dir() {
            match std::fs::remove_dir_all(entry.path()) {
                Ok(()) => log::info!("removed {}", entry.path().display()),
                // An old copy that is still running.
                Err(e) => log::debug!("could not remove {} yet: {e}", entry.path().display()),
            }
        }
    }
}

/// Fail unless the program at `exe` starts and says it is `version`.
fn reports_version(exe: &Path, version: &Version) -> Result<(), Failure> {
    let mut child = Command::new(exe)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start the new version: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Error("the new version did not answer".into()));
            }
        }
    };
    let mut said = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut said);
    }
    let want = format!("buttercandy {version}");
    if status.success() && said.trim() == want {
        Ok(())
    } else {
        Err(Failure::Error(format!(
            "the new version said '{}' ({status}), not '{want}'",
            said.trim()
        )))
    }
}

/// Run `f` again for a couple of seconds while it fails: on Windows a virus
/// scanner looking at a new file keeps it from being moved.
fn retry(mut f: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let tries = if cfg!(windows) { 10 } else { 1 };
    for _ in 1..tries {
        if f().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    f()
}

/// Put the program `new` in place of `target`. On Windows the running
/// program moves to `aside` first, and back if the new one will not go in.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn replace_program(new: &Path, target: &Path, aside: &Path) -> std::io::Result<()> {
    if cfg!(windows) {
        retry(|| std::fs::rename(target, aside))?;
        if let Err(e) = retry(|| std::fs::rename(new, target)) {
            let _ = std::fs::rename(aside, target);
            return Err(e);
        }
        Ok(())
    } else {
        // An atomic replacement; `aside` is not needed.
        let _ = aside;
        std::fs::rename(new, target)
    }
}

/// Swap the directories `new` and `target` in one atomic step, which leaves
/// the old one at `new`. Where the file system cannot do that, `target`
/// moves to `aside` and `new` takes its place, as quickly as two renames go.
#[cfg(target_os = "macos")]
fn swap_dirs(new: &Path, target: &Path, aside: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_uint};
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }
    const RENAME_SWAP: c_uint = 0x2;
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(std::io::Error::other);
    let (from, to) = (c(new)?, c(target)?);
    // SAFETY: two valid NUL-terminated paths that outlive the call.
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_SWAP) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        return Err(e);
    }
    log::info!("no atomic swap here ({e}); replacing in two steps");
    std::fs::rename(target, aside)?;
    if let Err(e) = std::fs::rename(new, target) {
        let _ = std::fs::rename(aside, target);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::tests::scratch;

    #[test]
    fn package_managers_keep_their_own() {
        let own = |p: &str| Place::Own(PathBuf::from(p));
        let cases: &[(&str, &str, Place)] = &[
            // macOS: the bundle is what is replaced, wherever it is.
            (
                "/Applications/buttercandy.app/Contents/MacOS/buttercandy",
                "macos",
                own("/Applications/buttercandy.app"),
            ),
            (
                "/Users/me/Apps/candy.app/Contents/MacOS/buttercandy",
                "macos",
                own("/Users/me/Apps/candy.app"),
            ),
            (
                "/private/var/folders/xy/T/AppTranslocation/1234/d/buttercandy.app/Contents/MacOS/buttercandy",
                "macos",
                Place::Stuck(MOVE_TO_APPLICATIONS),
            ),
            (
                "/opt/homebrew/Cellar/buttercandy/0.2.0/bin/buttercandy",
                "macos",
                Place::Managed("brew upgrade buttercandy"),
            ),
            ("/Users/me/bin/buttercandy", "macos", Place::Stuck(DOWNLOAD)),
            // Windows.
            (
                "C:\\Users\\me\\Apps\\buttercandy\\buttercandy.exe",
                "windows",
                own("C:\\Users\\me\\Apps\\buttercandy\\buttercandy.exe"),
            ),
            // Where the installer puts it: its own too, whoever ran the
            // installer, winget included.
            (
                "C:\\Users\\me\\AppData\\Local\\Programs\\buttercandy\\buttercandy.exe",
                "windows",
                own("C:\\Users\\me\\AppData\\Local\\Programs\\buttercandy\\buttercandy.exe"),
            ),
            (
                "C:\\Users\\me\\scoop\\apps\\buttercandy\\0.2.0\\buttercandy.exe",
                "windows",
                Place::Managed("scoop update buttercandy"),
            ),
            (
                "C:\\Users\\me\\AppData\\Local\\Microsoft\\WinGet\\Packages\\ptweezy.buttercandy_x\\buttercandy\\buttercandy.exe",
                "windows",
                Place::Managed("winget upgrade buttercandy"),
            ),
            // Linux.
            (
                "/home/me/Apps/buttercandy/buttercandy",
                "linux",
                own("/home/me/Apps/buttercandy/buttercandy"),
            ),
            ("/usr/local/bin/buttercandy", "linux", own("/usr/local/bin/buttercandy")),
            (
                "/usr/bin/buttercandy",
                "linux",
                Place::Managed("update it with your package manager"),
            ),
            (
                "/nix/store/abc-buttercandy-0.2.0/bin/buttercandy",
                "linux",
                Place::Managed("update it through Nix"),
            ),
            (
                "/home/linuxbrew/.linuxbrew/Cellar/buttercandy/0.2.0/bin/buttercandy",
                "linux",
                Place::Managed("brew upgrade buttercandy"),
            ),
        ];
        for (exe, os, want) in cases {
            assert_eq!(&classify(exe, os, None), want, "{exe}");
        }
        assert_eq!(
            classify("/app/bin/buttercandy", "linux", Some("flatpak update")),
            Place::Managed("flatpak update")
        );
    }

    /// A stand-in for a release: a shell script that answers `--version`.
    #[cfg(unix)]
    fn fake_release(dir: &Path, version: &str, archive: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let folder = dir.join("buttercandy");
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("buttercandy");
        std::fs::write(&program, format!("#!/bin/sh\necho 'buttercandy {version}'\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(folder.join("README.md"), format!("readme {version}")).unwrap();
        std::fs::write(folder.join("NEW.md"), "only in the new release").unwrap();
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(archive).unwrap(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        tar.append_dir_all("buttercandy", &folder).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_replaced_with_its_documents() {
        let root = scratch("install");
        let installed = root.join("buttercandy");
        std::fs::create_dir(&installed).unwrap();
        let target = installed.join("buttercandy");
        std::fs::write(&target, "old program").unwrap();
        std::fs::write(installed.join("README.md"), "old readme").unwrap();

        let release = root.join("release");
        let archive = root.join("buttercandy-linux-amd64.tar.gz");
        fake_release(&release, "0.3.0", &archive);

        let staging = Staging::new(&target).unwrap();
        let dir = staging.dir().to_path_buf();
        let unpacked = dir.join("new");
        std::fs::create_dir(&unpacked).unwrap();
        archive::unpack(&archive, &unpacked).unwrap();
        staging
            .swap_files(&unpacked.join("buttercandy"), &Version::parse("0.3.0").unwrap())
            .unwrap();
        drop(staging);
        assert!(std::fs::read_to_string(&target).unwrap().contains("buttercandy 0.3.0"));
        assert_eq!(
            std::fs::read_to_string(installed.join("README.md")).unwrap(),
            "readme 0.3.0"
        );
        // Documents the user did not have stay out, and nothing is left over.
        assert!(!installed.join("NEW.md").exists());
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_shared_folder_keeps_its_documents() {
        let root = scratch("install-shared");
        let bin = root.join("bin");
        std::fs::create_dir(&bin).unwrap();
        let target = bin.join("buttercandy");
        std::fs::write(&target, "old program").unwrap();
        std::fs::write(bin.join("README.md"), "someone else's readme").unwrap();
        let archive = root.join("buttercandy-linux-amd64.tar.gz");
        fake_release(&root.join("release"), "0.3.0", &archive);

        let staging = Staging::new(&target).unwrap();
        let unpacked = staging.dir().join("new");
        std::fs::create_dir(&unpacked).unwrap();
        archive::unpack(&archive, &unpacked).unwrap();
        staging
            .swap_files(&unpacked.join("buttercandy"), &Version::parse("0.3.0").unwrap())
            .unwrap();
        drop(staging);
        assert!(std::fs::read_to_string(&target).unwrap().contains("buttercandy 0.3.0"));
        assert_eq!(
            std::fs::read_to_string(bin.join("README.md")).unwrap(),
            "someone else's readme"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_release_that_says_the_wrong_version_is_refused() {
        let root = scratch("install-wrong");
        let target = root.join("buttercandy");
        std::fs::write(&target, "old program").unwrap();
        let archive = root.join("buttercandy-linux-amd64.tar.gz");
        fake_release(&root.join("release"), "0.2.9", &archive);
        let staging = Staging::new(&target).unwrap();
        let unpacked = staging.dir().join("new");
        std::fs::create_dir(&unpacked).unwrap();
        archive::unpack(&archive, &unpacked).unwrap();
        assert!(matches!(
            staging.swap_files(&unpacked.join("buttercandy"), &Version::parse("0.3.0").unwrap()),
            Err(Failure::Error(_))
        ));
        drop(staging);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "old program");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn bundles_swap_in_one_step() {
        let root = scratch("swap");
        let (new, target) = (root.join("new.app"), root.join("buttercandy.app"));
        std::fs::create_dir_all(new.join("Contents")).unwrap();
        std::fs::create_dir_all(target.join("Contents")).unwrap();
        std::fs::write(new.join("Contents/v"), "new").unwrap();
        std::fs::write(target.join("Contents/v"), "old").unwrap();
        swap_dirs(&new, &target, &root.join("aside.app")).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("Contents/v")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(new.join("Contents/v")).unwrap(), "old");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn old_staging_is_cleaned_up() {
        let root = scratch("clean");
        let target = root.join("buttercandy");
        std::fs::write(&target, "program").unwrap();
        std::fs::create_dir_all(root.join(format!("{STAGING_PREFIX}1/new"))).unwrap();
        std::fs::create_dir_all(root.join("keep")).unwrap();
        clean_up(&target);
        assert!(!root.join(format!("{STAGING_PREFIX}1")).exists());
        assert!(root.join("keep").exists() && target.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
