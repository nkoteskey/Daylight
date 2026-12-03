//! Device enrollment and device countersignatures (ADR-0002, ADR-0004).
//!
//! A reporter is an identity key. The x0xd running on each of their
//! devices has its own per-install ML-DSA-65 agent key that never leaves
//! the daemon. The two are bound by a [`DeviceEnrollment`] the *identity*
//! signs; after that, anything the *device* signs through `POST
//! /agent/sign` is attributable to the identity only through that
//! enrollment.
//!
//! ## What the daemon gives us
//!
//! - `GET /agent` carries the agent id but **not** the agent's signing
//!   public key (only the ML-KEM key for sealed DMs).
//! - `GET /agent/card` carries `agent_public_key` as **hex** (x0x
//!   ADR-0017); `POST /agent/sign` returns the same key as base64.
//! - `agent_id = SHA-256("AUTONOMI_PEER_ID_V2:" || public_key)` (ant-quic
//!   `derive_peer_id_from_public_key`, what x0xd's `AgentId::from_public_key`
//!   calls). [`agent_id_for_public_key`] reproduces it so a verifier can
//!   bind an enrollment's `agent_public_key` to its `agent_id` without
//!   trusting either field alone. The embedded test checks the formula
//!   against a live daemon on every run.
//!
//! ## Countersignatures
//!
//! [`countersign`] asks the daemon to sign a record's canonical bytes
//! under [`contexts::DEVICE_COUNTERSIGN`]. Because x0xd signs the same DST
//! layout Daylight uses in-process, [`verify_countersign`] is plain
//! `daylight_identity::verify_raw` over `SigningContext::signing_input`
//! with the key the enrollment carries — no daemon needed to verify, ever.
//! [`verify_countersign_via_daemon`] is the `/agent/verify` cross-check
//! for non-Rust callers and for tests.

use daylight_identity::{verify_device_enrollment, verify_raw, Identity};
use daylight_protocol::signing::{ML_DSA_65_PUBLIC_KEY_LEN, ML_DSA_65_SIGNATURE_LEN};
use daylight_protocol::{
    contexts, AgentId, DeviceEnrollment, DeviceRole, Signature, SignedRecord, SigningContext,
    UnixMillis, SIGNATURE_SCHEME,
};
use sha2::{Digest, Sha256};

use crate::client::Client;
use crate::error::{Error, Result};
use crate::model::{b64, unb64};

/// Domain separator ant-quic prepends before hashing an ML-DSA-65 public
/// key into a peer / agent id.
const AGENT_ID_DOMAIN: &[u8] = b"AUTONOMI_PEER_ID_V2:";

/// The device agent's identity as the daemon reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentKey {
    /// 64 lowercase hex.
    pub agent_id: AgentId,
    /// Raw ML-DSA-65 public key, 1952 bytes.
    pub public_key: Vec<u8>,
}

impl AgentKey {
    /// The public key as standard base64 — the encoding
    /// [`DeviceEnrollment::agent_public_key`] and [`Signature::public_key`]
    /// use.
    pub fn public_key_b64(&self) -> String {
        b64(&self.public_key)
    }
}

/// `agent_id` for an ML-DSA-65 public key, exactly as x0xd derives it.
///
/// Reproduces ant-quic 0.27's `derive_peer_id_from_public_key`
/// (`SHA-256("AUTONOMI_PEER_ID_V2:" || key)`), which the pinned x0x does
/// not expose through the API. Version-coupled by construction: the
/// embedded test asserts it against a live daemon, and [`agent_key`]
/// refuses to enroll if the daemon disagrees. Pre-production seam, see
/// `docs/ARCHITECTURE.md` §7 (S-20;
/// "agent-id derivation reproduced from ant-quic"); re-check on every x0x
/// bump.
pub fn agent_id_for_public_key(public_key: &[u8]) -> AgentId {
    let mut h = Sha256::new();
    h.update(AGENT_ID_DOMAIN);
    h.update(public_key);
    AgentId(hex::encode(h.finalize()))
}

/// True for a well-formed agent id: 64 lowercase hex characters.
pub fn is_agent_id(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The DEVICE_COUNTERSIGN context.
pub fn countersign_context() -> SigningContext {
    SigningContext::new(contexts::DEVICE_COUNTERSIGN).expect("built-in context is valid")
}

/// Fetch this daemon's agent id and signing public key, checking that
/// the card, `GET /agent` and the id derivation all agree.
pub async fn agent_key(client: &Client) -> Result<AgentKey> {
    let info = client.agent().await?;
    let card = client.agent_card().await?;
    if card.agent_id != info.agent_id {
        return Err(Error::Protocol(format!(
            "/agent/card agent_id {} disagrees with /agent {}",
            card.agent_id, info.agent_id
        )));
    }
    let pk_hex = card.agent_public_key.ok_or_else(|| {
        Error::Protocol("agent card carries no agent_public_key (unsigned legacy card)".into())
    })?;
    let public_key =
        hex::decode(&pk_hex).map_err(|e| Error::Protocol(format!("agent_public_key hex: {e}")))?;
    if public_key.len() != ML_DSA_65_PUBLIC_KEY_LEN {
        return Err(Error::Protocol(format!(
            "agent_public_key is {} bytes, expected {ML_DSA_65_PUBLIC_KEY_LEN}",
            public_key.len()
        )));
    }
    let derived = agent_id_for_public_key(&public_key);
    if derived.0 != info.agent_id {
        return Err(Error::Protocol(format!(
            "agent_public_key derives to {} but the daemon reports agent_id {}; \
             the id derivation this crate assumes no longer matches x0xd",
            derived.0, info.agent_id
        )));
    }
    Ok(AgentKey {
        agent_id: derived,
        public_key,
    })
}

/// Enroll the daemon behind `client` as a device of `identity`, with no
/// expiry. See [`enroll_this_device_with`].
pub async fn enroll_this_device(
    client: &Client,
    identity: &Identity,
    label: &str,
    role: DeviceRole,
    now: UnixMillis,
) -> Result<SignedRecord<DeviceEnrollment>> {
    enroll_this_device_with(client, identity, label, role, now, None).await
}

/// Enroll the daemon behind `client` as a device of `identity`: fetch the
/// agent id and public key, build the [`DeviceEnrollment`], sign it with
/// the identity key. The record verifies with
/// `daylight_identity::verify_device_enrollment` and is what
/// [`crate::Directory::publish_self`] writes next to the identity document.
pub async fn enroll_this_device_with(
    client: &Client,
    identity: &Identity,
    label: &str,
    role: DeviceRole,
    now: UnixMillis,
    expires_at: Option<UnixMillis>,
) -> Result<SignedRecord<DeviceEnrollment>> {
    let key = agent_key(client).await?;
    identity
        .enroll_device(key.agent_id, &key.public_key, label, role, now, expires_at)
        .map_err(|e| Error::Verify(format!("sign enrollment: {e}")))
}

/// Countersign a record's canonical bytes with this device's agent key
/// via `POST /agent/sign` under [`contexts::DEVICE_COUNTERSIGN`].
///
/// `record_canonical_bytes` must be the RFC 8785 bytes the verifier will
/// recompute (a `SignedRecord::canonical_bytes()`), never a blob.
pub async fn countersign(client: &Client, record_canonical_bytes: &[u8]) -> Result<Signature> {
    let sig = client
        .device_sign(&countersign_context(), record_canonical_bytes)
        .await?;
    // Shape-check what came back so a drifted daemon fails here, loudly,
    // rather than at some reader years later.
    let pk = unb64(&sig.public_key)?;
    if pk.len() != ML_DSA_65_PUBLIC_KEY_LEN {
        return Err(Error::Protocol(format!(
            "/agent/sign public key is {} bytes, expected {ML_DSA_65_PUBLIC_KEY_LEN}",
            pk.len()
        )));
    }
    let sb = unb64(&sig.signature)?;
    if sb.len() != ML_DSA_65_SIGNATURE_LEN {
        return Err(Error::Protocol(format!(
            "/agent/sign signature is {} bytes, expected {ML_DSA_65_SIGNATURE_LEN}",
            sb.len()
        )));
    }
    Ok(sig)
}

/// Verify a device countersignature offline.
///
/// Checks, in order: the enrollment itself is validly signed by the
/// identity it names and its `agent_public_key` derives to its
/// `agent_id`; the signature's scheme and context are the countersign
/// ones; the signature's embedded key **is** the enrolled agent key; and
/// the ML-DSA-65 signature verifies over
/// `DST(DEVICE_COUNTERSIGN, payload)`. `Ok(())` means "this enrolled
/// device signed exactly these bytes".
pub fn verify_countersign(
    enrollment: &SignedRecord<DeviceEnrollment>,
    payload: &[u8],
    signature: &Signature,
) -> Result<()> {
    verify_device_enrollment(enrollment)?;
    let enrolled_key = enrolled_agent_key(&enrollment.record)?;
    if signature.scheme != SIGNATURE_SCHEME {
        return Err(Error::Verify(format!(
            "unsupported signature scheme {:?}",
            signature.scheme
        )));
    }
    if signature.context.as_str() != contexts::DEVICE_COUNTERSIGN {
        return Err(Error::Verify(format!(
            "countersign context {:?} is not {}",
            signature.context.as_str(),
            contexts::DEVICE_COUNTERSIGN
        )));
    }
    let pk = unb64(&signature.public_key)?;
    if pk != enrolled_key {
        return Err(Error::Verify(
            "countersignature key is not the enrolled device key".into(),
        ));
    }
    let sb = unb64(&signature.signature)?;
    if sb.len() != ML_DSA_65_SIGNATURE_LEN {
        return Err(Error::Verify(format!(
            "signature is {} bytes, expected {ML_DSA_65_SIGNATURE_LEN}",
            sb.len()
        )));
    }
    let input = signature.context.signing_input(payload);
    if verify_raw(&pk, &input, &sb)? {
        Ok(())
    } else {
        Err(Error::Verify("countersignature does not verify".into()))
    }
}

/// Cross-check a countersignature through the daemon's stateless
/// `POST /agent/verify`. Performs the same enrollment and key-binding
/// checks as [`verify_countersign`] first; only the ML-DSA-65 math is
/// delegated. `Ok(false)` is the daemon saying "well-formed but wrong".
pub async fn verify_countersign_via_daemon(
    client: &Client,
    enrollment: &SignedRecord<DeviceEnrollment>,
    payload: &[u8],
    signature: &Signature,
) -> Result<bool> {
    verify_device_enrollment(enrollment)?;
    let enrolled_key = enrolled_agent_key(&enrollment.record)?;
    if signature.context.as_str() != contexts::DEVICE_COUNTERSIGN {
        return Err(Error::Verify(format!(
            "countersign context {:?} is not {}",
            signature.context.as_str(),
            contexts::DEVICE_COUNTERSIGN
        )));
    }
    let pk = unb64(&signature.public_key)?;
    if pk != enrolled_key {
        return Err(Error::Verify(
            "countersignature key is not the enrolled device key".into(),
        ));
    }
    let sb = unb64(&signature.signature)?;
    client
        .agent_verify(&signature.context, payload, &pk, &sb)
        .await
}

/// Decode an enrollment's agent key and check it derives to the
/// enrollment's `agent_id`. Shared by the directory verifier.
pub(crate) fn enrolled_agent_key(enr: &DeviceEnrollment) -> Result<Vec<u8>> {
    let pk = unb64(&enr.agent_public_key)?;
    if pk.len() != ML_DSA_65_PUBLIC_KEY_LEN {
        return Err(Error::Verify(format!(
            "enrollment agent_public_key is {} bytes, expected {ML_DSA_65_PUBLIC_KEY_LEN}",
            pk.len()
        )));
    }
    if !is_agent_id(&enr.agent_id.0) {
        return Err(Error::Verify(format!(
            "enrollment agent_id {:?} is not 64 lowercase hex",
            enr.agent_id.0
        )));
    }
    if agent_id_for_public_key(&pk) != enr.agent_id {
        return Err(Error::Verify(
            "enrollment agent_public_key does not derive to its agent_id".into(),
        ));
    }
    Ok(pk)
}

#[cfg(test)]
pub(crate) mod test_support {
    //! A stand-in for the daemon's agent key so the offline tests can
    //! exercise every verifier without booting x0xd. The real daemon is
    //! covered by `tests/embedded.rs`.

    use super::*;
    use daylight_identity::SigningKeypair;
    use daylight_protocol::IdentityKind;

    /// An in-process "device agent": a keypair plus the id x0xd would give it.
    pub struct FakeAgent {
        pub keypair: SigningKeypair,
        pub agent_id: AgentId,
    }

    impl FakeAgent {
        pub fn new() -> Self {
            let keypair = SigningKeypair::generate().unwrap();
            let agent_id = agent_id_for_public_key(keypair.public_key_bytes());
            Self { keypair, agent_id }
        }

        /// What `POST /agent/sign` would return under `ctx`.
        pub fn sign(&self, ctx: &SigningContext, payload: &[u8]) -> Signature {
            let sig = self.keypair.sign_raw(&ctx.signing_input(payload)).unwrap();
            Signature {
                scheme: SIGNATURE_SCHEME.to_string(),
                context: ctx.clone(),
                public_key: b64(self.keypair.public_key_bytes()),
                signature: b64(&sig),
            }
        }

        pub fn enroll_under(&self, identity: &Identity) -> SignedRecord<DeviceEnrollment> {
            identity
                .enroll_device(
                    self.agent_id.clone(),
                    self.keypair.public_key_bytes(),
                    "test device",
                    DeviceRole::Primary,
                    1_000,
                    None,
                )
                .unwrap()
        }
    }

    pub fn reporter() -> Identity {
        Identity::create("Test Reporter", IdentityKind::Reporter, 1_000).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn agent_id_derivation_is_sha256_with_domain() {
        // Independent recomputation of the formula, so a refactor cannot
        // silently change it.
        let pk = [7u8; ML_DSA_65_PUBLIC_KEY_LEN];
        let mut input = b"AUTONOMI_PEER_ID_V2:".to_vec();
        input.extend_from_slice(&pk);
        let expected = hex::encode(Sha256::digest(&input));
        assert_eq!(agent_id_for_public_key(&pk).0, expected);
        assert!(is_agent_id(&expected));
        assert!(!is_agent_id(&expected.to_uppercase()));
        assert!(!is_agent_id(&expected[..63]));
    }

    #[test]
    fn countersign_verifies_offline_and_binds_to_the_enrollment() {
        let reporter = reporter();
        let agent = FakeAgent::new();
        let enr = agent.enroll_under(&reporter);
        let payload = br#"{"a":1}"#;
        let sig = agent.sign(&countersign_context(), payload);
        verify_countersign(&enr, payload, &sig).unwrap();

        // Wrong bytes.
        assert!(matches!(
            verify_countersign(&enr, b"{\"a\":2}", &sig),
            Err(Error::Verify(_))
        ));
        // Wrong context: a device-enrollment-context signature over the
        // same bytes must not pass as a countersignature.
        let other = agent.sign(
            &SigningContext::new(contexts::DEVICE_ENROLLMENT).unwrap(),
            payload,
        );
        assert!(matches!(
            verify_countersign(&enr, payload, &other),
            Err(Error::Verify(_))
        ));
        // A different device's valid signature is not this device's.
        let stranger = FakeAgent::new();
        let s2 = stranger.sign(&countersign_context(), payload);
        assert!(matches!(
            verify_countersign(&enr, payload, &s2),
            Err(Error::Verify(_))
        ));
        // Tampered enrollment: swap the agent key for the stranger's so
        // the stranger's signature would match — the identity's signature
        // over the enrollment catches it.
        let mut forged = enr.clone();
        forged.record.agent_public_key = b64(stranger.keypair.public_key_bytes());
        forged.record.agent_id = stranger.agent_id.clone();
        assert!(matches!(
            verify_countersign(&forged, payload, &s2),
            Err(Error::Verify(_))
        ));
        // Enrollment whose key does not derive to its id (re-signed by the
        // identity, so the identity signature is fine) is still rejected.
        let bad = reporter
            .enroll_device(
                agent.agent_id.clone(),
                stranger.keypair.public_key_bytes(),
                "x",
                DeviceRole::Primary,
                1,
                None,
            )
            .unwrap();
        assert!(matches!(
            verify_countersign(&bad, payload, &s2),
            Err(Error::Verify(_))
        ));
    }
}
