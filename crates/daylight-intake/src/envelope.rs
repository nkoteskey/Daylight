//! The sealed envelope a source writes and a reporter opens.
//!
//! ## Wire format
//!
//! A `SignedRecord<IntakeEnvelope>` as JSON, signed by the **source's
//! ephemeral identity** under `daylight.intake-envelope.v1`
//! (`daylight_protocol::contexts::INTAKE_ENVELOPE`):
//!
//! ```json
//! {
//!   "record": {
//!     "v": 1,
//!     "recipient": "<reporter identity id, 64 hex>",
//!     "kem_ciphertext": "<base64 ML-KEM-768 ciphertext, 1088 bytes>",
//!     "nonce": "<base64 12-byte ChaCha20-Poly1305 nonce>",
//!     "ciphertext": "<base64 AEAD output: plaintext ‖ 16-byte tag>",
//!     "sent_at": <unix millis, source's clock>
//!   },
//!   "signature": {
//!     "scheme": "daylight.sig.v1.ml-dsa-65",
//!     "context": "daylight.intake-envelope.v1",
//!     "public_key": "<base64 ML-DSA-65 key of the ephemeral source identity>",
//!     "signature": "<base64 ML-DSA-65 signature over DST(context, JCS(record))>"
//!   }
//! }
//! ```
//!
//! ## Key schedule
//!
//! ```text
//! (kem_ciphertext, ss) = ML-KEM-768.Encaps(reporter identity KEM pk)
//! key                  = BLAKE3.derive_key("daylight.intake.v1", ss)
//! nonce                = 12 random bytes
//! aad                  = JCS({ "recipient": …, "sent_at": …, "v": 1 })
//! ciphertext           = ChaCha20-Poly1305(key, nonce, aad, plaintext)
//! ```
//!
//! Binding the header into the AEAD means an envelope cannot be
//! re-addressed or re-dated even by someone who can re-sign it (there is
//! nobody who can, but the property holds without relying on that). The
//! plaintext is whatever the caller sealed; [`Submission`] is the
//! convenience format the apps use.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use daylight_identity::keys::{b64_decode, b64_encode, encapsulate_to};
use daylight_identity::{signer_of, verify_record, verify_signed_json, ExpectedSigner, Identity};
use daylight_protocol::{
    contexts, to_canonical_bytes, IdentityId, SignedRecord, SigningContext, UnixMillis,
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::{random_bytes, IntakeError, Result};

/// Current envelope version.
pub const INTAKE_ENVELOPE_VERSION: u16 = 1;

/// BLAKE3 `derive_key` context that turns the ML-KEM shared secret into
/// the AEAD key. Part of the v1 wire contract.
pub const KDF_CONTEXT: &str = "daylight.intake.v1";

/// ML-KEM-768 ciphertext length.
const ML_KEM_768_CIPHERTEXT_LEN: usize = 1088;
/// ML-KEM-768 public key length.
const ML_KEM_768_PUBLIC_KEY_LEN: usize = 1184;
/// ChaCha20-Poly1305 nonce length.
const NONCE_LEN: usize = 12;

/// A sealed submission. See the module docs for the wire format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeEnvelope {
    /// Record version, [`INTAKE_ENVELOPE_VERSION`].
    pub v: u16,
    /// The reporter identity this is sealed to.
    pub recipient: IdentityId,
    /// Base64 ML-KEM-768 ciphertext against the recipient's identity KEM key.
    pub kem_ciphertext: String,
    /// Base64 12-byte AEAD nonce.
    pub nonce: String,
    /// Base64 AEAD ciphertext (plaintext ‖ tag).
    pub ciphertext: String,
    /// When the source sealed it, by the source's clock. Visible only to
    /// the reporter (it is inside the signed record, not on any pointer).
    /// Callers who want less precision may round it before sealing.
    pub sent_at: UnixMillis,
}

/// The header fields bound into the AEAD as associated data. Field
/// names match [`IntakeEnvelope`] so a reference implementation can
/// build the AAD by projecting the record.
#[derive(Serialize)]
struct Header {
    v: u16,
    recipient: IdentityId,
    sent_at: UnixMillis,
}

fn aad_for(v: u16, recipient: IdentityId, sent_at: UnixMillis) -> Result<Vec<u8>> {
    Ok(to_canonical_bytes(&Header {
        v,
        recipient,
        sent_at,
    })?)
}

fn aead_key(shared: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(blake3::derive_key(KDF_CONTEXT, shared))
}

fn envelope_context() -> SigningContext {
    SigningContext::new(contexts::INTAKE_ENVELOPE).expect("built-in context is valid")
}

/// Seal `plaintext` to a reporter and sign the envelope with the source's
/// ephemeral identity.
///
/// - `recipient_kem_pk`: the reporter's ML-KEM-768 public key, raw bytes
///   (from the invite or the identity document).
/// - `recipient`: the reporter's identity id; bound into the AAD.
/// - `source`: the ephemeral `Source` identity. Only its signing key is
///   used; nothing about it is written anywhere.
/// - `sent_at`: the source's clock, integer milliseconds.
pub fn seal(
    recipient_kem_pk: &[u8],
    recipient: IdentityId,
    plaintext: &[u8],
    source: &Identity,
    sent_at: UnixMillis,
) -> Result<SignedRecord<IntakeEnvelope>> {
    if recipient_kem_pk.len() != ML_KEM_768_PUBLIC_KEY_LEN {
        return Err(IntakeError::Invalid(format!(
            "recipient KEM key must be {ML_KEM_768_PUBLIC_KEY_LEN} bytes, got {}",
            recipient_kem_pk.len()
        )));
    }
    let (kem_ct, shared) = encapsulate_to(recipient_kem_pk)?;
    let key = aead_key(&shared);
    let mut nonce_bytes = [0u8; NONCE_LEN];
    random_bytes(&mut nonce_bytes)?;
    let aad = aad_for(INTAKE_ENVELOPE_VERSION, recipient, sent_at)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&*key));
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| IntakeError::Invalid("aead encrypt failed".into()))?;
    let record = IntakeEnvelope {
        v: INTAKE_ENVELOPE_VERSION,
        recipient,
        kem_ciphertext: b64_encode(&kem_ct),
        nonce: b64_encode(&nonce_bytes),
        ciphertext: b64_encode(&ciphertext),
        sent_at,
    };
    Ok(source.sign(&envelope_context(), record)?)
}

/// What a reporter gets back from a successfully opened envelope.
pub struct Opened {
    /// The decrypted bytes; zeroized when dropped.
    pub plaintext: Zeroizing<Vec<u8>>,
    /// The id derived from the ephemeral key that signed the envelope.
    /// Stable for the life of that ephemeral identity and nothing more.
    pub source_id: IdentityId,
    /// The ephemeral ML-DSA-65 public key, base64, in case the reporter
    /// wants to recognise a continuation from the same source.
    pub source_signing_pk: String,
}

impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opened")
            .field("plaintext_len", &self.plaintext.len())
            .field("source_id", &self.source_id)
            .finish_non_exhaustive()
    }
}

/// Open an envelope held as a typed record. Verifies the signature under
/// the envelope context, binds the signer id, checks the recipient, then
/// decapsulates and decrypts.
///
/// Prefer [`open_bytes`] for envelopes fetched from storage: it verifies
/// the JSON as received (ADR-0004), so an envelope written by a newer
/// client with fields this build does not know still verifies.
pub fn open(reporter: &Identity, envelope: &SignedRecord<IntakeEnvelope>) -> Result<Opened> {
    verify_record(envelope, &envelope_context(), ExpectedSigner::Any)?;
    open_verified(reporter, envelope)
}

/// Open an envelope from its stored JSON bytes, verifying over the bytes
/// as received.
pub fn open_bytes(reporter: &Identity, bytes: &[u8]) -> Result<Opened> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| IntakeError::Malformed(format!("envelope json: {e}")))?;
    verify_signed_json(&value, &envelope_context(), ExpectedSigner::Any)?;
    let envelope: SignedRecord<IntakeEnvelope> = serde_json::from_value(value)
        .map_err(|e| IntakeError::Malformed(format!("envelope record: {e}")))?;
    open_verified(reporter, &envelope)
}

/// Everything after signature verification.
fn open_verified(reporter: &Identity, envelope: &SignedRecord<IntakeEnvelope>) -> Result<Opened> {
    let source_id = signer_of(&envelope.signature)?;
    let rec = &envelope.record;
    if rec.v != INTAKE_ENVELOPE_VERSION {
        return Err(IntakeError::UnsupportedVersion {
            what: "intake envelope",
            v: rec.v,
        });
    }
    if rec.recipient != reporter.id() {
        return Err(IntakeError::NotForRecipient {
            envelope_for: rec.recipient,
            reporter: reporter.id(),
        });
    }
    let kem_ct = b64_decode(&rec.kem_ciphertext, "envelope.kem_ciphertext")?;
    if kem_ct.len() != ML_KEM_768_CIPHERTEXT_LEN {
        return Err(IntakeError::Malformed(format!(
            "kem_ciphertext must be {ML_KEM_768_CIPHERTEXT_LEN} bytes, got {}",
            kem_ct.len()
        )));
    }
    let nonce = b64_decode(&rec.nonce, "envelope.nonce")?;
    if nonce.len() != NONCE_LEN {
        return Err(IntakeError::Malformed(format!(
            "nonce must be {NONCE_LEN} bytes, got {}",
            nonce.len()
        )));
    }
    let ciphertext = b64_decode(&rec.ciphertext, "envelope.ciphertext")?;
    let shared = reporter.decapsulate(&kem_ct)?;
    let key = aead_key(&shared);
    let aad = aad_for(rec.v, rec.recipient, rec.sent_at)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&*key));
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| IntakeError::Decrypt)?;
    Ok(Opened {
        plaintext: Zeroizing::new(plaintext),
        source_id,
        source_signing_pk: envelope.signature.public_key.clone(),
    })
}

// ---------------------------------------------------------------------------
// Submission: the plaintext format the apps use
// ---------------------------------------------------------------------------

/// One file attached to a submission.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Attachment {
    /// File name as the source chose to present it. Apps should offer to
    /// replace it with a generic name; a file name is metadata too.
    pub name: String,
    /// MIME type.
    pub mime: String,
    /// The bytes, base64 on the wire.
    #[serde(with = "b64_bytes")]
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("name", &self.name)
            .field("mime", &self.mime)
            .field("bytes_len", &self.bytes.len())
            .finish()
    }
}

/// The plaintext a source seals: text plus attachments. Serialized as
/// canonical JSON inside the envelope. Zeroized on drop.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Submission {
    /// The message, plain text.
    pub text: String,
    /// Attached files, already run through the app's [`MetadataStripper`].
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

impl std::fmt::Debug for Submission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Submission")
            .field("text_len", &self.text.len())
            .field("attachments", &self.attachments)
            .finish()
    }
}

impl Submission {
    /// Text-only submission.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            attachments: Vec::new(),
        }
    }

    /// Canonical plaintext bytes to seal.
    pub fn to_plaintext(&self) -> Result<Zeroizing<Vec<u8>>> {
        Ok(Zeroizing::new(to_canonical_bytes(self)?))
    }

    /// Parse plaintext produced by [`Submission::to_plaintext`].
    pub fn from_plaintext(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes)
            .map_err(|e| IntakeError::Malformed(format!("submission: {e}")))
    }

    /// Run every attachment through `stripper`, replacing it with the
    /// stripped version.
    pub fn strip_metadata(&mut self, stripper: &dyn MetadataStripper) -> Result<()> {
        let taken = std::mem::take(&mut self.attachments);
        let mut out = Vec::with_capacity(taken.len());
        for a in taken {
            out.push(stripper.strip(a)?);
        }
        self.attachments = out;
        Ok(())
    }
}

/// On-device metadata stripping, run before sealing so nothing embedded
/// in a file (EXIF GPS, camera serial, XMP history, document author)
/// reaches storage even in ciphertext.
///
/// **Pre-production seam 1** (crate docs): only [`NoopStripper`] exists.
/// The real implementation (EXIF/XMP for images, ID3/Vorbis for audio,
/// properties for PDF/DOCX) ships in F-4 and must be the app default
/// before the calm copy "metadata stripped on your device before send"
/// is shown.
pub trait MetadataStripper: Send + Sync {
    /// Return the attachment with identifying metadata removed. May
    /// change `mime` (e.g. re-encode) but must not change `name`.
    fn strip(&self, attachment: Attachment) -> Result<Attachment>;
}

/// Passes attachments through untouched. Exists so the seam has a shape;
/// an app that ships this as its stripper must not claim stripping.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopStripper;

impl MetadataStripper for NoopStripper {
    fn strip(&self, attachment: Attachment) -> Result<Attachment> {
        Ok(attachment)
    }
}

/// serde adapter: `Vec<u8>` as standard base64.
mod b64_bytes {
    use base64::Engine;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        base64::engine::general_purpose::STANDARD
            .decode(s)
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::IdentityKind;

    fn reporter() -> Identity {
        Identity::create("R", IdentityKind::Reporter, 1).unwrap()
    }
    fn source() -> Identity {
        Identity::create("", IdentityKind::Source, 1).unwrap()
    }
    fn kem_pk(id: &Identity) -> Vec<u8> {
        b64_decode(&id.document().record.kem_public_key, "kem").unwrap()
    }

    #[test]
    fn seal_open_round_trip() {
        let r = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"hello reporter", &s, 42).unwrap();
        assert_eq!(env.record.v, 1);
        assert_eq!(env.signature.context.as_str(), contexts::INTAKE_ENVELOPE);
        let opened = open(&r, &env).unwrap();
        assert_eq!(&*opened.plaintext, b"hello reporter");
        assert_eq!(opened.source_id, s.id());
        assert_eq!(opened.source_signing_pk, s.signing_public_key_b64());

        // And over the bytes as received.
        let bytes = serde_json::to_vec(&env).unwrap();
        let opened2 = open_bytes(&r, &bytes).unwrap();
        assert_eq!(&*opened2.plaintext, b"hello reporter");
    }

    #[test]
    fn wrong_reporter_cannot_open() {
        let r = reporter();
        let other = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"x", &s, 1).unwrap();
        assert!(matches!(
            open(&other, &env),
            Err(IntakeError::NotForRecipient { .. })
        ));
        // Even an envelope that names `other` but was sealed to `r`'s key
        // fails at the AEAD (re-signed by the source so the signature holds).
        let mut forged = env.record.clone();
        forged.recipient = other.id();
        let resigned = s.sign(&envelope_context(), forged).unwrap();
        assert!(matches!(open(&other, &resigned), Err(IntakeError::Decrypt)));
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let r = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"secret", &s, 1).unwrap();
        // Flip a byte inside the ciphertext, then re-sign so only the AEAD
        // can catch it.
        let mut ct = b64_decode(&env.record.ciphertext, "ct").unwrap();
        ct[0] ^= 0x01;
        let mut tampered = env.record.clone();
        tampered.ciphertext = b64_encode(&ct);
        let resigned = s.sign(&envelope_context(), tampered).unwrap();
        assert!(matches!(open(&r, &resigned), Err(IntakeError::Decrypt)));
        // Without re-signing, the signature catches it first.
        let mut unsigned = env.clone();
        unsigned.record.ciphertext = b64_encode(&ct);
        assert!(matches!(open(&r, &unsigned), Err(IntakeError::Verify(_))));
    }

    #[test]
    fn tampered_header_fails_via_aad() {
        let r = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"secret", &s, 1_000).unwrap();
        let mut redated = env.record.clone();
        redated.sent_at = 2_000;
        // Re-signed by the same ephemeral key: signature valid, AAD mismatch.
        let resigned = s.sign(&envelope_context(), redated).unwrap();
        verify_record(&resigned, &envelope_context(), ExpectedSigner::Any).unwrap();
        assert!(matches!(open(&r, &resigned), Err(IntakeError::Decrypt)));
    }

    #[test]
    fn wrong_context_is_refused() {
        let r = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"secret", &s, 1).unwrap();
        let replayed = s
            .sign(
                &SigningContext::new(contexts::ATTESTATION).unwrap(),
                env.record.clone(),
            )
            .unwrap();
        assert!(matches!(open(&r, &replayed), Err(IntakeError::Verify(_))));
    }

    #[test]
    fn submission_round_trip_and_stripper_hook() {
        let mut sub = Submission {
            text: "see attached".into(),
            attachments: vec![Attachment {
                name: "doc.pdf".into(),
                mime: "application/pdf".into(),
                bytes: vec![1, 2, 3],
            }],
        };
        sub.strip_metadata(&NoopStripper).unwrap();
        let bytes = sub.to_plaintext().unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(text.contains("\"bytes\":\"AQID\""), "{text}");
        let back = Submission::from_plaintext(&bytes).unwrap();
        assert_eq!(back, sub);

        struct Blanker;
        impl MetadataStripper for Blanker {
            fn strip(&self, mut a: Attachment) -> Result<Attachment> {
                a.bytes.clear();
                Ok(a)
            }
        }
        sub.strip_metadata(&Blanker).unwrap();
        assert!(sub.attachments[0].bytes.is_empty());
    }

    #[test]
    fn envelope_wire_shape() {
        let r = reporter();
        let s = source();
        let env = seal(&kem_pk(&r), r.id(), b"p", &s, 7).unwrap();
        let v = serde_json::to_value(&env).unwrap();
        let rec = v["record"].as_object().unwrap();
        let mut keys: Vec<_> = rec.keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "ciphertext",
                "kem_ciphertext",
                "nonce",
                "recipient",
                "sent_at",
                "v"
            ]
        );
        assert_eq!(
            b64_decode(rec["kem_ciphertext"].as_str().unwrap(), "k")
                .unwrap()
                .len(),
            ML_KEM_768_CIPHERTEXT_LEN
        );
        assert_eq!(
            b64_decode(rec["nonce"].as_str().unwrap(), "n")
                .unwrap()
                .len(),
            NONCE_LEN
        );
        // 1 byte plaintext + 16 byte tag.
        assert_eq!(
            b64_decode(rec["ciphertext"].as_str().unwrap(), "c")
                .unwrap()
                .len(),
            17
        );
        assert_eq!(v["signature"]["context"], contexts::INTAKE_ENVELOPE);
    }
}
