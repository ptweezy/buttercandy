//! The update feed: one signed manifest per release.
//!
//! Each release carries `update.json`, which names the release's version and,
//! for every build, where its download is, how long it is and its SHA-512.
//! Next to it is `update.json.sig`, an ML-DSA-87 signature (FIPS 204, with an
//! empty context) of those exact bytes. Nothing in the manifest is believed
//! until the signature checks out against the key built into the program, and
//! nothing it points to is installed unless its length and digest match.
//!
//! ML-DSA-87 and SHA-512 are what NSA's CNSA 2.0 suite approves for signing
//! software, and neither is known to fall to a quantum computer. The release
//! pipeline signs with OpenSSL, so OpenSSL 3.5 or later can check a release
//! by hand:
//!
//! ```text
//! openssl pkeyutl -verify -rawin -pubin -inkey packaging/update-signing.pub \
//!     -in update.json -sigfile update.json.sig
//! ```

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

use base64::Engine;
use fips204::ml_dsa_87::{self, PublicKey};
use fips204::traits::{SerDes, Verifier};
use serde::Deserialize;

/// The key the manifests are signed with, as a PEM public key file holds it
/// (comments before it are fine). A build can be given another with
/// `BUTTERCANDY_UPDATE_KEY` (the text of such a file), for testing a feed of
/// its own.
const KEY_FILE: &str = match option_env!("BUTTERCANDY_UPDATE_KEY") {
    Some(key) => key,
    None => include_str!("../../packaging/update-signing.pub"),
};

/// How an ML-DSA-87 public key starts in the DER of the X.509
/// SubjectPublicKeyInfo that OpenSSL writes: the outer sequence, the
/// algorithm (OID 2.16.840.1.101.3.4.3.19, no parameters), and the bit string
/// the key's bytes fill.
const SPKI_PREFIX: [u8; 22] = [
    0x30, 0x82, 0x0a, 0x32, 0x30, 0x0b, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13, 0x03, 0x82,
    0x0a, 0x21, 0x00,
];

/// No download is believed to be longer than this.
const MAX_DOWNLOAD: u64 = 512 << 20;

/// The key update manifests must be signed with, if this build has one.
pub fn public_key() -> Option<PublicKey> {
    parse_key(KEY_FILE)
}

/// The ML-DSA-87 key in the `PUBLIC KEY` block of a PEM file, if there is
/// one. Until a key is made, the file holds only comments.
fn parse_key(text: &str) -> Option<PublicKey> {
    let mut lines = text.lines().map(str::trim);
    lines.find(|l| *l == "-----BEGIN PUBLIC KEY-----")?;
    let mut b64 = String::new();
    for line in lines.by_ref() {
        if line == "-----END PUBLIC KEY-----" {
            let der = base64::engine::general_purpose::STANDARD.decode(&b64).ok()?;
            let key = der.strip_prefix(SPKI_PREFIX.as_slice())?;
            return PublicKey::try_from_bytes(key.try_into().ok()?).ok();
        }
        b64.push_str(line);
    }
    None
}

/// The name this build's download goes by in the manifest, or `None` for a
/// system no release is built for.
pub const fn asset_name() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("macos-universal")
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        Some("windows-amd64")
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        Some("windows-arm64")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-amd64")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("linux-arm64")
    } else {
        None
    }
}

/// A release version: `X.Y.Z`, or `X.Y.Z-something` for a build between
/// releases, which comes before `X.Y.Z` itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let (core, pre) = match s.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_string())),
            Some(_) => return None,
            None => (s, None),
        };
        let mut parts = core.split('.');
        let mut numbers = [0; 3];
        for n in &mut numbers {
            let part = parts.next()?;
            // Digits only: no signs, no spaces, no leading zeros.
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0'))
            {
                return None;
            }
            *n = part.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Self { numbers, pre })
    }

    /// The version of this program.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self {
            numbers: [0; 3],
            pre: Some("unknown".into()),
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.numbers;
        write!(f, "{a}.{b}.{c}")?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

/// One build's download.
#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha512: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct RawManifest {
    version: String,
    assets: BTreeMap<String, Asset>,
}

/// A release, as its signed manifest describes it.
#[derive(Clone, Debug)]
pub struct Manifest {
    pub version: Version,
    pub assets: BTreeMap<String, Asset>,
}

impl Manifest {
    /// The manifest in `json`, once `signature` shows that `key` signed
    /// exactly these bytes.
    pub fn verify(json: &[u8], signature: &[u8], key: &PublicKey) -> Result<Self, String> {
        let signature: &[u8; ml_dsa_87::SIG_LEN] = signature.try_into().map_err(|_| {
            format!(
                "the manifest's signature is {} bytes long, not {}",
                signature.len(),
                ml_dsa_87::SIG_LEN
            )
        })?;
        if !key.verify(json, signature, b"") {
            return Err("the manifest's signature does not check out".into());
        }
        let raw: RawManifest = serde_json::from_slice(json).map_err(|e| format!("unreadable manifest: {e}"))?;
        let version = Version::parse(&raw.version).ok_or(format!("'{}' is not a version", raw.version))?;
        for (name, asset) in &raw.assets {
            let hex = asset.sha512.len() == 128 && asset.sha512.bytes().all(|b| b.is_ascii_hexdigit());
            if !hex || asset.size == 0 || asset.size > MAX_DOWNLOAD {
                return Err(format!("the manifest's entry for {name} is malformed"));
            }
        }
        Ok(Self {
            version,
            assets: raw.assets,
        })
    }

    /// This build's download, if the release has one.
    pub fn asset(&self) -> Option<&Asset> {
        self.assets.get(asset_name()?)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // A throwaway key pair made with OpenSSL for these tests
    // (`openssl genpkey -algorithm ML-DSA-87`), and its signatures of the
    // manifest: one by OpenSSL 4.1, one by OpenSSL 3.5, the version on the
    // runner the release pipeline signs on.
    pub const TEST_KEY: &str = include_str!("testdata/test-key.pub");
    const OTHER_KEY: &str = include_str!("testdata/other-key.pub");
    pub const MANIFEST: &str = include_str!("testdata/manifest.json");
    pub const MANIFEST_SIG: &[u8] = include_bytes!("testdata/manifest.json.sig");
    const MANIFEST_SIG_35: &[u8] = include_bytes!("testdata/manifest.json.openssl35.sig");

    /// The test manifest, read as a check with the test key reads it.
    pub fn manifest() -> Manifest {
        Manifest::verify(MANIFEST.as_bytes(), MANIFEST_SIG, &parse_key(TEST_KEY).unwrap()).unwrap()
    }

    #[test]
    fn versions_compare_as_releases_do() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("0.10.0") > v("0.9.0"));
        assert!(v("1.0.0") > v("0.99.99"));
        // A build between releases comes before the release it leads to.
        assert!(v("0.2.1-dev") < v("0.2.1"));
        assert!(v("0.2.1-dev") > v("0.2.0"));
        assert_eq!(v("1.2.3"), v("1.2.3"));
        assert_eq!(v("1.2.3-dev").to_string(), "1.2.3-dev");
        for bad in [
            "", "1", "1.2", "1.2.3.4", "v1.2.3", "1.2.x", "01.2.3", "1.2.3-", " 1.2.3", "1.-2.3",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_key_is_found_among_comments() {
        assert!(parse_key(TEST_KEY).is_some());
        let commented = format!("# How this key was made\n#   openssl ...\n\n{TEST_KEY}\n");
        assert!(parse_key(&commented).is_some());
        // Until a key is made, the file holds only comments.
        assert!(parse_key("# no key yet\n").is_none());
        assert!(parse_key("").is_none());
        // A key cut short, or one of another kind, is no key.
        assert!(parse_key(&TEST_KEY[..TEST_KEY.len() / 2]).is_none());
        let missing_line: String = TEST_KEY
            .lines()
            .enumerate()
            .filter(|(i, _)| *i != 5)
            .map(|(_, l)| format!("{l}\n"))
            .collect();
        assert!(parse_key(&missing_line).is_none());
        let ed25519 = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=\n-----END PUBLIC KEY-----\n";
        assert!(parse_key(ed25519).is_none());
    }

    #[test]
    fn the_committed_key_is_readable() {
        // Once packaging/update-signing.pub holds a key, a release build must
        // be able to read it, or it would never update.
        let file = include_str!("../../packaging/update-signing.pub");
        if file.contains("-----BEGIN PUBLIC KEY-----") {
            assert!(
                parse_key(file).is_some(),
                "packaging/update-signing.pub holds a key this build cannot read"
            );
        }
    }

    #[test]
    fn a_signed_manifest_is_read() {
        let key = parse_key(TEST_KEY).unwrap();
        for sig in [MANIFEST_SIG, MANIFEST_SIG_35] {
            let m = Manifest::verify(MANIFEST.as_bytes(), sig, &key).unwrap();
            assert_eq!(m.version, Version::parse("0.3.0").unwrap());
            let asset = &m.assets["linux-amd64"];
            assert_eq!(asset.size, 4);
            assert!(asset.url.ends_with("/buttercandy-linux-amd64.tar.gz"));
            assert!(asset.sha512.starts_with("ee26b0dd4af7e749"));
        }
    }

    #[test]
    fn a_changed_manifest_is_refused() {
        let key = parse_key(TEST_KEY).unwrap();
        let changed = MANIFEST.replace("0.3.0\"", "9.9.9\"");
        assert!(Manifest::verify(changed.as_bytes(), MANIFEST_SIG, &key).is_err());
        let one_byte = MANIFEST.replace("\"size\": 4", "\"size\": 5");
        assert!(Manifest::verify(one_byte.as_bytes(), MANIFEST_SIG, &key).is_err());
        // Any bit of the signature, changed.
        for i in [0, 1000, ml_dsa_87::SIG_LEN - 1] {
            let mut sig = MANIFEST_SIG.to_vec();
            sig[i] ^= 0x10;
            assert!(Manifest::verify(MANIFEST.as_bytes(), &sig, &key).is_err(), "byte {i}");
        }
        // Cut short, or with more after it.
        assert!(Manifest::verify(MANIFEST.as_bytes(), &MANIFEST_SIG[..100], &key).is_err());
        assert!(Manifest::verify(MANIFEST.as_bytes(), &[MANIFEST_SIG, b"\n"].concat(), &key).is_err());
        assert!(Manifest::verify(MANIFEST.as_bytes(), b"", &key).is_err());
    }

    #[test]
    fn another_key_is_refused() {
        // A well-formed key that did not sign the manifest.
        let other = parse_key(OTHER_KEY).unwrap();
        assert!(Manifest::verify(MANIFEST.as_bytes(), MANIFEST_SIG, &other).is_err());
    }
}
