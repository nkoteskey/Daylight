//! The reporter / outlet directory on a `self_keyed` KV store.
//!
//! Store topic: [`crate::stores::DIRECTORY`] (`daylight:directory/v1`).
//! Policy `self_keyed` (x0x #340, shipped 0.41): the store has **no
//! owner**; every agent may write only keys prefixed with its own
//! 64-hex agent id — `<agent_id>` or `<agent_id>/<suffix>` — and any
//! agent joins knowing only the topic. That makes it an open directory
//! with the writer binding enforced by the daemon on every replica.
//!
//! Key layout:
//!
//! | Key | Value |
//! |---|---|
//! | `<agent_id>` | JSON `SignedRecord<IdentityDocument>` of the enrolling identity |
//! | `<agent_id>/enrollment` | JSON `SignedRecord<DeviceEnrollment>` binding that agent to it |
//!
//! ## Never trust store contents
//!
//! The daemon guarantees that whoever wrote `<agent_id>/…` *is* agent
//! `agent_id`. It guarantees nothing about what they wrote. So every read
//! goes through [`verify_entry`], which checks — over the JSON **as
//! received** (ADR-0004) — that the identity document is self-certifying,
//! that the enrollment is signed by the identity the document describes,
//! that the enrollment names the agent whose key it sits under, and that
//! the enrollment's agent public key derives to that agent id. A missing
//! entry is `Ok(None)`; a present-but-invalid entry is an error, so a
//! caller can tell "nobody here" from "someone is lying".
//!
//! Source identities are never published here (ADR-0009): a source's
//! identity lives in memory and its mesh identity is a throwaway.
//!
//! ## What the store does and does not give you
//!
//! - Eventual consistency (LWW per key). A lookup right after a peer's
//!   write can miss it; readers poll or wait for a directory notice.
//! - x0x caps each agent at 64 live keys / 256 KiB in a `self_keyed`
//!   store; Daylight uses two keys and a few KiB.
//! - `GET /stores/:id/keys` lists every key this replica holds, so
//!   [`Directory::list`] is a full scan of the local replica, not a
//!   network query.

use std::sync::Arc;

use daylight_identity::{verify_signed_json, ExpectedSigner};
use daylight_protocol::{
    contexts, AgentId, DeviceEnrollment, IdentityDocument, IdentityId, IdentityKind, SignedRecord,
    SigningContext, UnixMillis,
};

use crate::client::Client;
use crate::enroll::{enrolled_agent_key, is_agent_id};
use crate::error::{Error, Result};
use crate::stores;

/// Suffix of the enrollment key under an agent's prefix.
pub const ENROLLMENT_SUFFIX: &str = "enrollment";

/// MIME type both directory values are written with.
const JSON: &str = "application/json";

/// `<agent_id>/enrollment`.
pub fn enrollment_key(agent_id: &str) -> String {
    format!("{agent_id}/{ENROLLMENT_SUFFIX}")
}

/// One verified directory entry: an agent, the identity it is enrolled
/// under, and the enrollment that binds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryEntry {
    /// The device agent (the key prefix the entry was written under).
    pub agent_id: AgentId,
    /// The identity's self-certifying document.
    pub document: SignedRecord<IdentityDocument>,
    /// The enrollment binding `agent_id` to `document.record.id`.
    pub enrollment: SignedRecord<DeviceEnrollment>,
}

impl DirectoryEntry {
    /// The identity this agent is enrolled under.
    pub fn identity(&self) -> IdentityId {
        self.document.record.id
    }

    /// False once the enrollment has expired. This only reads
    /// `expires_at`: revocations are separate records (F-3) and the
    /// directory does not consult them yet — pre-production seam, see
    /// `docs/ARCHITECTURE.md` §7 (S-19;
    /// "directory lookups ignore revocations").
    pub fn is_current(&self, now: UnixMillis) -> bool {
        self.enrollment
            .record
            .expires_at
            .is_none_or(|exp| now < exp)
    }
}

/// Result of a full [`Directory::list`] scan.
#[derive(Debug, Default)]
pub struct DirectoryListing {
    /// Entries that verified.
    pub entries: Vec<DirectoryEntry>,
    /// Agent prefixes present in the replica whose entry was incomplete or
    /// failed verification. Counted, never returned: a bad entry is noise,
    /// not data.
    pub rejected: usize,
}

/// Verify a raw directory entry. Pure; the network half lives in
/// [`Directory`].
///
/// `agent_id` is the key prefix the two values were read under — the one
/// fact the daemon vouches for.
pub fn verify_entry(
    agent_id: &str,
    document_json: &serde_json::Value,
    enrollment_json: &serde_json::Value,
) -> Result<DirectoryEntry> {
    if !is_agent_id(agent_id) {
        return Err(Error::Verify(format!(
            "directory key {agent_id:?} is not an agent id"
        )));
    }

    // Identity document: parse for the claimed id, verify the bytes as
    // received under the identity-document context with the key that
    // must derive to that id, then check the document publishes the same
    // key it was signed with (self-certifying).
    let document: SignedRecord<IdentityDocument> = serde_json::from_value(document_json.clone())
        .map_err(|e| Error::Verify(format!("identity document: {e}")))?;
    verify_signed_json(
        document_json,
        &ctx(contexts::IDENTITY_DOCUMENT),
        ExpectedSigner::Identity(&document.record.id),
    )?;
    if document.signature.public_key != document.record.signing_public_key {
        return Err(Error::Verify(
            "identity document signing_public_key differs from the key that signed it".into(),
        ));
    }
    if document.record.kind == IdentityKind::Source {
        return Err(Error::Verify(
            "source identities are never published to the directory (ADR-0009)".into(),
        ));
    }

    // Enrollment: signed by the identity it names, over the bytes as
    // received.
    let enrollment: SignedRecord<DeviceEnrollment> =
        serde_json::from_value(enrollment_json.clone())
            .map_err(|e| Error::Verify(format!("device enrollment: {e}")))?;
    verify_signed_json(
        enrollment_json,
        &ctx(contexts::DEVICE_ENROLLMENT),
        ExpectedSigner::Identity(&enrollment.record.identity),
    )?;

    // Bindings: enrollment ↔ key prefix, enrollment ↔ document,
    // enrollment key ↔ agent id.
    if enrollment.record.agent_id.0 != agent_id {
        return Err(Error::Verify(format!(
            "enrollment names agent {} but was written under {agent_id}",
            enrollment.record.agent_id.0
        )));
    }
    if enrollment.record.identity != document.record.id {
        return Err(Error::Verify(format!(
            "enrollment is for identity {} but the document is {}",
            enrollment.record.identity, document.record.id
        )));
    }
    enrolled_agent_key(&enrollment.record)?;

    Ok(DirectoryEntry {
        agent_id: AgentId(agent_id.to_string()),
        document,
        enrollment,
    })
}

/// The directory over one daemon.
pub struct Directory {
    client: Arc<Client>,
}

impl Directory {
    /// Wrap a client. Call [`Directory::join`] once per process before
    /// reading or writing.
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    /// The topic the directory replicates on.
    pub fn topic(&self) -> &'static str {
        stores::DIRECTORY
    }

    /// Join the directory store (`POST /stores/:topic/join`, policy
    /// `self_keyed`, no `expected_owner`). Idempotent: an "already joined"
    /// 409 is success — the store is there on every relaunch.
    pub async fn join(&self) -> Result<()> {
        self.client.join_self_keyed(stores::DIRECTORY).await?;
        Ok(())
    }

    /// Publish this daemon's own entry: `<own_agent_id>` → `document`,
    /// `<own_agent_id>/enrollment` → `enrollment`.
    ///
    /// Refuses, before touching the store, anything that would not verify
    /// on read: an enrollment for a different agent than this daemon, an
    /// enrollment under a different identity than `document`, a source
    /// identity, or records whose signatures do not check. Returns the
    /// agent id written under.
    pub async fn publish_self(
        &self,
        document: &SignedRecord<IdentityDocument>,
        enrollment: &SignedRecord<DeviceEnrollment>,
    ) -> Result<AgentId> {
        let own = self.client.agent().await?.agent_id;
        if enrollment.record.agent_id.0 != own {
            return Err(Error::Verify(format!(
                "enrollment is for agent {} but this daemon is {own}",
                enrollment.record.agent_id.0
            )));
        }
        let doc_json = serde_json::to_value(document)?;
        let enr_json = serde_json::to_value(enrollment)?;
        // Same verifier the readers run. If it would fail there, fail here.
        verify_entry(&own, &doc_json, &enr_json)?;

        self.client
            .put_value(
                stores::DIRECTORY,
                &own,
                &serde_json::to_vec(&doc_json)?,
                Some(JSON),
            )
            .await?;
        self.client
            .put_value(
                stores::DIRECTORY,
                &enrollment_key(&own),
                &serde_json::to_vec(&enr_json)?,
                Some(JSON),
            )
            .await?;
        Ok(AgentId(own))
    }

    /// Look up an agent. `Ok(None)` when either key is absent from this
    /// replica; `Err(Error::Verify)` when both are present but do not
    /// verify or bind; `Ok(Some)` only for a fully verified entry.
    pub async fn lookup_agent(&self, agent_id: &str) -> Result<Option<DirectoryEntry>> {
        if !is_agent_id(agent_id) {
            return Err(Error::Verify(format!(
                "{agent_id:?} is not an agent id (64 lowercase hex)"
            )));
        }
        let Some(doc) = self.client.get_value(stores::DIRECTORY, agent_id).await? else {
            return Ok(None);
        };
        let Some(enr) = self
            .client
            .get_value(stores::DIRECTORY, &enrollment_key(agent_id))
            .await?
        else {
            return Ok(None);
        };
        let doc_json: serde_json::Value = serde_json::from_slice(&doc.bytes()?)
            .map_err(|e| Error::Verify(format!("identity document is not JSON: {e}")))?;
        let enr_json: serde_json::Value = serde_json::from_slice(&enr.bytes()?)
            .map_err(|e| Error::Verify(format!("device enrollment is not JSON: {e}")))?;
        verify_entry(agent_id, &doc_json, &enr_json).map(Some)
    }

    /// Every verified entry in this replica. Uses `GET /stores/:id/keys`
    /// (supported in the pinned x0x), takes each bare agent-id key as a
    /// candidate and verifies it through [`Directory::lookup_agent`].
    /// Candidates that are incomplete or invalid are counted in
    /// [`DirectoryListing::rejected`].
    pub async fn list(&self) -> Result<DirectoryListing> {
        let keys = self.client.list_keys(stores::DIRECTORY).await?;
        let mut out = DirectoryListing::default();
        for key in keys.iter().filter(|k| is_agent_id(k)) {
            match self.lookup_agent(key).await {
                Ok(Some(entry)) => out.entries.push(entry),
                Ok(None) => out.rejected += 1,
                Err(Error::Verify(_)) => out.rejected += 1,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enroll::test_support::{reporter, FakeAgent};
    use daylight_identity::Identity;

    fn entry_json(
        identity: &Identity,
        agent: &FakeAgent,
    ) -> (String, serde_json::Value, serde_json::Value) {
        let enr = agent.enroll_under(identity);
        (
            agent.agent_id.0.clone(),
            serde_json::to_value(identity.document()).unwrap(),
            serde_json::to_value(&enr).unwrap(),
        )
    }

    #[test]
    fn valid_entry_verifies_and_tolerates_unknown_fields() {
        let reporter = reporter();
        let agent = FakeAgent::new();
        let (id, doc, enr) = entry_json(&reporter, &agent);
        let e = verify_entry(&id, &doc, &enr).unwrap();
        assert_eq!(e.identity(), reporter.id());
        assert_eq!(e.agent_id, agent.agent_id);
        assert!(e.is_current(u64::MAX));

        // A newer client added a field; the signature covers the bytes as
        // received, and the verifier must not drop it.
        let signed_newer = reporter
            .sign(
                &ctx(contexts::DEVICE_ENROLLMENT),
                serde_json::json!({
                    "v": 1,
                    "identity": reporter.id(),
                    "agent_id": agent.agent_id,
                    "agent_public_key": crate::model::b64(agent.keypair.public_key_bytes()),
                    "label": "l",
                    "role": "primary",
                    "enrolled_at": 5,
                    "future": {"x": 1},
                }),
            )
            .unwrap();
        let enr2 = serde_json::to_value(&signed_newer).unwrap();
        verify_entry(&id, &doc, &enr2).unwrap();
    }

    #[test]
    fn bindings_are_enforced() {
        let reporter = reporter();
        let other = Identity::create("Other", daylight_protocol::IdentityKind::Outlet, 1).unwrap();
        let agent = FakeAgent::new();
        let stranger = FakeAgent::new();
        let (id, doc, enr) = entry_json(&reporter, &agent);

        // Written under a different agent's prefix than it names.
        assert!(matches!(
            verify_entry(&stranger.agent_id.0, &doc, &enr),
            Err(Error::Verify(_))
        ));
        // Enrollment under a different identity than the document.
        let (_, _, enr_other) = entry_json(&other, &agent);
        assert!(matches!(
            verify_entry(&id, &doc, &enr_other),
            Err(Error::Verify(_))
        ));
        // Tampered document (display name) — signature no longer matches.
        let mut bad_doc = doc.clone();
        bad_doc["record"]["display_name"] = serde_json::json!("Someone Else");
        assert!(matches!(
            verify_entry(&id, &bad_doc, &enr),
            Err(Error::Verify(_))
        ));
        // Tampered enrollment (label).
        let mut bad_enr = enr.clone();
        bad_enr["record"]["label"] = serde_json::json!("evil");
        assert!(matches!(
            verify_entry(&id, &doc, &bad_enr),
            Err(Error::Verify(_))
        ));
        // Malformed key.
        assert!(matches!(
            verify_entry("nope", &doc, &enr),
            Err(Error::Verify(_))
        ));
        // A source identity is never a directory entry.
        let source = Identity::create("s", daylight_protocol::IdentityKind::Source, 1).unwrap();
        let (sid, sdoc, senr) = entry_json(&source, &agent);
        assert!(matches!(
            verify_entry(&sid, &sdoc, &senr),
            Err(Error::Verify(_))
        ));
    }

    #[test]
    fn enrollment_key_layout() {
        let id = "ab".repeat(32);
        assert_eq!(enrollment_key(&id), format!("{id}/enrollment"));
    }
}
