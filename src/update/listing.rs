//! The entry Windows keeps for a copy the installer put in place.
//!
//! The installer (packaging/windows/buttercandy.iss) lists buttercandy under
//! Installed apps, with the version it installed. A copy that then updates
//! itself would leave that entry naming the old version, and winget, which
//! goes by the entry, would offer the release already running as an upgrade.
//! So an update corrects the entry, if the copy it replaced is the one the
//! entry is for. A copy saved anywhere else has no entry, and touches none.

use std::path::Path;

/// The entry's key under HKEY_CURRENT_USER: the installer's AppId, with the
/// `_is1` Inno Setup adds to it.
pub const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{D3D44DC2-FEAD-47BA-A931-5E17B79E1ADA}_is1";

/// Whether `listed`, the folder an entry says its program is in, is `dir`.
/// Windows compares paths without regard to case, the installer writes the
/// folder with a backslash after it, and a path may come in its long form,
/// which begins `\\?\`.
fn same_folder(listed: &str, dir: &Path) -> bool {
    fn plain(path: &str) -> String {
        let path = path.trim().replace('/', "\\");
        let path = path.strip_prefix("\\\\?\\").unwrap_or(&path);
        path.trim_end_matches('\\').to_lowercase()
    }
    let listed = plain(listed);
    !listed.is_empty() && listed == plain(&dir.to_string_lossy())
}

/// The first two numbers of a version, which the installer also lists apart
/// from the whole of it.
fn leading_numbers(version: &str) -> Option<(u32, u32)> {
    let mut numbers = version.split(['.', '-', '+']).map(|part| part.parse().ok());
    Some((numbers.next()??, numbers.next()??))
}

/// Tell Windows that the copy in `dir` is now `version`, if `dir` is where
/// the installer put buttercandy. Nothing depends on this having worked: the
/// next run of an installer writes the entry afresh.
#[cfg(windows)]
pub fn record_version(dir: &Path, version: &str) {
    record_version_at(KEY, dir, version);
}

#[cfg(windows)]
fn record_version_at(key: &str, dir: &Path, version: &str) {
    match registry::read(key, "InstallLocation") {
        Some(listed) if same_folder(&listed, dir) => {
            if let Err(code) = registry::write(key, "DisplayVersion", version) {
                log::warn!("could not tell Windows that this is now {version}: error {code}");
                return;
            }
            // Inno Setup keeps the first two numbers as well, under two
            // names each. Those that are there follow the version.
            let Some((major, minor)) = leading_numbers(version) else {
                return;
            };
            for (name, number) in [
                ("MajorVersion", major),
                ("VersionMajor", major),
                ("MinorVersion", minor),
                ("VersionMinor", minor),
            ] {
                if registry::read_number(key, name).is_some()
                    && let Err(code) = registry::write_number(key, name, number)
                {
                    log::warn!("could not correct {name} in the entry Windows keeps: error {code}");
                }
            }
        }
        // Another copy is the installed one, or none is.
        _ => {}
    }
}

/// Text and number values under HKEY_CURRENT_USER, which need no rights to
/// write.
#[cfg(windows)]
mod registry {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
    };

    /// `text` as Windows takes it: UTF-16, with a zero after it.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The text value `name` of `key`, if the key has one.
    pub fn read(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut text = [0u16; 2048];
        let mut bytes = std::mem::size_of_val(&text) as u32;
        // SAFETY: the names are zero-terminated and outlive the call, and
        // `bytes` says how much room `text` has; the call writes at most
        // that, and sets `bytes` to what it wrote.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status != 0 {
            return None;
        }
        let units = (bytes as usize / 2).min(text.len());
        let value = String::from_utf16_lossy(&text[..units]);
        Some(value.trim_end_matches('\0').to_string())
    }

    /// Set the text value `name` of `key` to `value`. This makes a key that
    /// is not there, so only write to one that `read` has found.
    pub fn write(key: &str, name: &str, value: &str) -> Result<(), u32> {
        let (key, name, value) = (wide(key), wide(name), wide(value));
        let bytes = std::mem::size_of_val(value.as_slice()) as u32;
        // SAFETY: the names and the value are zero-terminated and outlive
        // the call, and `bytes` is the value's length, its zero included.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        };
        if status == 0 { Ok(()) } else { Err(status) }
    }

    /// The number value `name` of `key`, if the key has one.
    pub fn read_number(key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let mut number = 0u32;
        let mut bytes = std::mem::size_of::<u32>() as u32;
        // SAFETY: the names are zero-terminated and outlive the call, and
        // `bytes` is the room `number` has, which is what a number takes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut number).cast(),
                &mut bytes,
            )
        };
        (status == 0).then_some(number)
    }

    /// Set the number value `name` of `key` to `number`. Like `write`, this
    /// makes a key that is not there.
    pub fn write_number(key: &str, name: &str, number: u32) -> Result<(), u32> {
        let (key, name) = (wide(key), wide(name));
        // SAFETY: the names are zero-terminated and outlive the call, and
        // the value is the four bytes of `number`.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_DWORD,
                (&raw const number).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if status == 0 { Ok(()) } else { Err(status) }
    }

    /// Remove `key` and everything under it.
    #[cfg(test)]
    pub fn remove(key: &str) {
        let key = wide(key);
        // SAFETY: the name is zero-terminated and outlives the call.
        unsafe { windows_sys::Win32::System::Registry::RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listed_folder_is_matched_as_windows_matches_paths() {
        let dir = Path::new("C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy");
        // As the installer writes it.
        assert!(same_folder(
            "C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy\\",
            dir
        ));
        assert!(same_folder("c:\\users\\me\\appdata\\local\\programs\\BUTTERCANDY", dir));
        assert!(same_folder("C:/Users/Me/AppData/Local/Programs/buttercandy/", dir));
        assert!(same_folder(
            "C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy\\",
            Path::new("\\\\?\\C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy")
        ));
        // A copy saved somewhere else is not the installed one.
        assert!(!same_folder(
            "C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy\\",
            Path::new("C:\\Users\\Me\\Downloads")
        ));
        assert!(!same_folder(
            "C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy-old",
            dir
        ));
        assert!(!same_folder("", Path::new("")));
    }

    #[test]
    fn the_first_two_numbers_of_a_version() {
        assert_eq!(leading_numbers("1.2.3"), Some((1, 2)));
        assert_eq!(leading_numbers("10.0.7-rc.1"), Some((10, 0)));
        assert_eq!(leading_numbers("2"), None);
        assert_eq!(leading_numbers("next"), None);
    }

    /// The installer, the script that tests it, and this file must name the
    /// same entry, or an update would correct nothing.
    #[test]
    fn the_installer_writes_the_entry_this_file_reads() {
        let id = KEY.rsplit('\\').next().unwrap().strip_suffix("_is1").unwrap();
        let installer = include_str!("../../packaging/windows/buttercandy.iss");
        // Inno Setup doubles an opening brace that is meant as itself.
        assert!(
            installer.contains(&format!("AppId={{{id}")),
            "buttercandy.iss has another AppId than {id}"
        );
        let test = include_str!("../../.github/scripts/windows_installer_test.ps1");
        assert!(
            test.contains(&format!("Uninstall\\{id}_is1")),
            "windows_installer_test.ps1 looks for another entry"
        );
        let manifests = include_str!("../../.github/scripts/winget_manifests.sh");
        assert!(
            manifests.contains(&format!("ProductCode: '{id}_is1'")),
            "winget_manifests.sh names another entry"
        );
    }

    /// Against the real registry, in a key of the test's own.
    #[cfg(windows)]
    #[test]
    fn an_update_corrects_the_installed_copy_and_no_other() {
        let key = format!("Software\\buttercandy-test-{}", std::process::id());
        let dir = Path::new("C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy");
        registry::remove(&key);
        assert_eq!(registry::read(&key, "InstallLocation"), None);

        // No entry: nothing is written, and no key is made.
        record_version_at(&key, dir, "1.2.4");
        assert_eq!(registry::read(&key, "DisplayVersion"), None);

        registry::write(
            &key,
            "InstallLocation",
            "C:\\Users\\Me\\AppData\\Local\\Programs\\buttercandy\\",
        )
        .unwrap();
        registry::write(&key, "DisplayVersion", "1.2.3").unwrap();
        registry::write_number(&key, "VersionMajor", 1).unwrap();
        registry::write_number(&key, "VersionMinor", 2).unwrap();
        // The entry is for another copy than the one updated.
        record_version_at(&key, Path::new("C:\\Users\\Me\\Downloads"), "2.5.0");
        assert_eq!(registry::read(&key, "DisplayVersion").as_deref(), Some("1.2.3"));
        assert_eq!(registry::read_number(&key, "VersionMajor"), Some(1));
        // It is for this one.
        record_version_at(&key, dir, "2.5.0");
        assert_eq!(registry::read(&key, "DisplayVersion").as_deref(), Some("2.5.0"));
        assert_eq!(registry::read_number(&key, "VersionMajor"), Some(2));
        assert_eq!(registry::read_number(&key, "VersionMinor"), Some(5));
        // A number the installer did not write is not added.
        assert_eq!(registry::read_number(&key, "MajorVersion"), None);
        // Text is not a number, nor a number text.
        assert_eq!(registry::read_number(&key, "DisplayVersion"), None);
        assert_eq!(registry::read(&key, "VersionMajor"), None);

        registry::remove(&key);
        assert_eq!(registry::read(&key, "InstallLocation"), None);
    }
}
