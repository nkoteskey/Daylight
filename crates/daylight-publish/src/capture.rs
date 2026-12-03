//! Capture evidence beyond C2PA: reference/derivative pairs, the Apple
//! Reference Image tier with read-time revocation, and optional per-asset
//! attestations (`docs/DAYLIGHT_NORTH_STAR.md` §A1–§A5, §A7; ADR-0018).
//!
//! ## Apple Reference Image
//!
//! Apple has not documented the credential format or published its
//! roots. [`AppleReferenceVerifier`] is the single pluggable verifier
//! §A5 calls for: the native iOS/macOS 27 adapter plugs in on Apple
//! platforms, and an off-Apple implementation plugs in if Apple
//! publishes its certificates and revocation data. Until then the
//! default, [`UnavailableAppleVerifier`], reports every credential as
//! "verify on an Apple device" and the item scores at its next tier.
//! There is no Daylight-run verification server, by rule.
//!
//! ## Revocation, privately
//!
//! Readers never ask anyone whether one image is revoked. A
//! [`RevocationCache`] holds the whole Apple-signed list, fetched by any
//! node and relayed over the mesh; the platform verifier checks Apple's
//! signature, so relays cannot tamper with it. It is refreshed at most
//! every [`REVOCATION_REFRESH_MS`]; past that, results are shown "as of"
//! the list's fetch time and never as fresh. The list lives in memory.

use std::collections::BTreeMap;

use async_trait::async_trait;
use daylight_protocol::{
    reference_commitment, AgentId, ContentHash, CredentialWithholdReason, IdentityId, MediaItem,
    Publication, ReferenceHalf, Transform, UnixMillis, WithholdReason, WitnessReceipt,
};

/// How often the revocation list is refreshed while online (§A3,
/// owner, 2026-09-26): six hours.
pub const REVOCATION_REFRESH_MS: u64 = 6 * 60 * 60 * 1000;

// ---------------------------------------------------------------------------
// Publish inputs
// ---------------------------------------------------------------------------

/// The reference image behind a media item, and what to do with it.
#[derive(Debug, Clone)]
pub struct ReferenceInput {
    /// Reference bytes, exactly as produced under the capture
    /// credential.
    pub bytes: Vec<u8>,
    /// MIME type.
    pub mime: String,
    /// How the derivative was made from it.
    pub transforms: Vec<Transform>,
    /// Publish, withhold or reveal.
    pub disposition: ReferenceDisposition,
}

/// What happens to the reference half.
#[derive(Debug, Clone)]
pub enum ReferenceDisposition {
    /// Store it permanently. `confirmed_safe` is the reporter's separate,
    /// explicit confirmation that the reference is safe to publish
    /// forever (§A2 source-safety gate); publishing refuses without it.
    Publish {
        /// The separate confirmation.
        confirmed_safe: bool,
    },
    /// Withhold it, publicly, with a salted commitment. Only for an item
    /// not in the previous version (§A7.2).
    Withhold {
        /// Why.
        reason: WithholdReason,
        /// 32 random bytes the reporter keeps to reveal later.
        salt: [u8; 32],
    },
    /// Reveal a reference the previous version withheld. The bytes must
    /// open that version's commitment with this salt.
    Reveal {
        /// The salt kept at withholding.
        salt: [u8; 32],
    },
}

/// An Apple Reference Image credential supplied at publish.
#[derive(Debug, Clone)]
pub enum CredentialInput {
    /// Publish the credential bytes. Withheld automatically, with reason
    /// `source_safety`, when the reference half is withheld.
    Present(Vec<u8>),
    /// Disclose that a credential exists and is withheld.
    Withheld(CredentialWithholdReason),
}

/// A request to sign a per-asset attestation (§A4). Off unless asked.
#[derive(Debug, Clone, Default)]
pub struct AttestInput {
    /// Link the capturing device, by its enrolled x0xd agent id. The
    /// supplier's choice; absent means not linked.
    pub device: Option<AgentId>,
}

// ---------------------------------------------------------------------------
// Apple verifier seam
// ---------------------------------------------------------------------------

/// What a platform verifier established about one credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppleCredentialCheck {
    /// The credential verifies against the reference bytes. `id` is the
    /// credential's identifier as it appears on the revocation list.
    Verified {
        /// Revocation-list key.
        id: String,
    },
    /// The credential does not verify.
    Failed,
    /// This platform cannot verify Apple credentials.
    Unavailable,
}

/// Apple's revocation list, after the platform verifier checked Apple's
/// signature over it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevocationList {
    /// When Apple signed the list.
    pub signed_at: UnixMillis,
    /// Revoked credential ids and when each was revoked.
    pub revoked: BTreeMap<String, UnixMillis>,
}

/// The pluggable Apple Reference Image verifier (§A5).
#[async_trait]
pub trait AppleReferenceVerifier: Send + Sync {
    /// Where checks run, shown to readers (`"iOS"`, `"macOS"`, `"web"`).
    fn platform(&self) -> &str;

    /// Verify `credential` against the reference bytes.
    async fn verify(&self, reference: &[u8], credential: &[u8]) -> AppleCredentialCheck;

    /// Check Apple's signature over a relayed revocation list and parse
    /// it. `None` when it does not verify or cannot be read here.
    async fn open_revocation_list(&self, bytes: &[u8]) -> Option<RevocationList>;
}

/// The default: no Apple verification on this platform.
///
/// // SEAM: every platform, for now (`docs/ARCHITECTURE.md` §7 row S-38).
#[derive(Debug, Clone)]
pub struct UnavailableAppleVerifier {
    platform: String,
}

impl UnavailableAppleVerifier {
    /// For a named platform (`std::env::consts::OS` is a fine default).
    pub fn new(platform: impl Into<String>) -> Self {
        Self {
            platform: platform.into(),
        }
    }
}

impl Default for UnavailableAppleVerifier {
    fn default() -> Self {
        Self::new(std::env::consts::OS)
    }
}

#[async_trait]
impl AppleReferenceVerifier for UnavailableAppleVerifier {
    fn platform(&self) -> &str {
        &self.platform
    }

    async fn verify(&self, _reference: &[u8], _credential: &[u8]) -> AppleCredentialCheck {
        AppleCredentialCheck::Unavailable
    }

    async fn open_revocation_list(&self, _bytes: &[u8]) -> Option<RevocationList> {
        None
    }
}

/// Freshness of the revocation list held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevocationFreshness {
    /// No list held yet.
    None,
    /// Fetched within [`REVOCATION_REFRESH_MS`].
    Fresh {
        /// Fetch time.
        fetched_at: UnixMillis,
    },
    /// Older than the refresh interval: results are "as of" this time.
    Stale {
        /// Fetch time.
        fetched_at: UnixMillis,
    },
}

/// The whole revocation list, held in memory.
///
/// // SEAM: nothing fetches or relays the list yet (row S-39).
#[derive(Debug, Clone, Default)]
pub struct RevocationCache {
    list: Option<RevocationList>,
    fetched_at: Option<UnixMillis>,
}

impl RevocationCache {
    /// Empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the list with relayed bytes the platform verifier opens.
    /// An older list than the one held is ignored (a relay cannot roll
    /// back a revocation). Returns whether the list was accepted.
    pub async fn load<V: AppleReferenceVerifier + ?Sized>(
        &mut self,
        verifier: &V,
        bytes: &[u8],
        now: UnixMillis,
    ) -> bool {
        let Some(list) = verifier.open_revocation_list(bytes).await else {
            return false;
        };
        if self
            .list
            .as_ref()
            .is_some_and(|held| held.signed_at > list.signed_at)
        {
            return false;
        }
        self.list = Some(list);
        self.fetched_at = Some(now);
        true
    }

    /// Install an already-opened list (tests, platform adapters).
    pub fn install(&mut self, list: RevocationList, now: UnixMillis) {
        self.list = Some(list);
        self.fetched_at = Some(now);
    }

    /// How fresh the held list is at `now`.
    pub fn freshness(&self, now: UnixMillis) -> RevocationFreshness {
        match self.fetched_at {
            None => RevocationFreshness::None,
            Some(t) if now.saturating_sub(t) <= REVOCATION_REFRESH_MS => {
                RevocationFreshness::Fresh { fetched_at: t }
            }
            Some(t) => RevocationFreshness::Stale { fetched_at: t },
        }
    }

    /// Whether a refresh is due at `now`.
    pub fn refresh_due(&self, now: UnixMillis) -> bool {
        !matches!(self.freshness(now), RevocationFreshness::Fresh { .. })
    }

    /// When `id` was revoked, per the held list.
    pub fn revoked_at(&self, id: &str) -> Option<UnixMillis> {
        self.list.as_ref()?.revoked.get(id).copied()
    }
}

// ---------------------------------------------------------------------------
// History evidence
// ---------------------------------------------------------------------------

/// Records a verifier needs beyond one chain: sibling versions and
/// witness receipts. [`crate::index::RecordIndex`] implements it.
pub trait ChainEvidence: Send + Sync {
    /// Held publications naming `hash` as `edit.previous`, with authors.
    fn successors(&self, hash: &ContentHash) -> Vec<(ContentHash, IdentityId)>;
    /// Held witness receipts for `hash`.
    fn witnesses(&self, hash: &ContentHash) -> Vec<WitnessReceipt>;
}

/// The earliest sighting of a version by a witness outside its byline.
pub fn earliest_independent_sighting(
    p: &Publication,
    receipts: &[WitnessReceipt],
) -> Option<UnixMillis> {
    receipts
        .iter()
        .filter(|w| !p.byline.contains(&w.witness))
        .map(|w| w.first_seen_at)
        .min()
}

/// The version's claimed time precedes its earliest independent
/// sighting by more than the tolerance (§A7.4).
pub fn claimed_time_conflict(p: &Publication, receipts: &[WitnessReceipt]) -> bool {
    earliest_independent_sighting(p, receipts).is_some_and(|seen| {
        p.published_at
            .saturating_add(daylight_score::constants::CLAIMED_TIME_TOLERANCE_MS)
            < seen
    })
}

// ---------------------------------------------------------------------------
// Reference-pair rules across versions (§A7.1–2)
// ---------------------------------------------------------------------------

/// Where `next` breaks the pair rules relative to `prev`, for every media
/// item present (by derivative hash) in both. Revealed halves are checked
/// for shape here; that the bytes open the commitment needs the bytes,
/// see [`reveal_opens`].
///
/// Allowed per item: no pair → published pair (adding a reference);
/// published → the same published reference; withheld → the same
/// commitment, or revealed; revealed → the same revealed reference.
/// Everything else (a published reference withheld or dropped, a
/// commitment changed, a reveal un-revealed) is a violation. A media
/// item new in `next` may be withheld: that is its first publish.
pub fn reference_violations(prev: &Publication, next: &Publication) -> Vec<String> {
    let mut out = Vec::new();
    for n in &next.media {
        let Some(p) = prev.media.iter().find(|m| m.content.hash == n.content.hash) else {
            continue;
        };
        if let Some(why) = transition_violation(p, n) {
            out.push(format!("media {}: {why}", &n.content.hash.to_hex()[..16]));
        }
    }
    out
}

fn transition_violation(prev: &MediaItem, next: &MediaItem) -> Option<&'static str> {
    use ReferenceHalf::*;
    let (p, n) = (
        prev.reference.as_ref().map(|r| &r.reference),
        next.reference.as_ref().map(|r| &r.reference),
    );
    match (p, n) {
        (None, None) | (None, Some(Published { .. })) => None,
        (None, Some(_)) => Some("a reference can only be withheld at first publish"),
        (Some(_), None) => Some("an edit cannot remove a reference pair"),
        (Some(Published { content: a, .. }), Some(Published { content: b, .. })) if a == b => None,
        (Some(Published { .. }), Some(_)) => {
            Some("a published reference cannot be withheld or replaced")
        }
        (Some(Withheld { commitment: a, .. }), Some(Withheld { commitment: b, .. })) if a == b => {
            None
        }
        (Some(Withheld { .. }), Some(Revealed { salt, .. })) if is_hex32(salt) => None,
        (Some(Withheld { .. }), _) => {
            Some("a withheld reference can only stay withheld or be revealed")
        }
        (Some(Revealed { content: a, .. }), Some(Revealed { content: b, .. })) if a == b => None,
        (Some(Revealed { .. }), _) => {
            Some("a revealed reference cannot be un-revealed or replaced")
        }
    }
}

fn is_hex32(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The commitment `withheld` made, opened by `salt_hex` over `bytes`.
pub fn reveal_opens(commitment: &str, salt_hex: &str, bytes: &[u8]) -> bool {
    let Ok(salt) = hex::decode(salt_hex) else {
        return false;
    };
    let Ok(salt): Result<[u8; 32], _> = salt.try_into() else {
        return false;
    };
    reference_commitment(&salt, bytes) == commitment
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeApple;

    #[async_trait]
    impl AppleReferenceVerifier for FakeApple {
        fn platform(&self) -> &str {
            "test"
        }
        async fn verify(&self, _r: &[u8], _c: &[u8]) -> AppleCredentialCheck {
            AppleCredentialCheck::Unavailable
        }
        async fn open_revocation_list(&self, bytes: &[u8]) -> Option<RevocationList> {
            let signed_at = std::str::from_utf8(bytes).ok()?.parse().ok()?;
            Some(RevocationList {
                signed_at,
                revoked: BTreeMap::from([("cred".to_string(), 5)]),
            })
        }
    }

    #[tokio::test]
    async fn revocation_cache_refreshes_and_refuses_rollback() {
        let mut c = RevocationCache::new();
        assert_eq!(c.freshness(0), RevocationFreshness::None);
        assert!(c.refresh_due(0));
        assert!(!c.load(&FakeApple, b"not signed", 1).await);
        assert!(c.load(&FakeApple, b"100", 1_000).await);
        assert_eq!(c.revoked_at("cred"), Some(5));
        assert_eq!(
            c.freshness(1_000 + REVOCATION_REFRESH_MS),
            RevocationFreshness::Fresh { fetched_at: 1_000 }
        );
        assert!(c.refresh_due(1_001 + REVOCATION_REFRESH_MS));
        assert!(!c.load(&FakeApple, b"99", 2_000).await, "older list");
        assert!(c.load(&FakeApple, b"101", 2_000).await);
    }

    #[test]
    fn reveal_must_open_the_commitment() {
        let salt = [7u8; 32];
        let c = reference_commitment(&salt, b"ref");
        assert!(reveal_opens(&c, &hex::encode(salt), b"ref"));
        assert!(!reveal_opens(&c, &hex::encode(salt), b"other"));
        assert!(!reveal_opens(&c, "zz", b"ref"));
    }
}
