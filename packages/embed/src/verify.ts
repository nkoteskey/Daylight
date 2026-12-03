/**
 * Verifying one signed Daylight record, mirroring
 * `daylight_identity::sign::verify_signed_json` plus the per-type signer
 * binding of `daylight_publish::signed::parse_any`.
 *
 * Checks, in the Rust order:
 *
 * 1. `signature.scheme` is `daylight.sig.v1.ml-dsa-65`;
 * 2. `signature.context` is the context this record type requires
 *    (cross-type replay is refused before any math);
 * 3. the embedded public key is 1952 bytes and **derives to the record's
 *    own signer field** (`author`, `issuer`, `challenger`, `resolver`,
 *    `funder`, `id`, `identity`) — a record cannot claim one signer and
 *    carry another's key;
 * 4. the signature is 3309 bytes and verifies under ML-DSA-65 over
 *    `DST(context, JCS(record))`, canonicalized from the JSON **as
 *    received** (ADR-0004), never from a re-serialized struct.
 *
 * ML-DSA-65 is `@noble/post-quantum`'s FIPS 204 final, pure (non-prehash)
 * variant with an empty context string — the same message formatting
 * `saorsa-pqc` (via `fips204::try_sign_with_rng(_, msg, b"")`) produces.
 * Hedged vs deterministic signing does not affect verification.
 */

import { ml_dsa65 } from "@noble/post-quantum/ml-dsa.js";
import { b64decode } from "./base64.js";
import { signingInput, contexts } from "./dst.js";
import { contentHash, identityIdFor, isHex32 } from "./hash.js";
import { CanonicalError, canonicalBytes, canonicalize } from "./jcs.js";
import { JsonNumber, isJsonObject, parseJson, toPlain, type JsonValue } from "./json.js";

/** Scheme identifier carried on every Daylight signature. */
export const SIGNATURE_SCHEME = "daylight.sig.v1.ml-dsa-65";
/** Byte length of an ML-DSA-65 public key. */
export const ML_DSA_65_PUBLIC_KEY_LEN = 1952;
/** Byte length of an ML-DSA-65 signature. */
export const ML_DSA_65_SIGNATURE_LEN = 3309;

/** Failure kinds, one per `daylight_identity::VerifyError` variant. */
export type VerifyErrorKind =
  | "canonical"
  | "unsupported_scheme"
  | "context_mismatch"
  | "malformed_key_or_signature"
  | "signer_mismatch"
  | "device_key_mismatch"
  | "bad_signature"
  | "missing_field"
  | "malformed";

/** How the embedded key was bound to a signer. */
export type SignerBinding =
  /** The key derives to the record's signer field. */
  | "identity"
  /** A device countersignature: the key equalled the expected device key. */
  | "device-key"
  /** No binding could be checked (unknown record type, or a device key with no enrollment given). */
  | "unbound";

/** The record kinds this verifier knows, keyed by signing context. */
export const SIGNER_FIELDS: Readonly<Record<string, string | null>> = {
  [contexts.PUBLICATION]: "author",
  [contexts.IDENTITY_DOCUMENT]: "id",
  [contexts.DEVICE_ENROLLMENT]: "identity",
  [contexts.ATTESTATION]: "issuer",
  [contexts.REVOCATION]: "issuer",
  [contexts.CHALLENGE]: "challenger",
  [contexts.RESPONSE]: "author",
  [contexts.FORECAST]: "author",
  [contexts.FORECAST_RESOLUTION]: "resolver",
  [contexts.BOND]: "funder",
  [contexts.SLASH_PROOF]: "challenger",
  [contexts.KEY_ROTATION]: "from_identity",
  [contexts.INTAKE_INVITE]: "recipient",
  [contexts.CONTENT_CLAIM]: "claimant",
  [contexts.ASSET_ATTESTATION]: "attester",
  [contexts.WITNESS_RECEIPT]: "witness",
  [contexts.DEVICE_COUNTERSIGN]: null,
  [contexts.INTAKE_ENVELOPE]: null,
};

/** A record that passed every check. */
export interface VerifiedRecord {
  ok: true;
  /** The signing context, which names the record type. */
  context: string;
  /** Identity id (64 hex) derived from the embedded key. */
  signerId: string;
  /** The embedded ML-DSA-65 public key. */
  publicKey: Uint8Array;
  /** How the key was bound to the record's signer field. */
  binding: SignerBinding;
  /** The signer field that was bound, when one exists for this type. */
  signerField: string | null;
  /** BLAKE3 of the canonical form of the whole signed record — its content hash. */
  contentHash: string;
  /** Canonical JSON of `record` (the bytes under the signature). */
  recordCanonical: string;
  /** The `record` member as plain JS data. */
  record: Record<string, unknown>;
  /** The whole signed record as parsed, numbers with source text intact. */
  raw: { [key: string]: JsonValue };
}

/** A record that failed. `error` names the first check that failed. */
export interface VerifyFailure {
  ok: false;
  error: VerifyErrorKind;
  message: string;
}

/** Result of {@link verifySignedRecord}. */
export type VerifyResult = VerifiedRecord | VerifyFailure;

/** Options for {@link verifySignedRecord}. */
export interface VerifyOptions {
  /**
   * Require this context. Default: the context named by the record's own
   * signature, which is then bound per {@link SIGNER_FIELDS}.
   */
  expectedContext?: string;
  /** Require the embedded key to derive to this identity id (64 hex). */
  expectedSigner?: string;
  /** For device countersignatures: the enrolled device's public key. */
  expectedDeviceKey?: Uint8Array;
}

function fail(error: VerifyErrorKind, message: string): VerifyFailure {
  return { ok: false, error, message };
}

function str(v: JsonValue | undefined): string | undefined {
  return typeof v === "string" ? v : undefined;
}

/**
 * Verify a signed record given as JSON text or an already-parsed
 * {@link JsonValue} (from `parseJson`, so number literals are intact).
 */
export function verifySignedRecord(input: string | JsonValue, opts: VerifyOptions = {}): VerifyResult {
  let raw: JsonValue;
  if (typeof input === "string") {
    try {
      raw = parseJson(input);
    } catch (e) {
      return fail("malformed", `not JSON: ${(e as Error).message}`);
    }
  } else {
    raw = input;
  }
  if (!isJsonObject(raw)) return fail("malformed", "signed record is not a JSON object");
  const recordValue = raw["record"];
  if (recordValue === undefined) return fail("missing_field", 'signed record JSON missing field "record"');
  const sig = raw["signature"];
  if (sig === undefined) return fail("missing_field", 'signed record JSON missing field "signature"');
  if (!isJsonObject(sig)) return fail("malformed", "signature is not an object");

  const scheme = str(sig["scheme"]);
  const context = str(sig["context"]);
  const publicKeyB64 = str(sig["public_key"]);
  const signatureB64 = str(sig["signature"]);
  if (scheme === undefined || context === undefined || publicKeyB64 === undefined || signatureB64 === undefined) {
    return fail("malformed", "signature must carry scheme, context, public_key and signature strings");
  }

  // Canonical bytes of the record as received (Rust canonicalizes before
  // looking at the signature, so a record with an unsafe number reports
  // `canonical` whatever else is wrong with it).
  let payload: Uint8Array;
  let recordCanonical: string;
  try {
    recordCanonical = canonicalize(recordValue);
    payload = new TextEncoder().encode(recordCanonical);
  } catch (e) {
    if (e instanceof CanonicalError) return fail("canonical", `canonicalize: ${e.message}`);
    throw e;
  }

  // 1. scheme
  if (scheme !== SIGNATURE_SCHEME) return fail("unsupported_scheme", `unsupported signature scheme ${JSON.stringify(scheme)}`);

  // 2. context
  const expectedContext = opts.expectedContext ?? context;
  if (context !== expectedContext) {
    return fail("context_mismatch", `signature context ${JSON.stringify(context)} does not match expected ${JSON.stringify(expectedContext)}`);
  }

  // 3. key and signer binding
  let publicKey: Uint8Array;
  try {
    publicKey = b64decode(publicKeyB64, "signature.public_key");
  } catch (e) {
    return fail("malformed_key_or_signature", `malformed signature.public_key: ${(e as Error).message}`);
  }
  if (publicKey.length !== ML_DSA_65_PUBLIC_KEY_LEN) {
    return fail("malformed_key_or_signature", `malformed ml-dsa-65 public key: expected ${ML_DSA_65_PUBLIC_KEY_LEN} bytes, got ${publicKey.length}`);
  }
  const signerId = identityIdFor(publicKey);

  if (opts.expectedSigner !== undefined && opts.expectedSigner !== signerId) {
    return fail("signer_mismatch", `signer mismatch: signature carries key for ${signerId}, expected ${opts.expectedSigner}`);
  }

  const signerField = SIGNER_FIELDS[context] ?? null;
  let binding: SignerBinding = "unbound";
  if (signerField !== null) {
    if (!isJsonObject(recordValue)) return fail("malformed", "record is not an object");
    const claimed = recordValue[signerField];
    if (!isHex32(claimed)) return fail("malformed", `record.${signerField} is not a 64-hex identity id`);
    if (claimed !== signerId) {
      return fail("signer_mismatch", `signer mismatch: signature carries key for ${signerId}, expected ${claimed} (record.${signerField})`);
    }
    binding = "identity";
    if (context === contexts.PUBLICATION) {
      const byline = recordValue["byline"];
      if (!Array.isArray(byline) || !byline.includes(claimed)) return fail("malformed", "author is not in the byline");
    }
    if (context === contexts.IDENTITY_DOCUMENT && recordValue["signing_public_key"] !== publicKeyB64) {
      return fail("malformed", "identity document's signing_public_key is not the key that signed it");
    }
  } else if (context === contexts.DEVICE_COUNTERSIGN && opts.expectedDeviceKey !== undefined) {
    const k = opts.expectedDeviceKey;
    if (k.length !== publicKey.length || !k.every((b, i) => b === publicKey[i])) return fail("device_key_mismatch", "device key mismatch");
    binding = "device-key";
  }

  // 4. signature bytes and the math
  let signature: Uint8Array;
  try {
    signature = b64decode(signatureB64, "signature.signature");
  } catch (e) {
    return fail("malformed_key_or_signature", `malformed signature.signature: ${(e as Error).message}`);
  }
  if (signature.length !== ML_DSA_65_SIGNATURE_LEN) {
    return fail("malformed_key_or_signature", `malformed ml-dsa-65 signature: expected ${ML_DSA_65_SIGNATURE_LEN} bytes, got ${signature.length}`);
  }
  const msg = signingInput(context, payload);
  let valid = false;
  try {
    // FIPS 204 pure ML-DSA-65, empty context (noble's default).
    valid = ml_dsa65.verify(signature, msg, publicKey);
  } catch (e) {
    return fail("malformed_key_or_signature", `ml-dsa-65: ${(e as Error).message}`);
  }
  if (!valid) return fail("bad_signature", "signature does not verify");

  let hash: string;
  try {
    hash = contentHash(canonicalBytes(raw));
  } catch (e) {
    return fail("canonical", `canonicalize: ${(e as Error).message}`);
  }
  const record = (isJsonObject(recordValue) ? toPlain(recordValue) : { value: toPlain(recordValue) }) as Record<string, unknown>;
  return {
    ok: true,
    context,
    signerId,
    publicKey,
    binding,
    signerField,
    contentHash: hash,
    recordCanonical,
    record,
    raw,
  };
}

/** The identity id the embedded key of a signed record derives to, without verifying. */
export function signerOf(signed: JsonValue): string | undefined {
  if (!isJsonObject(signed)) return undefined;
  const sig = signed["signature"];
  const pk = isJsonObject(sig) ? str(sig["public_key"]) : undefined;
  if (pk === undefined) return undefined;
  try {
    const bytes = b64decode(pk);
    return bytes.length === ML_DSA_65_PUBLIC_KEY_LEN ? identityIdFor(bytes) : undefined;
  } catch {
    return undefined;
  }
}

/** Convenience: parse and canonicalize a JSON text, throwing on defects. */
export function canonicalJsonText(text: string): string {
  return canonicalize(parseJson(text));
}

export { JsonNumber };
