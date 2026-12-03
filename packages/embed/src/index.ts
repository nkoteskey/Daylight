/**
 * @daylight/embed — verify a Daylight publication bundle offline and
 * render the chain rule. Zero framework; ships as an ES module
 * (`dist/index.js`) and an IIFE (`dist/embed.js`, global `Daylight`).
 */

export { parseJson, JsonNumber, JsonSyntaxError, isJsonObject, toPlain, type JsonValue } from "./json.js";
export { canonicalize, canonicalBytes, escapeString, CanonicalError, MAX_SAFE_INTEGER } from "./jcs.js";
export { contentHash, blake3Bytes, deriveKey, identityIdFor, fingerprint, isHex32, IDENTITY_ID_DOMAIN } from "./hash.js";
export { signingInput, isValidContext, contexts, ALL_CONTEXTS, DST_MAGIC, DST_NAMESPACE_TAG, type KnownContext } from "./dst.js";
export { b64encode, b64decode, toHex, fromHex, Base64Error } from "./base64.js";
export {
  verifySignedRecord,
  signerOf,
  canonicalJsonText,
  SIGNATURE_SCHEME,
  SIGNER_FIELDS,
  ML_DSA_65_PUBLIC_KEY_LEN,
  ML_DSA_65_SIGNATURE_LEN,
  type VerifyResult,
  type VerifiedRecord,
  type VerifyFailure,
  type VerifyErrorKind,
  type VerifyOptions,
  type SignerBinding,
} from "./verify.js";
export {
  compute,
  aggregate,
  asArray,
  bodyWordCount,
  emptyIdentityEvidence,
  constants,
  PILLARS,
  PILLAR_EXPLAIN,
  PILLAR_MAX,
  PILLAR_NAMES,
  PILLAR_SHORT_LABELS,
  type PillarKey,
  type Score,
  type VerificationReport,
  type MediaCheck,
  type CitationCheck,
  type EditCheck,
  type IdentityEvidence,
  type LayerStrength,
  type MediaRole,
  type EditReason,
  type CitationKind,
} from "./score.js";
export {
  verifyBundle,
  type BundleReport,
  type RecordReport,
  type BlobReport,
  type PublicationSummary,
  type IdentitySummary,
  type PillarFacts,
  type ContentRef,
} from "./bundle.js";
export {
  renderChainRule,
  ensureChainRuleStyles,
  chainRuleLabel,
  litCount,
  LIT_THRESHOLD,
  CHAIN_RULE_CSS,
  type ChainRuleHandle,
  type ChainRuleOptions,
  type ChainRuleScale,
  type ChainRuleTheme,
} from "./chain-rule.js";
export { mountEmbed, EMBED_CSS, type EmbedOptions, type EmbedHandle } from "./embed.js";
export { copy } from "./copy.js";

/** Package version, for the IIFE global. */
export const VERSION = "0.1.0";
