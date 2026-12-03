//! Interop test vectors for non-Rust verifiers (`packages/embed`).
//!
//! Prints one JSON document to stdout containing everything a foreign
//! implementation needs to prove it reproduces Daylight byte-for-byte:
//!
//! - RFC 8785 canonicalization cases (raw JSON text in, canonical text
//!   out, or `null` where Rust rejects the input);
//! - BLAKE3 content hashes and the `derive_key` identity-id derivation;
//! - the x0x external-signing DST byte layout;
//! - real ML-DSA-65 signatures made by `saorsa-pqc` over publication,
//!   attestation, challenge and identity-document records, with the
//!   canonical bytes, content hash and signer id Rust computed;
//! - negative cases (tampered record, substituted key, wrong context,
//!   corrupted signature bytes) with the error Rust reports;
//! - a publication bundle in the `daylight-publish::bundle` v1 shape
//!   (`{v, root, records, blobs}`) so a bundle verifier can be checked
//!   end to end offline.
//!
//! Regenerate with:
//!
//! ```text
//! cargo run -p daylight-identity --example vectors > packages/embed/test/vectors.json
//! ```
//!
//! Keys are fresh on every run (saorsa-pqc signs with the OS CSPRNG and
//! the hedged FIPS 204 variant), so the file changes every time; the
//! foreign tests must read every expectation from the file, never
//! hard-code one.

use daylight_identity::{
    four_word_address, identity_id_for, sign_record, verify_signed_json, ExpectedSigner, Identity,
    SigningKeypair, VerifyError,
};
use daylight_protocol::canonical::canonicalize_value;
use daylight_protocol::{
    contexts, ArticleBody, AttestationClaim, AutonomiAddress, Challenge, Citation, CitationKind,
    CitationTarget, ContentHash, ContentRef, EditBasis, EditReason, IdentityKind, LanguageTag,
    MediaItem, MediaRole, Publication, PublicationKind, SignedRecord, SigningContext,
    ATTESTATION_VERSION, CHALLENGE_VERSION, PUBLICATION_VERSION,
};
use serde::Serialize;
use serde_json::{json, Value};

const NOW: u64 = 1_757_030_400_000; // 2026-09-05T00:00:00Z

fn ctx(name: &str) -> SigningContext {
    SigningContext::new(name).expect("built-in contexts are valid")
}

fn b64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Canonical bytes of a signed record plus its content hash, as the
/// storage layer computes them.
fn stored<T: Serialize>(r: &SignedRecord<T>) -> (Vec<u8>, ContentHash) {
    let bytes = r.canonical_bytes().expect("canonical");
    let hash = ContentHash::of(&bytes);
    (bytes, hash)
}

/// A dev-store content ref: the address is the hash hex, exactly as
/// `daylight-storage`'s memory and dev-fs backends derive it.
fn dev_ref(hash: ContentHash) -> ContentRef {
    ContentRef {
        hash,
        address: Some(AutonomiAddress(hash.to_hex())),
    }
}

fn error_kind(e: &VerifyError) -> &'static str {
    match e {
        VerifyError::Canonical(_) => "canonical",
        VerifyError::UnsupportedScheme(_) => "unsupported_scheme",
        VerifyError::ContextMismatch { .. } => "context_mismatch",
        VerifyError::Key(_) => "malformed_key_or_signature",
        VerifyError::SignerMismatch { .. } => "signer_mismatch",
        VerifyError::DeviceKeyMismatch => "device_key_mismatch",
        VerifyError::BadSignature => "bad_signature",
        VerifyError::MissingField(_) => "missing_field",
        VerifyError::Malformed(_) => "malformed",
    }
}

/// One positive record vector: the signed JSON as a verifier receives
/// it, plus everything Rust derived from it.
fn record_vector<T: Serialize>(
    name: &str,
    context: &str,
    signer_field: &str,
    signed: &SignedRecord<T>,
) -> Value {
    let raw = serde_json::to_value(signed).expect("value");
    let record_canonical = canonicalize_value(&raw["record"]).expect("canonical");
    let (bytes, hash) = stored(signed);
    let pk = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(&signed.signature.public_key)
            .expect("b64")
    };
    let id = identity_id_for(&pk);
    json!({
        "name": name,
        "context": context,
        "signer_field": signer_field,
        "signed": raw,
        "record_canonical": String::from_utf8(record_canonical.clone()).expect("utf8"),
        "record_canonical_hex": hex::encode(&record_canonical),
        "signing_input_hex": hex::encode(ctx(context).signing_input(&record_canonical)),
        "signed_canonical": String::from_utf8(bytes).expect("utf8"),
        "content_hash": hash.to_hex(),
        "signer_id": id.to_hex(),
        "signer_fingerprint": id.fingerprint(),
        "expect": "valid",
    })
}

/// A negative vector: what Rust says when verifying `signed` as a record
/// of type `context` whose signer field is `expected_signer`.
fn negative_vector(
    name: &str,
    context: &str,
    signed: Value,
    expected_signer: &daylight_protocol::IdentityId,
    why: &str,
) -> Value {
    let result = verify_signed_json(
        &signed,
        &ctx(context),
        ExpectedSigner::Identity(expected_signer),
    );
    let err = result.expect_err("negative vectors must fail in Rust");
    json!({
        "name": name,
        "context": context,
        "signed": signed,
        "expected_signer": expected_signer.to_hex(),
        "why": why,
        "expect": "invalid",
        "rust_error": error_kind(&err),
        "rust_error_text": err.to_string(),
    })
}

fn canonical_cases() -> Value {
    // Raw JSON text in; what Rust's canonicalizer emits, or null where it
    // rejects the input. Ported from `daylight-protocol::canonical` tests
    // plus the number-literal edge cases a JS implementation must match.
    let inputs: &[(&str, &str)] = &[
        (
            "sorts_keys_and_strips_whitespace",
            r#"{"z": 1, "a": {"y": [1, 2, {"b": null, "a": true}], "x": "s"}}"#,
        ),
        (
            "rfc8785_key_order_is_utf16_not_utf8",
            "{\"\u{ff01}\": 1, \"\u{1f600}\": 2, \"a\": 3}",
        ),
        (
            "rfc8785_key_order_escaped_surrogates",
            r#"{"！": 1, "😀": 2, "a": 3}"#,
        ),
        (
            "rfc8785_appendix_style_escapes",
            r#"{"s": "\b\t\n\f\r\"\\/\u0001é€😀"}"#,
        ),
        (
            "escapes_all_controls_and_keeps_del_and_u2028",
            r#"{"s": "\u0001\u001f\u007f\u2028\u00e9\ud83d\ude00"}"#,
        ),
        ("integers_only", r#"{"n": 42, "m": -7, "z": 0}"#),
        ("float_with_zero_fraction_is_integer", r#"{"n": 1.0}"#),
        ("exponent_form_is_integer", r#"{"n": 1e2, "m": 0.5e1}"#),
        ("negative_zero_is_zero", r#"{"n": -0}"#),
        ("negative_zero_float_is_zero", r#"{"n": -0.0}"#),
        (
            "max_safe_integer_allowed",
            r#"{"n": 9007199254740992, "m": -9007199254740992}"#,
        ),
        ("fraction_rejected", r#"{"n": 1.5}"#),
        ("unsafe_integer_rejected", r#"{"n": 9007199254740993}"#),
        (
            "unsafe_negative_integer_rejected",
            r#"{"n": -9007199254740993}"#,
        ),
        (
            "huge_integer_rejected",
            r#"{"n": 123456789012345678901234567890}"#,
        ),
        ("huge_exponent_rejected", r#"{"n": 1e400}"#),
        ("empty_containers", r#"{"a": [], "b": {}, "c": ""}"#),
        (
            "nested_arrays_keep_order",
            r#"[3, [2, [1, {"b": 1, "a": 2}]], "x"]"#,
        ),
        ("duplicate_key_last_wins", r#"{"a": 1, "a": 2}"#),
        ("top_level_string", r#""hi \"there\"""#),
        ("top_level_true", "true"),
    ];
    Value::Array(
        inputs
            .iter()
            .map(|(name, text)| {
                // serde_json refuses some literals before canonicalization
                // (`1e400` is "number out of range"); either way the
                // record is rejected, which is all a foreign verifier
                // must reproduce.
                let parsed: Result<Value, _> = serde_json::from_str(text);
                let parse_error = parsed.is_err();
                let canonical = parsed.ok().and_then(|value| {
                    canonicalize_value(&value)
                        .ok()
                        .map(|b| String::from_utf8(b).expect("utf8"))
                });
                json!({
                    "name": name,
                    "input": text,
                    "canonical": canonical,
                    "parse_error": parse_error,
                })
            })
            .collect(),
    )
}

fn main() {
    // --- Identities -------------------------------------------------------
    let anika = Identity::create("Anika Sharma", IdentityKind::Reporter, NOW).expect("identity");
    let outlet = Identity::create("East Review", IdentityKind::Outlet, NOW).expect("identity");
    let reader = Identity::create("R. Mehta", IdentityKind::Reporter, NOW).expect("identity");
    let mallory = SigningKeypair::generate().expect("keypair");

    let anika_pk = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(anika.signing_public_key_b64())
            .expect("b64")
    };

    // --- Blobs ------------------------------------------------------------
    let media_bytes = vec![1u8; 1000];
    let manifest_bytes = b"manifest".to_vec();
    let media_ref = dev_ref(ContentHash::of(&media_bytes));
    let manifest_ref = dev_ref(ContentHash::of(&manifest_bytes));

    // --- Publication v1 ---------------------------------------------------
    // Mirrors the `daylight-publish` test article: 500 words, one primary
    // media item with an (unverifiable) manifest, one URL citation. The
    // Rust test asserts capture 0, storage 20, edits 20, citations 7 for
    // exactly this shape; a bundle verifier must reproduce that.
    let body_v1 = "word ".repeat(500);
    let citation = Citation {
        claim: "Surveys stopped in 2021".into(),
        target: CitationTarget::Url {
            url: "https://example.gov/bro".into(),
            archived: None,
        },
        kind: CitationKind::DirectPrimary,
    };
    let v1 = Publication {
        authorship: None,
        v: PUBLICATION_VERSION,
        author: anika.id(),
        byline: vec![anika.id()],
        title: "The river that disappeared from the maps".into(),
        summary: Some(
            "Forty-one boatmen, one channel shift, five years of missing surveys.".into(),
        ),
        body: ArticleBody::Markdown {
            content: body_v1.trim_end().to_string(),
        },
        media: vec![MediaItem {
            apple_credential: None,
            attestation: None,
            reference: None,
            content: media_ref.clone(),
            mime: "image/jpeg".into(),
            bytes: media_bytes.len() as u64,
            c2pa_manifest: Some(manifest_ref.clone()),
            role: MediaRole::Primary,
            caption: Some("The dry channel at Haridwar, March 2026.".into()),
        }],
        citations: vec![citation.clone()],
        language: LanguageTag("en".into()),
        translation_of: None,
        edit: None,
        published_at: NOW,
        tip_split: None,
        kind: PublicationKind::Article,
    };
    let v1_signed = anika
        .sign(&ctx(contexts::PUBLICATION), v1.clone())
        .expect("sign");
    let (_, v1_hash) = stored(&v1_signed);

    // --- Publication v2: a disclosed correction -----------------------
    let v2 = Publication {
        edit: Some(EditBasis {
            previous: dev_ref(v1_hash),
            reason: EditReason::Correction,
            note: "Corrected the survey start year from 2020 to 2021.".into(),
        }),
        published_at: NOW + 3_600_000,
        body: ArticleBody::Markdown {
            content: format!("{}corrected.", "word ".repeat(499)),
        },
        ..v1.clone()
    };
    let v2_signed = anika.sign(&ctx(contexts::PUBLICATION), v2).expect("sign");
    let (_, v2_hash) = stored(&v2_signed);

    // --- Attestation: the outlet endorses Anika ----------------------
    let attestation = outlet
        .attest(
            anika.id(),
            AttestationClaim::OutletEndorsement {
                role: "staff reporter".into(),
            },
            NOW,
            Some(NOW + 31_536_000_000),
        )
        .expect("attest");
    assert_eq!(attestation.record.v, ATTESTATION_VERSION);

    // --- Challenge: a reader objects to one claim in v2 ----------------
    let challenge = reader
        .sign(
            &ctx(contexts::CHALLENGE),
            Challenge {
                v: CHALLENGE_VERSION,
                challenger: reader.id(),
                publication: dev_ref(v2_hash),
                claim_index: Some(0),
                quote: "Surveys stopped in 2021".into(),
                basis: "The BRO annual report lists a 2022 survey.".into(),
                citations: vec![Citation {
                    claim: "A survey ran in 2022".into(),
                    target: CitationTarget::Url {
                        url: "https://example.gov/bro/annual-2022".into(),
                        archived: None,
                    },
                    kind: CitationKind::DirectPrimary,
                }],
                filed_at: NOW + 7_200_000,
            },
        )
        .expect("sign");

    // --- A record with a field this build does not know --------------
    // Signed as received; a verifier that re-serialises a narrower struct
    // would wrongly reject it (ADR-0004).
    let future = anika
        .sign(
            &ctx(contexts::ATTESTATION),
            json!({
                "v": 1,
                "subject": anika.id().to_hex(),
                "issuer": anika.id().to_hex(),
                "claim": {"layer": "domain_verified", "domain": "eastreview.example"},
                "issued_at": NOW,
                "future_field": {"x": [1, 2], "y": "\u{2028}"}
            }),
        )
        .expect("sign");

    // --- Positive vectors ---------------------------------------------
    let records = vec![
        record_vector(
            "identity_document_anika",
            contexts::IDENTITY_DOCUMENT,
            "id",
            anika.document(),
        ),
        record_vector(
            "identity_document_outlet",
            contexts::IDENTITY_DOCUMENT,
            "id",
            outlet.document(),
        ),
        record_vector(
            "publication_v1",
            contexts::PUBLICATION,
            "author",
            &v1_signed,
        ),
        record_vector(
            "publication_v2_correction",
            contexts::PUBLICATION,
            "author",
            &v2_signed,
        ),
        record_vector(
            "attestation_outlet_endorsement",
            contexts::ATTESTATION,
            "issuer",
            &attestation,
        ),
        record_vector("challenge", contexts::CHALLENGE, "challenger", &challenge),
        record_vector(
            "attestation_with_unknown_field",
            contexts::ATTESTATION,
            "issuer",
            &future,
        ),
    ];

    // --- Negative vectors ---------------------------------------------
    let v1_raw = serde_json::to_value(&v1_signed).expect("value");

    let mut tampered = v1_raw.clone();
    tampered["record"]["title"] = json!("The river that never existed");

    let mut whitespace_only = v1_raw.clone();
    whitespace_only["record"]["body"]["content"] = json!(format!("{} ", body_v1.trim_end()));

    let forged = sign_record(&mallory, &ctx(contexts::PUBLICATION), v1.clone()).expect("sign");
    let forged_raw = serde_json::to_value(&forged).expect("value");

    let wrong_ctx = anika
        .sign(&ctx(contexts::ATTESTATION), v1.clone())
        .expect("sign");
    let wrong_ctx_raw = serde_json::to_value(&wrong_ctx).expect("value");

    let mut corrupted = v1_raw.clone();
    {
        use base64::Engine;
        let e = base64::engine::general_purpose::STANDARD;
        let mut sig = e
            .decode(corrupted["signature"]["signature"].as_str().expect("str"))
            .expect("b64");
        sig[100] ^= 0x01;
        corrupted["signature"]["signature"] = json!(e.encode(sig));
    }

    let mut truncated = v1_raw.clone();
    {
        use base64::Engine;
        let e = base64::engine::general_purpose::STANDARD;
        let mut sig = e
            .decode(truncated["signature"]["signature"].as_str().expect("str"))
            .expect("b64");
        sig.truncate(3000);
        truncated["signature"]["signature"] = json!(e.encode(sig));
    }

    let mut bad_scheme = v1_raw.clone();
    bad_scheme["signature"]["scheme"] = json!("daylight.sig.v0.ed25519");

    let mut swapped_author = v1_raw.clone();
    swapped_author["record"]["author"] = json!(reader.id().to_hex());

    let negatives = vec![
        negative_vector(
            "tampered_title",
            contexts::PUBLICATION,
            tampered,
            &anika.id(),
            "record.title changed after signing",
        ),
        negative_vector(
            "trailing_whitespace_in_body",
            contexts::PUBLICATION,
            whitespace_only,
            &anika.id(),
            "one trailing space appended to the body; canonical bytes differ",
        ),
        negative_vector(
            "key_substitution",
            contexts::PUBLICATION,
            forged_raw,
            &anika.id(),
            "re-signed by another key while keeping Anika as author",
        ),
        negative_vector(
            "wrong_context",
            contexts::PUBLICATION,
            wrong_ctx_raw,
            &anika.id(),
            "signed under daylight.attestation.v1 but presented as a publication",
        ),
        negative_vector(
            "corrupted_signature_byte",
            contexts::PUBLICATION,
            corrupted,
            &anika.id(),
            "one bit flipped in the signature bytes",
        ),
        negative_vector(
            "truncated_signature",
            contexts::PUBLICATION,
            truncated,
            &anika.id(),
            "signature is 3000 bytes, not 3309",
        ),
        negative_vector(
            "unsupported_scheme",
            contexts::PUBLICATION,
            bad_scheme,
            &anika.id(),
            "scheme string is not daylight.sig.v1.ml-dsa-65",
        ),
        negative_vector(
            "author_field_swapped",
            contexts::PUBLICATION,
            swapped_author.clone(),
            &reader.id(),
            "record.author names another identity; the key derives to Anika (signer mismatch before math)",
        ),
    ];

    // --- Bundle -------------------------------------------------------
    // `daylight-publish::bundle` v1: the root is the publication the
    // bundle is about (here the head of its edit chain); records are raw
    // signed JSON of the kinds `parse_any` reads (the attestation stays
    // out so `daylight bundle verify` accepts this bundle too); blobs are
    // base64 keyed by BLAKE3 hex.
    let bundle = json!({
        "v": 1,
        "root": v2_hash.to_hex(),
        "records": [
            serde_json::to_value(anika.document()).expect("value"),
            serde_json::to_value(outlet.document()).expect("value"),
            v1_raw,
            serde_json::to_value(&v2_signed).expect("value"),
            serde_json::to_value(&challenge).expect("value"),
        ],
        "blobs": {
            media_ref.hash.to_hex(): b64(&media_bytes),
            manifest_ref.hash.to_hex(): b64(&manifest_bytes),
        }
    });

    // What `daylight-publish::verify` + `daylight-score::compute` give for
    // the head of this bundle, derived by hand from the same formulas the
    // Rust unit tests pin (see `daylight-publish` lib tests).
    let bundle_expected = json!({
        "head": v2_hash.to_hex(),
        "thread_root": v1_hash.to_hex(),
        "versions": 2,
        "author": anika.id().to_hex(),
        "report": {
            "signature_valid": true,
            "body_words": 500,
            "refs_total": 4,
            "refs_resolved": 4,
            "edits": [{"reason": "correction", "link_intact": true}],
            "media": [{"bytes": 1000, "role": "primary", "manifest_present": true, "manifest_verified": null, "content_resolved": true}],
            "citations": [{"kind": "direct_primary", "target_resolved": null, "self_citation": false}],
            "identity": {"reporter_layers": [], "named_source_best": []}
        },
        "score": {"capture": 0, "storage": 20, "identity": 0, "edits": 20, "citations": 7},
        "aggregate": 47,
    });

    let out = json!({
        "generated_by": "cargo run -p daylight-identity --example vectors",
        "scheme": daylight_protocol::SIGNATURE_SCHEME,
        "ml_dsa_variant": "FIPS 204 final, pure (non-prehash) ML-DSA-65, hedged, empty context (saorsa-pqc 0.5.1 -> fips204 try_sign_with_rng(OsRng, msg, b\"\"))",
        "identity_id_domain": daylight_identity::id::IDENTITY_ID_DOMAIN,
        "contexts": contexts::ALL,
        "identities": {
            "anika": {
                "public_key": anika.signing_public_key_b64(),
                "public_key_hex": hex::encode(&anika_pk),
                "identity_id": anika.id().to_hex(),
                "fingerprint": anika.id().fingerprint(),
                "four_word_address": four_word_address(&anika.id()),
                "display_name": "Anika Sharma",
            },
            "outlet": {
                "public_key": outlet.signing_public_key_b64(),
                "identity_id": outlet.id().to_hex(),
                "fingerprint": outlet.id().fingerprint(),
                "four_word_address": four_word_address(&outlet.id()),
                "display_name": "East Review",
            },
            "reader": {
                "public_key": reader.signing_public_key_b64(),
                "identity_id": reader.id().to_hex(),
                "fingerprint": reader.id().fingerprint(),
                "four_word_address": four_word_address(&reader.id()),
                "display_name": "R. Mehta",
            },
            "mallory": {
                "public_key": b64(mallory.public_key_bytes()),
                "identity_id": identity_id_for(mallory.public_key_bytes()).to_hex(),
            }
        },
        "canonical_cases": canonical_cases(),
        "hash_cases": [
            {"name": "empty", "input_utf8": "", "blake3": ContentHash::of(b"").to_hex()},
            {"name": "daylight", "input_utf8": "daylight", "blake3": ContentHash::of(b"daylight").to_hex()},
            {"name": "manifest_blob", "input_utf8": "manifest", "blake3": manifest_ref.hash.to_hex()},
            {"name": "media_blob_1000x01", "input_b64": b64(&media_bytes), "blake3": media_ref.hash.to_hex()},
        ],
        "derive_key_cases": [
            {
                "name": "identity_id_anika",
                "context": daylight_identity::id::IDENTITY_ID_DOMAIN,
                "material_b64": anika.signing_public_key_b64(),
                "derived_hex": anika.id().to_hex(),
            },
            {
                "name": "identity_id_all_sevens",
                "context": daylight_identity::id::IDENTITY_ID_DOMAIN,
                "material_b64": b64(&[7u8; 1952]),
                "derived_hex": identity_id_for(&[7u8; 1952]).to_hex(),
            },
            {
                "name": "derive_key_short_material",
                "context": "daylight.identity-id.v1",
                "material_b64": b64(b"abc"),
                "derived_hex": hex::encode(blake3::derive_key("daylight.identity-id.v1", b"abc")),
            }
        ],
        "dst_cases": [
            {
                "name": "publication_empty_object",
                "context": contexts::PUBLICATION,
                "payload_utf8": "{}",
                "signing_input_hex": hex::encode(ctx(contexts::PUBLICATION).signing_input(b"{}")),
            },
            {
                "name": "short_context",
                "context": "a",
                "payload_utf8": "x",
                "signing_input_hex": hex::encode(ctx("a").signing_input(b"x")),
            },
            {
                "name": "max_length_context",
                "context": &"z".repeat(64),
                "payload_utf8": "",
                "signing_input_hex": hex::encode(ctx(&"z".repeat(64)).signing_input(b"")),
            }
        ],
        "records": records,
        "negatives": negatives,
        "bundle": bundle,
        "bundle_expected": bundle_expected,
    });

    println!(
        "{}",
        serde_json::to_string_pretty(&out).expect("serializable")
    );
}
