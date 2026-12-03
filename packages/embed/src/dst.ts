/**
 * The x0x external-signing DST (x0x ADR-0054), the one signing-input
 * layout for every Daylight signature (`daylight_protocol::signing`):
 *
 * ```text
 * [0xF0] || "x0x.external-agent-sign.v1" || u32be(len(context)) || context || payload
 * ```
 */

/** Reserved leading byte of the external-signing namespace. */
export const DST_NAMESPACE_TAG = 0xf0;
/** Magic pinning the layout. */
export const DST_MAGIC = "x0x.external-agent-sign.v1";

/** Per-record-type signing contexts (`daylight_protocol::contexts`). */
export const contexts = {
  PUBLICATION: "daylight.publication.v1",
  IDENTITY_DOCUMENT: "daylight.identity-document.v1",
  DEVICE_ENROLLMENT: "daylight.device-enrollment.v1",
  ATTESTATION: "daylight.attestation.v1",
  REVOCATION: "daylight.revocation.v1",
  DEVICE_COUNTERSIGN: "daylight.device-countersign.v1",
  CHALLENGE: "daylight.challenge.v1",
  RESPONSE: "daylight.response.v1",
  FORECAST: "daylight.forecast.v1",
  FORECAST_RESOLUTION: "daylight.forecast-resolution.v1",
  BOND: "daylight.bond.v1",
  SLASH_PROOF: "daylight.slash-proof.v1",
  INTAKE_ENVELOPE: "daylight.intake-envelope.v1",
  INTAKE_INVITE: "daylight.intake-invite.v1",
  KEY_ROTATION: "daylight.key-rotation.v1",
  CONTENT_CLAIM: "daylight.content-claim.v1",
  ASSET_ATTESTATION: "daylight.asset-attestation.v1",
  WITNESS_RECEIPT: "daylight.witness-receipt.v1",
} as const;

/** A known signing context string. */
export type KnownContext = (typeof contexts)[keyof typeof contexts];

/** Every known context, for exhaustiveness checks. */
export const ALL_CONTEXTS: readonly string[] = Object.values(contexts);

/** x0xd's context grammar: `[a-z0-9._-]{1,64}`. */
export function isValidContext(ctx: string): boolean {
  return /^[a-z0-9._-]{1,64}$/.test(ctx);
}

/** Build the signing input for `payload` under `context`. */
export function signingInput(context: string, payload: Uint8Array): Uint8Array {
  if (!isValidContext(context)) throw new Error(`signing context must match [a-z0-9._-]{1,64}, got ${JSON.stringify(context)}`);
  const magic = new TextEncoder().encode(DST_MAGIC);
  const ctx = new TextEncoder().encode(context);
  const out = new Uint8Array(1 + magic.length + 4 + ctx.length + payload.length);
  let o = 0;
  out[o++] = DST_NAMESPACE_TAG;
  out.set(magic, o);
  o += magic.length;
  out[o++] = (ctx.length >>> 24) & 255;
  out[o++] = (ctx.length >>> 16) & 255;
  out[o++] = (ctx.length >>> 8) & 255;
  out[o++] = ctx.length & 255;
  out.set(ctx, o);
  o += ctx.length;
  out.set(payload, o);
  return out;
}
