//! # daylight-protocol
//!
//! The vocabulary every Daylight participant agrees on: the records that
//! get signed and stored, how they are canonicalized (RFC 8785), how they
//! are hashed (BLAKE3), and the byte layout a signature covers.
//!
//! This crate is deliberately inert: no I/O, no async, no cryptographic
//! operations. `daylight-identity` signs and verifies; `daylight-storage`
//! stores; `daylight-x0x` talks to the mesh. Anything that needs to read
//! or emit Daylight records (a reader app, a web embed, a Google Docs
//! add-on's Rust core, a verifier CLI) depends only on this crate.
//!
//! ## The chain in types
//!
//! | Pillar | Record(s) |
//! |---|---|
//! | Capture Provenance | [`MediaItem::c2pa_manifest`], [`MediaItem::apple_credential`], [`MediaItem::reference`] |
//! | Storage Integrity | [`ContentRef`] (hash + Autonomi address) |
//! | Identity Verification | [`IdentityDocument`], [`DeviceEnrollment`], [`Attestation`] |
//! | Edit Integrity | [`Publication::edit`] → [`EditBasis`] chain |
//! | Citation Density | [`Citation`] |
//!
//! Beside the chain, the discourse records ([`Challenge`], [`Response`],
//! [`Forecast`], [`ForecastResolution`]) and the accountability records
//! ([`Bond`], [`SlashProof`]) are facts shown next to the Score, never
//! inputs to it.
//!
//! ## Signing
//!
//! `signature = ML-DSA-65( DST(context, canonical_json(record)) )` where
//! `DST` is the x0x external-signing layout (see [`signing`]). The same
//! layout serves identity keys (in-process) and device keys (via x0xd's
//! `/agent/sign`), so one verifier handles both.

#![forbid(unsafe_code)]

pub mod accountability;
pub mod canonical;
pub mod capture;
pub mod discourse;
pub mod hash;
pub mod records;
pub mod signing;

pub use accountability::*;
pub use canonical::{to_canonical_bytes, CanonicalError};
pub use capture::*;
pub use discourse::*;
pub use hash::ContentHash;
pub use records::*;
pub use signing::{contexts, Signature, SignedRecord, SigningContext, SIGNATURE_SCHEME};

impl<T: serde::Serialize> SignedRecord<T> {
    /// Canonical bytes of the whole signed record; hashing these gives
    /// the record's [`ContentHash`].
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, CanonicalError> {
        to_canonical_bytes(self)
    }

    /// The content hash of this signed record.
    pub fn content_hash(&self) -> Result<ContentHash, CanonicalError> {
        Ok(ContentHash::of(&self.canonical_bytes()?))
    }
}
