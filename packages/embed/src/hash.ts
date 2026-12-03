/**
 * Content hashing and identity-id derivation, matching
 * `daylight_protocol::ContentHash::of` (BLAKE3 of the bytes, 64 lowercase
 * hex) and `daylight_identity::identity_id_for`
 * (`blake3::derive_key("daylight.identity-id.v1", public_key)`).
 */

import { blake3 } from "@noble/hashes/blake3.js";
import { toHex } from "./base64.js";

/** Domain string of the identity-id derivation. Part of the v1 contract. */
export const IDENTITY_ID_DOMAIN = "daylight.identity-id.v1";

/** BLAKE3 digest, 32 bytes. */
export function blake3Bytes(bytes: Uint8Array): Uint8Array {
  return blake3(bytes);
}

/** `ContentHash::of(bytes).to_hex()`. */
export function contentHash(bytes: Uint8Array): string {
  return toHex(blake3(bytes));
}

/** BLAKE3 `derive_key(context, material)`, 32 bytes. */
export function deriveKey(context: string, material: Uint8Array): Uint8Array {
  return blake3(material, { context: new TextEncoder().encode(context) });
}

/** The identity id (64 hex) for an ML-DSA-65 public key. */
export function identityIdFor(publicKey: Uint8Array): string {
  return toHex(deriveKey(IDENTITY_ID_DOMAIN, publicKey));
}

/**
 * The human-verification fingerprint of an id: the first 16 hex characters
 * in four groups, `4f9c · b21e · 8a30 · ee04` (`IdentityId::fingerprint`).
 * Display only.
 */
export function fingerprint(idHex: string): string {
  return `${idHex.slice(0, 4)} · ${idHex.slice(4, 8)} · ${idHex.slice(8, 12)} · ${idHex.slice(12, 16)}`;
}

/** True for a well-formed 64-hex id or hash. */
export function isHex32(s: unknown): s is string {
  return typeof s === "string" && /^[0-9a-f]{64}$/.test(s);
}
