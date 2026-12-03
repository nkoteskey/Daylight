//! Duress wipe: a second passcode that empties the app.
//!
//! The source app has two passcodes. The normal one opens it. The duress
//! one — entered under compulsion — looks like it opened an empty app,
//! and in the same gesture shreds the offline queue and any drop-box
//! state. Neither passcode is stored; two salted BLAKE3 keyed hashes are.
//!
//! ## Comparison
//!
//! Both hashes are always computed and both compared, using
//! `subtle::ConstantTimeEq` over the 32-byte digests, so the time taken
//! does not depend on which (if either) matched or on where the first
//! differing byte is. `subtle` is chosen over a hand-rolled loop because
//! the compiler cannot optimise its barrier away; a naive `==` on slices
//! short-circuits.
//!
//! ## Honest limits
//!
//! **Pre-production seam 3** (crate docs): BLAKE3 is fast. Someone who
//! copies the hash file can brute-force a short PIN offline in seconds
//! and thereby learn which code is the duress one — the exact thing a
//! duress code must hide from a coercer. Until the hashes live behind
//! the OS secure element, or a memory-hard KDF replaces the keyed hash,
//! treat this as protection against a casual glance, not a forensic lab.
//! Also: a wipe that is not finished when the device is seized is a
//! partial wipe; the queue is small on purpose.

use std::path::Path;

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::dropbox::DropBox;
use crate::source::OfflineQueue;
use crate::{fsutil, random_bytes, IntakeError, Result};

/// Domain string mixed into every passcode hash.
const DOMAIN: &[u8] = b"daylight.duress.v1\0";

/// Current hash record version.
const HASHES_VERSION: u16 = 1;

/// The result of checking a passcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The normal passcode: open the app.
    Normal,
    /// The duress passcode: wipe, then open an empty app.
    Duress,
    /// Neither.
    Wrong,
}

/// Two salted keyed hashes. Store as JSON; contains no passcode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasscodeHashes {
    /// Record version.
    pub v: u16,
    /// 32-byte salt, hex. Used as the BLAKE3 key.
    pub salt: String,
    /// `blake3::keyed_hash(salt, DOMAIN ‖ normal)`, hex.
    pub normal: String,
    /// `blake3::keyed_hash(salt, DOMAIN ‖ duress)`, hex.
    pub duress: String,
}

fn hash_passcode(salt: &[u8; 32], passcode: &str) -> Zeroizing<[u8; 32]> {
    let mut input = Zeroizing::new(Vec::with_capacity(DOMAIN.len() + passcode.len()));
    input.extend_from_slice(DOMAIN);
    input.extend_from_slice(passcode.as_bytes());
    Zeroizing::new(*blake3::keyed_hash(salt, &input).as_bytes())
}

fn decode_32(hex_str: &str, what: &str) -> Result<[u8; 32]> {
    let v = hex::decode(hex_str).map_err(|e| IntakeError::Malformed(format!("{what}: {e}")))?;
    v.try_into()
        .map_err(|_| IntakeError::Malformed(format!("{what}: must be 32 bytes")))
}

impl PasscodeHashes {
    /// Hash a normal and a duress passcode under a fresh random salt.
    /// Refuses empty passcodes and refuses two equal passcodes (a duress
    /// code equal to the normal one would wipe on every unlock).
    pub fn new(normal: &str, duress: &str) -> Result<Self> {
        if normal.is_empty() || duress.is_empty() {
            return Err(IntakeError::Invalid("passcodes must not be empty".into()));
        }
        if bool::from(normal.as_bytes().ct_eq(duress.as_bytes())) {
            return Err(IntakeError::Invalid(
                "normal and duress passcodes must differ".into(),
            ));
        }
        let mut salt = [0u8; 32];
        random_bytes(&mut salt)?;
        let n = hash_passcode(&salt, normal);
        let d = hash_passcode(&salt, duress);
        Ok(Self {
            v: HASHES_VERSION,
            salt: hex::encode(salt),
            normal: hex::encode(*n),
            duress: hex::encode(*d),
        })
    }

    /// Classify a passcode. Constant time in the comparison; both hashes
    /// are always computed and compared.
    pub fn check(&self, passcode: &str) -> Result<Verdict> {
        if self.v != HASHES_VERSION {
            return Err(IntakeError::UnsupportedVersion {
                what: "passcode hashes",
                v: self.v,
            });
        }
        let salt = decode_32(&self.salt, "salt")?;
        let normal = decode_32(&self.normal, "normal hash")?;
        let duress = decode_32(&self.duress, "duress hash")?;
        let h = hash_passcode(&salt, passcode);
        let is_normal = h.ct_eq(&normal);
        let is_duress = h.ct_eq(&duress);
        // Duress wins if both somehow match (they cannot, given `new`).
        Ok(if bool::from(is_duress) {
            Verdict::Duress
        } else if bool::from(is_normal) {
            Verdict::Normal
        } else {
            Verdict::Wrong
        })
    }

    /// Persist as JSON at `path` (mode 0600).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fsutil::create_private_dir(parent)?;
        }
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| IntakeError::Malformed(format!("passcode hashes: {e}")))?;
        fsutil::write_private(path, &json)
    }

    /// Load from `path`. `Ok(None)` when absent.
    pub fn load(path: &Path) -> Result<Option<Self>> {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(IntakeError::Io {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
        let hashes: Self = serde_json::from_slice(&bytes)
            .map_err(|e| IntakeError::Malformed(format!("passcode hashes: {e}")))?;
        Ok(Some(hashes))
    }
}

/// What a wipe removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WipeReport {
    /// The offline queue was shredded.
    pub queue_wiped: bool,
    /// Slot tokens from a shredded drop-box state, if any (the reporter-
    /// side app may publish a `Revocation` naming them; the source app
    /// never has any).
    pub burned_slots: Vec<String>,
}

/// The duress gate: hashes plus the wipe.
#[derive(Debug, Clone)]
pub struct DuressWipe {
    hashes: PasscodeHashes,
}

impl DuressWipe {
    /// Wrap stored hashes.
    pub fn new(hashes: PasscodeHashes) -> Self {
        Self { hashes }
    }

    /// The hashes.
    pub fn hashes(&self) -> &PasscodeHashes {
        &self.hashes
    }

    /// Classify a passcode without acting on it.
    pub fn check(&self, passcode: &str) -> Result<Verdict> {
        self.hashes.check(passcode)
    }

    /// Shred the offline queue and, if given, the drop-box state
    /// directory. The caller must also drop any in-memory [`Sender`] or
    /// `Identity`; this function cannot reach them.
    ///
    /// [`Sender`]: crate::source::Sender
    pub fn wipe_all(queue: &OfflineQueue, dropbox_state_dir: Option<&Path>) -> Result<WipeReport> {
        queue.wipe()?;
        let burned_slots = match dropbox_state_dir {
            Some(dir) => DropBox::burn(dir)?,
            None => Vec::new(),
        };
        Ok(WipeReport {
            queue_wiped: true,
            burned_slots,
        })
    }

    /// Check a passcode and, on [`Verdict::Duress`], wipe. Returns the
    /// verdict and the wipe report (present only on duress). On
    /// [`Verdict::Wrong`] nothing is touched; the app decides whether
    /// repeated wrong attempts should also wipe.
    pub fn on_passcode(
        &self,
        passcode: &str,
        queue: &OfflineQueue,
        dropbox_state_dir: Option<&Path>,
    ) -> Result<(Verdict, Option<WipeReport>)> {
        let verdict = self.check(passcode)?;
        match verdict {
            Verdict::Duress => Ok((verdict, Some(Self::wipe_all(queue, dropbox_state_dir)?))),
            Verdict::Normal | Verdict::Wrong => Ok((verdict, None)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dropbox::DropBoxSet;
    use crate::envelope::{seal, Submission};
    use daylight_identity::keys::b64_decode;
    use daylight_identity::Identity;
    use daylight_protocol::{IdentityId, IdentityKind};

    fn queued_dirs() -> (tempfile::TempDir, OfflineQueue, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let queue = OfflineQueue::open(tmp.path().join("queue")).unwrap();
        let r = Identity::create("R", IdentityKind::Reporter, 1).unwrap();
        let s = Identity::create("", IdentityKind::Source, 1).unwrap();
        let kem = b64_decode(&r.document().record.kem_public_key, "kem").unwrap();
        let env = seal(
            &kem,
            r.id(),
            &Submission::text("x").to_plaintext().unwrap(),
            &s,
            2,
        )
        .unwrap();
        queue.enqueue(&env, &"ab".repeat(32)).unwrap();
        let box_dir = tmp.path().join("box");
        DropBoxSet {
            v: 1,
            reporter: IdentityId::from_bytes([2; 32]),
            created_at: 1,
            slots: vec![],
        }
        .save(&box_dir)
        .unwrap();
        (tmp, queue, box_dir)
    }

    #[test]
    fn verdicts_and_persistence() {
        let hashes = PasscodeHashes::new("123456", "654321").unwrap();
        assert_eq!(hashes.check("123456").unwrap(), Verdict::Normal);
        assert_eq!(hashes.check("654321").unwrap(), Verdict::Duress);
        assert_eq!(hashes.check("000000").unwrap(), Verdict::Wrong);
        assert_eq!(hashes.check("").unwrap(), Verdict::Wrong);
        // Nothing stored resembles the passcodes; a new salt gives new hashes.
        let json = serde_json::to_string(&hashes).unwrap();
        assert!(!json.contains("123456") && !json.contains("654321"));
        let again = PasscodeHashes::new("123456", "654321").unwrap();
        assert_ne!(again.normal, hashes.normal);

        assert!(PasscodeHashes::new("same", "same").is_err());
        assert!(PasscodeHashes::new("", "x").is_err());

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("auth").join("passcodes.json");
        assert!(PasscodeHashes::load(&path).unwrap().is_none());
        hashes.save(&path).unwrap();
        let loaded = PasscodeHashes::load(&path).unwrap().unwrap();
        assert_eq!(loaded, hashes);
        assert_eq!(loaded.check("654321").unwrap(), Verdict::Duress);
    }

    #[test]
    fn duress_passcode_wipes_normal_does_not() {
        let gate = DuressWipe::new(PasscodeHashes::new("open", "empty").unwrap());

        // Normal: everything stays.
        let (_tmp, queue, box_dir) = queued_dirs();
        let (verdict, report) = gate.on_passcode("open", &queue, Some(&box_dir)).unwrap();
        assert_eq!(verdict, Verdict::Normal);
        assert!(report.is_none());
        assert_eq!(queue.len().unwrap(), 1);
        assert!(box_dir.exists());

        // Wrong: everything stays.
        let (verdict, report) = gate.on_passcode("nope", &queue, Some(&box_dir)).unwrap();
        assert_eq!(verdict, Verdict::Wrong);
        assert!(report.is_none());
        assert_eq!(queue.len().unwrap(), 1);

        // Duress: queue and state shredded.
        let (verdict, report) = gate.on_passcode("empty", &queue, Some(&box_dir)).unwrap();
        assert_eq!(verdict, Verdict::Duress);
        let report = report.unwrap();
        assert!(report.queue_wiped);
        assert!(report.burned_slots.is_empty());
        assert!(!queue.dir().exists());
        assert!(!box_dir.exists());

        // Without a drop-box dir (the source app's case).
        let (_tmp, queue, _) = queued_dirs();
        let (verdict, report) = gate.on_passcode("empty", &queue, None).unwrap();
        assert_eq!(verdict, Verdict::Duress);
        assert!(report.unwrap().queue_wiped);
        assert!(!queue.dir().exists());
    }
}
