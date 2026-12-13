//! Keeping buttercandy up to date, without the user having to think about it.
//!
//! Every few hours a release build asks whether a newer release is out. What
//! it does about one depends on who looks after the copy it runs from:
//!
//! - **The copy is its own** (a release download, run where it was saved or
//!   unpacked, or put in place by the Windows installer, or put in
//!   Applications by the Homebrew cask, whose `brew upgrade` goes by the
//!   version in the app and so never undoes this): it fetches the new
//!   release, checks it, and puts it in place of itself. The next launch
//!   runs it, and the interface says so. On Windows it also corrects the
//!   version Installed apps shows for an installed copy (`listing.rs`),
//!   which is what winget goes by.
//! - **A package manager installed it** (Scoop, a Linux distribution, Nix, a
//!   Homebrew formula, or winget where it keeps the bare exe itself and not
//!   what the installer left): it says the command that updates it, once per
//!   release, and leaves the rest to the package manager.
//! - **It cannot replace itself** (a folder only an administrator may write
//!   to, or the app run straight from the disk image): it says where to get
//!   the new release.
//!
//! What a release consists of comes from its `update.json`, signed with
//! ML-DSA-87; see `feed.rs`. Only builds from the release pipeline update
//! themselves (it builds them with `BUTTERCANDY_SELF_UPDATE` set): a build
//! from source is never replaced by someone else's. The check is a request to
//! github.com that carries nothing but the version and the system. The
//! settings can turn the checks off, and can ask for one at once.

mod archive;
mod feed;
mod install;
#[cfg(any(windows, test))]
mod listing;

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha512};

pub use feed::Version;
use feed::{Asset, Manifest};
use install::{Failure, Place, Staging};

/// Set for the builds the release pipeline makes, and only for them.
const SELF_UPDATE: bool = option_env!("BUTTERCANDY_SELF_UPDATE").is_some();

/// Where the newest release's files are: GitHub sends `latest/download/<name>`
/// on to the newest release's file of that name. `BUTTERCANDY_UPDATE_FEED`
/// points somewhere else, for testing; whatever is there must still be signed.
const FEED: &str = "https://github.com/ptweezy/buttercandy/releases/latest/download";

/// The first check waits for the app to settle in, and then the checks come
/// this far apart, across launches as well as within one.
const FIRST_CHECK: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_secs(4 * 3600);
/// After a check that failed (no network, say), the next is sooner.
const RETRY_AFTER: Duration = Duration::from_secs(3600);

/// What the updater has to tell the interface.
#[derive(Debug)]
pub enum Event {
    /// This release has been put in place of the running one, and starts
    /// the next time buttercandy does.
    Installed { version: String },
    /// This release is out, and this run is not installing it: how it can
    /// be had.
    Available { version: String, how: &'static str },
    /// A check the user asked for found nothing newer.
    UpToDate,
    /// A check the user asked for could not be made: no network, say.
    Failed,
}

/// Whether this build updates itself: one from the release pipeline, with a
/// key to check releases by, for a system releases are made for.
pub fn supported() -> bool {
    SELF_UPDATE && feed::public_key().is_some() && feed::asset_name().is_some()
}

/// The background checks, while the app runs. Dropping it ends them.
pub struct Updater {
    enabled: Arc<AtomicBool>,
    wake: mpsc::Sender<Wake>,
}

/// Why the updater is woken before a check is due.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wake {
    /// The checks were turned on: check at once.
    TurnedOn,
    /// The user asked: check even with the checks turned off, and answer
    /// whatever comes of it.
    Asked,
}

impl Updater {
    /// Turn the checks on or off. Turning them on checks at once.
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if on {
            let _ = self.wake.send(Wake::TurnedOn);
        }
    }

    /// Check at once, because the user asked: even with the checks turned
    /// off, and with an answer whatever comes of it ([`Event::UpToDate`] and
    /// [`Event::Failed`] included). False if the updater has stopped, so no
    /// answer will come.
    pub fn check_now(&self) -> bool {
        self.wake.send(Wake::Asked).is_ok()
    }
}

/// Start checking in the background, if this build updates itself.
/// `notify` hears what comes of it, on the updater's own thread.
pub fn start(enabled: bool, notify: impl Fn(Event) + Send + 'static) -> Option<Updater> {
    if !supported() {
        log::info!("this build does not update itself");
        return None;
    }
    let flag = Arc::new(AtomicBool::new(enabled));
    let (wake, woken) = mpsc::channel();
    let on = flag.clone();
    let spawned = std::thread::Builder::new()
        .name("updater".into())
        .spawn(move || background(&on, &woken, &notify));
    match spawned {
        Ok(_) => Some(Updater { enabled: flag, wake }),
        Err(e) => {
            log::warn!("could not start the updater: {e}");
            None
        }
    }
}

fn background(enabled: &AtomicBool, woken: &mpsc::Receiver<Wake>, notify: &dyn Fn(Event)) {
    let mut session = Session::new();
    let mut due = Instant::now() + FIRST_CHECK;
    loop {
        let (forced, asked) = match woken.recv_timeout(due.saturating_duration_since(Instant::now())) {
            // Wakes that came together take one check, which answers the
            // user if any of them was theirs.
            Ok(wake) => {
                let mut asked = wake == Wake::Asked;
                for wake in woken.try_iter() {
                    asked |= wake == Wake::Asked;
                }
                (true, asked)
            }
            Err(RecvTimeoutError::Timeout) => (false, false),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if !asked && !enabled.load(Ordering::Relaxed) {
            due = Instant::now() + CHECK_EVERY;
            continue;
        }
        // Another run (or an earlier one) may have checked lately.
        if !forced && let Some(age) = since_last_check().filter(|age| *age < CHECK_EVERY) {
            due = Instant::now() + (CHECK_EVERY - age);
            continue;
        }
        due = match session.check(asked) {
            Ok(event) => {
                record_check();
                if let Some(event) = event {
                    log::info!("{event:?}");
                    notify(event);
                }
                Instant::now() + CHECK_EVERY
            }
            Err(e) => {
                log::warn!("update check failed: {e}");
                if asked {
                    notify(Event::Failed);
                }
                Instant::now() + RETRY_AFTER
            }
        };
    }
}

/// `--update`: check now, and install what there is, saying what happens.
pub fn run_now() -> Result<(), String> {
    if !SELF_UPDATE {
        return Err("this build does not update itself: it was not made by the release pipeline".into());
    }
    if feed::public_key().is_none() {
        return Err("this build has no key to check releases with".into());
    }
    let Some(asset) = feed::asset_name() else {
        return Err("no releases are made for this system".into());
    };
    let mut session = Session::new();
    println!("buttercandy {} ({asset}), checking {}", Version::current(), feed_url());
    match &session.place {
        Place::Own(path) => println!("  updates {}", path.display()),
        Place::Managed(how) => println!("  installed by a package manager: {how}"),
        Place::Stuck(how) => println!("  cannot update itself here: {how}"),
    }
    let event = session.check(true)?;
    record_check();
    match event {
        Some(Event::Installed { version }) => println!("installed {version}: it starts the next time buttercandy does"),
        Some(Event::Available { version, how }) => println!("{version} is out: {how}"),
        // Asked, the check always answers, and a failure is an error.
        _ => println!("up to date"),
    }
    Ok(())
}

fn feed_url() -> String {
    std::env::var("BUTTERCANDY_UPDATE_FEED")
        .map(|f| f.trim_end_matches('/').to_string())
        .unwrap_or_else(|_| FEED.into())
}

/// A URL the updater may fetch: secure, or on this computer, for testing.
fn allowed_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")
}

/// What one run of the app knows about updating itself.
struct Session {
    place: Place,
    agent: ureq::Agent,
    /// What this run has already put in place.
    installed: Option<Version>,
    /// The release this run last told the user about.
    told: Option<Version>,
}

impl Session {
    fn new() -> Self {
        let place = install::locate();
        if let Place::Own(target) = &place
            && let Ok(Some(_lock)) = lock()
        {
            install::clean_up(target);
        }
        Self {
            place,
            agent: agent(),
            installed: None,
            told: None,
        }
    }

    /// Look for a newer release, and install it or say how to. A check the
    /// user `asked` for always has an answer, even one they have had before.
    fn check(&mut self, asked: bool) -> Result<Option<Event>, String> {
        let key = feed::public_key().ok_or("this build has no key to check releases with")?;
        let feed = feed_url();
        if !allowed_url(&feed) {
            return Err(format!("{feed} is not a secure address"));
        }
        let json = self.fetch(&format!("{feed}/update.json"), 64 << 10)?;
        let signature = self.fetch(&format!("{feed}/update.json.sig"), 8 << 10)?;
        let manifest = Manifest::verify(&json, &signature, &key)?;

        let have = self.installed.clone().unwrap_or_else(Version::current);
        if manifest.version <= have {
            return Ok(self.nothing_new(asked));
        }
        let Some(asset) = manifest.asset() else {
            log::info!("{} has no build for this system", manifest.version);
            return Ok(self.nothing_new(asked));
        };
        if !allowed_url(&asset.url) {
            return Err(format!("{} is not a secure address", asset.url));
        }
        let target = match &self.place {
            Place::Own(target) => target.clone(),
            Place::Managed(how) | Place::Stuck(how) => return Ok(self.tell(&manifest, how, asked)),
        };
        // One run installs at a time; another that is at it already will
        // put the same release in place.
        let Some(_lock) = lock().map_err(|e| format!("could not take the update lock: {e}"))? else {
            return Ok(asked.then(|| Event::Available {
                version: manifest.version.to_string(),
                how: "another buttercandy is installing it",
            }));
        };
        match self.install(asset, &target, &manifest.version) {
            Ok(()) => {
                self.installed = Some(manifest.version.clone());
                Ok(Some(Event::Installed {
                    version: manifest.version.to_string(),
                }))
            }
            Err(Failure::Stuck(how)) => {
                self.place = Place::Stuck(how);
                Ok(self.tell(&manifest, how, asked))
            }
            Err(Failure::Error(e)) => Err(e),
        }
    }

    /// What a check that found nothing to install says: nothing, unless the
    /// user asked, who hears that this copy is up to date, or that what this
    /// run has put in place starts next time.
    fn nothing_new(&self, asked: bool) -> Option<Event> {
        asked.then(|| match &self.installed {
            Some(version) => Event::Installed {
                version: version.to_string(),
            },
            None => Event::UpToDate,
        })
    }

    /// Tell the user about a release: once, unless they ask.
    fn tell(&mut self, manifest: &Manifest, how: &'static str, asked: bool) -> Option<Event> {
        if !asked && self.told.as_ref() == Some(&manifest.version) {
            return None;
        }
        self.told = Some(manifest.version.clone());
        Some(Event::Available {
            version: manifest.version.to_string(),
            how,
        })
    }

    fn install(&self, asset: &Asset, target: &Path, version: &Version) -> Result<(), Failure> {
        let staging = Staging::new(target)?;
        let name = asset.url.rsplit('/').next().unwrap_or("download");
        let file = staging.dir().join(name);
        log::info!("downloading {version} from {}", asset.url);
        self.download(asset, &file)?;
        staging.install(&file, version)?;
        log::info!("installed {version} at {}", target.display());
        Ok(())
    }

    /// A small file, whole.
    fn fetch(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut response = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .call()
            .map_err(|e| format!("{url}: {e}"))?;
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| format!("{url}: {e}"))
    }

    /// Download `asset` to `file`, and fail unless its length and digest
    /// are the ones the manifest promised.
    fn download(&self, asset: &Asset, file: &Path) -> Result<(), String> {
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", asset.url);
        let mut response = self.agent.get(&asset.url).call().map_err(|e| fail(&e))?;
        let mut body = response.body_mut().with_config().limit(asset.size).reader();
        let mut out = File::create(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut digest = Sha512::new();
        let mut buf = vec![0; 1 << 16];
        let mut total = 0u64;
        loop {
            let n = body.read(&mut buf).map_err(|e| fail(&e))?;
            if n == 0 {
                break;
            }
            digest.update(&buf[..n]);
            out.write_all(&buf[..n])
                .map_err(|e| format!("{}: {e}", file.display()))?;
            total += n as u64;
        }
        out.sync_all().map_err(|e| format!("{}: {e}", file.display()))?;
        let sha512: String = digest.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if total != asset.size || !sha512.eq_ignore_ascii_case(&asset.sha512) {
            return Err(format!(
                "{}: got {total} bytes with SHA-512 {sha512}, expected {} bytes with {}",
                asset.url, asset.size, asset.sha512
            ));
        }
        Ok(())
    }
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    #[cfg(any(windows, target_os = "macos"))]
    let provider = TlsProvider::NativeTls;
    #[cfg(not(any(windows, target_os = "macos")))]
    let provider = TlsProvider::Rustls;
    let tls = TlsConfig::builder()
        .provider(provider)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        // Never follow a redirect off HTTPS, except when testing locally.
        .https_only(feed_url().starts_with("https://"))
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(30 * 60)))
        .user_agent(format!(
            "buttercandy/{} ({}; {})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
        .build()
        .into()
}

/// Where the updater keeps the time of the last check, and its lock.
fn state_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("buttercandy")
}

/// How long ago the last check was, by any run.
fn since_last_check() -> Option<Duration> {
    let text = std::fs::read_to_string(state_dir().join("last-update-check")).ok()?;
    let then = UNIX_EPOCH + Duration::from_secs(text.trim().parse().ok()?);
    // A time in the future (the clock went back) counts as long ago.
    SystemTime::now().duration_since(then).ok()
}

fn record_check() {
    let dir = state_dir();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = std::fs::write(dir.join("last-update-check"), now.to_string()) {
        log::debug!("could not record the update check: {e}");
    }
}

/// The lock that keeps two runs from installing at once, or `None` while
/// another run holds it. It is released when the file is dropped, or when
/// the process ends however it ends.
fn lock() -> std::io::Result<Option<File>> {
    let dir = state_dir();
    std::fs::create_dir_all(&dir)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("update.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fresh, empty directory for one test.
    pub fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("buttercandy-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_check_the_user_asked_for_always_answers() {
        let manifest = feed::tests::manifest();
        let how = install::DOWNLOAD;
        let mut session = Session {
            place: Place::Stuck(how),
            agent: agent(),
            installed: None,
            told: None,
        };
        // Nothing newer: only the user hears so, when they ask.
        assert!(session.nothing_new(false).is_none());
        assert!(matches!(session.nothing_new(true), Some(Event::UpToDate)));
        // A release this copy cannot install is told of once by the
        // background checks, and again whenever the user asks.
        assert!(matches!(
            session.tell(&manifest, how, false),
            Some(Event::Available { .. })
        ));
        assert!(session.tell(&manifest, how, false).is_none());
        assert!(matches!(
            session.tell(&manifest, how, true),
            Some(Event::Available { version, .. }) if version == "0.3.0"
        ));
        // Once this run has put a release in place, that is the answer.
        session.installed = Some(manifest.version.clone());
        assert!(matches!(
            session.nothing_new(true),
            Some(Event::Installed { version }) if version == "0.3.0"
        ));
    }

    #[test]
    fn only_secure_or_local_addresses() {
        assert!(allowed_url(
            "https://github.com/ptweezy/buttercandy/releases/latest/download"
        ));
        assert!(allowed_url("http://127.0.0.1:8000/feed"));
        assert!(!allowed_url("http://github.com/ptweezy/buttercandy"));
        assert!(!allowed_url("http://127.0.0.1.example.com/"));
        assert!(!allowed_url("file:///etc/passwd"));
    }
}
