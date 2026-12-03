// Loads test/vectors.json through the strict parser so number literals
// reach the canonicalizer exactly as Rust saw them. Regenerate the file
// with: cargo run -p daylight-identity --example vectors > test/vectors.json
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseJson, toPlain, isJsonObject, type JsonValue } from "../src/json.js";

/** Package-relative path that also works under jsdom, where import.meta.url is http:. */
export function packagePath(...parts: string[]): string {
  const here = import.meta.url.startsWith("file:") ? join(fileURLToPath(import.meta.url), "..", "..") : process.cwd();
  return join(here, ...parts);
}

export const vectorsText = readFileSync(packagePath("test", "vectors.json"), "utf8");
export const vectorsTree = parseJson(vectorsText);
if (!isJsonObject(vectorsTree)) throw new Error("vectors.json is not an object");

export interface RecordVector {
  name: string;
  context: string;
  signer_field: string;
  signed: unknown;
  record_canonical: string;
  record_canonical_hex: string;
  signing_input_hex: string;
  signed_canonical: string;
  content_hash: string;
  signer_id: string;
  signer_fingerprint: string;
}
export interface NegativeVector {
  name: string;
  context: string;
  signed: unknown;
  expected_signer: string;
  why: string;
  rust_error: string;
  rust_error_text: string;
}
export interface Vectors {
  scheme: string;
  ml_dsa_variant: string;
  identity_id_domain: string;
  contexts: string[];
  identities: Record<string, { public_key: string; identity_id: string; fingerprint?: string; four_word_address?: string; display_name?: string }>;
  canonical_cases: Array<{ name: string; input: string; canonical: string | null; parse_error: boolean }>;
  hash_cases: Array<{ name: string; input_utf8?: string; input_b64?: string; blake3: string }>;
  derive_key_cases: Array<{ name: string; context: string; material_b64: string; derived_hex: string }>;
  dst_cases: Array<{ name: string; context: string; payload_utf8: string; signing_input_hex: string }>;
  records: RecordVector[];
  negatives: NegativeVector[];
  bundle: { v: number; root: string; records: unknown[]; blobs: Record<string, string> };
  bundle_expected: {
    head: string;
    thread_root: string;
    versions: number;
    author: string;
    report: unknown;
    score: { capture: number; storage: number; identity: number; edits: number; citations: number };
    aggregate: number;
  };
}

export const vectors = toPlain(vectorsTree) as Vectors;

/** The JsonValue subtree (numbers as source text) for a path like ["records", 0, "signed"]. */
export function tree(...path: Array<string | number>): JsonValue {
  let cur: JsonValue = vectorsTree;
  for (const p of path) {
    if (typeof p === "number") {
      if (!Array.isArray(cur)) throw new Error(`not an array at ${p}`);
      cur = cur[p]!;
    } else {
      if (!isJsonObject(cur)) throw new Error(`not an object at ${p}`);
      cur = cur[p]!;
    }
  }
  return cur;
}
