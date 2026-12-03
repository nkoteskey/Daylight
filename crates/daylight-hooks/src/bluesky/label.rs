//! atproto label objects and their signatures.
//!
//! Per the atproto label spec (`com.atproto.label.defs#label`):
//!
//! 1. Build the label without `sig`. Optional fields that are absent are
//!    omitted, not null; `neg` is omitted unless it is `true` (the
//!    reference implementation does the same, so the bytes match what
//!    verifiers rebuild from the JSON).
//! 2. Encode it as DAG-CBOR ([`super::cbor`]).
//! 3. SHA-256 the bytes and sign with the labeler's secp256k1 key:
//!    ECDSA, RFC 6979 deterministic nonce, low-S, 64-byte compact
//!    `r || s`.
//! 4. Attach that as `sig` (bytes; `{"$bytes": base64}` in JSON).
//!
//! **Key boundary (ADR-0017):** [`LabelerKey`] signs labels and nothing
//! else. It has no method that takes arbitrary bytes, and it is never
//! built from, or turned into, a Daylight identity key.

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use k256::ecdsa::signature::hazmat::{PrehashSigner, PrehashVerifier};
use k256::ecdsa::{Signature, SigningKey, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::cbor::Cbor;

/// Label format version.
pub const LABEL_VERSION: i64 = 1;

/// Longest label value, in bytes (lexicon limit).
pub const MAX_VAL_BYTES: usize = 128;

/// One atproto label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Format version, always [`LABEL_VERSION`].
    pub ver: i64,
    /// DID of the labeler.
    pub src: String,
    /// Subject: an `at://` record URI or an account DID.
    pub uri: String,
    /// Optional CID pinning the subject record's version.
    pub cid: Option<String>,
    /// The label value.
    pub val: String,
    /// This label negates (withdraws) an earlier one.
    pub neg: bool,
    /// Creation time, RFC 3339.
    pub cts: String,
    /// Optional expiry, RFC 3339.
    pub exp: Option<String>,
    /// Signature over the DAG-CBOR of every other field.
    pub sig: Option<Vec<u8>>,
}

/// Why a label is not acceptable.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LabelError {
    /// Subject is not an `at://` URI or DID.
    #[error("subject must be an at:// URI or a DID")]
    Subject,
    /// Value empty or too long.
    #[error("label value must be 1..=128 bytes")]
    Value,
    /// Key material is malformed.
    #[error("labeler key: {0}")]
    Key(String),
}

impl Label {
    /// An unsigned, positive label.
    pub fn new(
        src: impl Into<String>,
        uri: impl Into<String>,
        cid: Option<String>,
        val: impl Into<String>,
        neg: bool,
        cts: impl Into<String>,
    ) -> Result<Self, LabelError> {
        let label = Label {
            ver: LABEL_VERSION,
            src: src.into(),
            uri: uri.into(),
            cid,
            val: val.into(),
            neg,
            cts: cts.into(),
            exp: None,
            sig: None,
        };
        if !(label.uri.starts_with("at://") || label.uri.starts_with("did:")) {
            return Err(LabelError::Subject);
        }
        if label.val.is_empty() || label.val.len() > MAX_VAL_BYTES {
            return Err(LabelError::Value);
        }
        Ok(label)
    }

    fn fields(&self) -> Vec<(String, Cbor)> {
        let mut m = vec![
            ("ver".to_string(), Cbor::Int(self.ver)),
            ("src".to_string(), Cbor::text(&self.src)),
            ("uri".to_string(), Cbor::text(&self.uri)),
            ("val".to_string(), Cbor::text(&self.val)),
            ("cts".to_string(), Cbor::text(&self.cts)),
        ];
        if let Some(cid) = &self.cid {
            m.push(("cid".into(), Cbor::text(cid)));
        }
        if self.neg {
            m.push(("neg".into(), Cbor::Bool(true)));
        }
        if let Some(exp) = &self.exp {
            m.push(("exp".into(), Cbor::text(exp)));
        }
        m
    }

    /// The DAG-CBOR bytes that are signed: every field except `sig`.
    pub fn signing_bytes(&self) -> Vec<u8> {
        Cbor::Map(self.fields()).encode()
    }

    /// The label as a CBOR value including `sig`, for the
    /// `subscribeLabels` stream.
    pub fn to_cbor(&self) -> Cbor {
        let mut m = self.fields();
        if let Some(sig) = &self.sig {
            m.push(("sig".into(), Cbor::Bytes(sig.clone())));
        }
        Cbor::Map(m)
    }

    /// The label as atproto JSON, for `queryLabels`.
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "ver": self.ver,
            "src": self.src,
            "uri": self.uri,
            "val": self.val,
            "cts": self.cts,
        });
        if let Some(cid) = &self.cid {
            v["cid"] = json!(cid);
        }
        if self.neg {
            v["neg"] = json!(true);
        }
        if let Some(exp) = &self.exp {
            v["exp"] = json!(exp);
        }
        if let Some(sig) = &self.sig {
            v["sig"] = json!({ "$bytes": STANDARD_NO_PAD.encode(sig) });
        }
        v
    }
}

/// The labeler's classical signing key (secp256k1).
///
/// **Signs public atproto labels only** (ADR-0017). Loaded only by the
/// `daylight-bsky-labeler` binary. Zeroized on drop.
pub struct LabelerKey {
    key: SigningKey,
}

impl std::fmt::Debug for LabelerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LabelerKey")
            .field("did_key", &self.did_key())
            .finish_non_exhaustive()
    }
}

impl LabelerKey {
    /// From a 32-byte secret scalar in hex.
    pub fn from_hex(hex_secret: &str) -> Result<Self, LabelError> {
        let bytes = Zeroizing::new(
            hex::decode(hex_secret.trim()).map_err(|_| LabelError::Key("not hex".into()))?,
        );
        let key = SigningKey::from_slice(&bytes)
            .map_err(|_| LabelError::Key("not a valid secp256k1 secret".into()))?;
        Ok(Self { key })
    }

    /// A fresh key from the OS random source.
    pub fn generate() -> Result<Self, LabelError> {
        loop {
            let mut bytes = Zeroizing::new([0u8; 32]);
            getrandom::getrandom(bytes.as_mut())
                .map_err(|e| LabelError::Key(format!("random source: {e}")))?;
            if let Ok(key) = SigningKey::from_slice(bytes.as_ref()) {
                return Ok(Self { key });
            }
        }
    }

    /// The secret as hex, for storing once at key generation.
    pub fn secret_hex(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(self.key.to_bytes()))
    }

    /// The public key.
    pub fn verifying_key(&self) -> VerifyingKey {
        *self.key.verifying_key()
    }

    /// `did:key` form of the public key, for the labeler's DID document
    /// (`#atproto_label` verification method).
    pub fn did_key(&self) -> String {
        did_key(&self.verifying_key())
    }

    /// Sign a label in place.
    pub fn sign(&self, label: &mut Label) {
        label.sig = None;
        let digest = Sha256::digest(label.signing_bytes());
        // RFC 6979 deterministic; never fails for a 32-byte prehash.
        let sig: Signature = match self.key.sign_prehash(&digest) {
            Ok(s) => s,
            Err(_) => return,
        };
        let sig = sig.normalize_s().unwrap_or(sig);
        label.sig = Some(sig.to_bytes().to_vec());
    }
}

/// Multibase (base58btc) secp256k1 public key with its multicodec
/// prefix, as atproto DID documents carry it.
pub fn public_key_multibase(vk: &VerifyingKey) -> String {
    let mut bytes = vec![0xe7, 0x01]; // multicodec secp256k1-pub
    bytes.extend_from_slice(vk.to_encoded_point(true).as_bytes());
    format!("z{}", bs58::encode(bytes).into_string())
}

/// `did:key` for a secp256k1 public key.
pub fn did_key(vk: &VerifyingKey) -> String {
    format!("did:key:{}", public_key_multibase(vk))
}

/// Verify a label's signature as a consumer would: rebuild the DAG-CBOR
/// without `sig`, SHA-256 it, and require a low-S signature.
pub fn verify(label: &Label, vk: &VerifyingKey) -> bool {
    let Some(sig) = &label.sig else {
        return false;
    };
    let Ok(sig) = Signature::from_slice(sig) else {
        return false;
    };
    if sig.normalize_s().is_some() {
        return false; // high-S is rejected by atproto
    }
    let digest = Sha256::digest(label.signing_bytes());
    vk.verify_prehash(&digest, &sig).is_ok()
}

/// RFC 3339 UTC with milliseconds, e.g. `2026-09-26T12:00:00.000Z`.
pub fn rfc3339_millis(t: std::time::SystemTime) -> String {
    let d = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        d.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn sample() -> Label {
        Label::new(
            "did:plc:test",
            "at://did:plc:alice/app.bsky.feed.post/1",
            None,
            "daylight-mixed",
            false,
            "2026-09-26T00:00:00.000Z",
        )
        .unwrap()
    }

    /// Hand-assembled DAG-CBOR test vector. All five keys are three
    /// bytes long, so they sort bytewise: cts, src, uri, val, ver.
    #[test]
    fn label_cbor_test_vector() {
        let mut want = vec![0xa5];
        want.extend([0x63, b'c', b't', b's', 0x78, 24]);
        want.extend(b"2026-09-26T00:00:00.000Z");
        want.extend([0x63, b's', b'r', b'c', 0x6c]);
        want.extend(b"did:plc:test");
        want.extend([0x63, b'u', b'r', b'i', 0x78, 39]);
        want.extend(b"at://did:plc:alice/app.bsky.feed.post/1");
        want.extend([0x63, b'v', b'a', b'l', 0x6e]);
        want.extend(b"daylight-mixed");
        want.extend([0x63, b'v', b'e', b'r', 0x01]);
        assert_eq!(hex::encode(sample().signing_bytes()), hex::encode(&want));

        // With cid and neg: cid sorts first, neg between cts and src.
        let mut l = sample();
        l.cid = Some("bafy".into());
        l.neg = true;
        let b = l.signing_bytes();
        assert_eq!(b[0], 0xa7);
        assert_eq!(&b[1..9], [0x63, b'c', b'i', b'd', 0x64, b'b', b'a', b'f']);
        let neg_at = b
            .windows(5)
            .position(|w| w == [0x63, b'n', b'e', b'g', 0xf5]);
        let src_at = b.windows(4).position(|w| w == [0x63, b's', b'r', b'c']);
        assert!(neg_at.unwrap() < src_at.unwrap());
    }

    #[test]
    fn signature_verifies_over_the_exact_cbor_bytes() {
        let key = LabelerKey::from_hex(&"11".repeat(32)).unwrap();
        let mut label = sample();
        key.sign(&mut label);
        let sig = label.sig.clone().unwrap();
        assert_eq!(sig.len(), 64, "compact r||s");

        // Independently: SHA-256 of the exact bytes, verified with the
        // public key.
        let vk = key.verifying_key();
        let digest = Sha256::digest(sample().signing_bytes());
        let s = Signature::from_slice(&sig).unwrap();
        assert!(s.normalize_s().is_none(), "low-S");
        vk.verify_prehash(&digest, &s).unwrap();
        assert!(verify(&label, &vk));

        // Deterministic (RFC 6979).
        let mut again = sample();
        key.sign(&mut again);
        assert_eq!(again.sig, label.sig);

        // Any field change breaks it; so does another key.
        let mut changed = label.clone();
        changed.val = "daylight-declared-ai".into();
        assert!(!verify(&changed, &vk));
        let mut negated = label.clone();
        negated.neg = true;
        assert!(!verify(&negated, &vk));
        let other = LabelerKey::from_hex(&"22".repeat(32)).unwrap();
        assert!(!verify(&label, &other.verifying_key()));
    }

    #[test]
    fn json_form_matches_atproto() {
        let key = LabelerKey::from_hex(&"11".repeat(32)).unwrap();
        let mut label = sample();
        key.sign(&mut label);
        let j = label.to_json();
        assert_eq!(j["ver"], 1);
        assert!(j.get("neg").is_none() && j.get("cid").is_none());
        let b64 = j["sig"]["$bytes"].as_str().unwrap();
        assert_eq!(STANDARD_NO_PAD.decode(b64).unwrap(), label.sig.unwrap());
    }

    #[test]
    fn did_key_is_multicodec_secp256k1() {
        let key = LabelerKey::from_hex(&"11".repeat(32)).unwrap();
        let d = key.did_key();
        assert!(d.starts_with("did:key:zQ3s"), "{d}");
        let raw = bs58::decode(&d["did:key:z".len()..]).into_vec().unwrap();
        assert_eq!(&raw[..2], [0xe7, 0x01]);
        assert_eq!(raw.len(), 35);
        assert!(!format!("{key:?}").contains(&"11".repeat(32)));
    }

    #[test]
    fn rejects_bad_labels() {
        assert_eq!(
            Label::new("did:plc:x", "https://x", None, "v", false, "t"),
            Err(LabelError::Subject)
        );
        assert_eq!(
            Label::new("did:plc:x", "did:plc:y", None, "", false, "t"),
            Err(LabelError::Value)
        );
    }

    #[test]
    fn timestamps() {
        assert_eq!(rfc3339_millis(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        let t = UNIX_EPOCH + Duration::from_millis(1_790_380_800_123);
        assert_eq!(rfc3339_millis(t), "2026-09-26T00:00:00.123Z");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400); // 2000-02-29
        assert_eq!(rfc3339_millis(leap), "2000-02-29T00:00:00.000Z");
    }
}
