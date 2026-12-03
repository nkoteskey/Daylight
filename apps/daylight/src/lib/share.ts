/**
 * "Check this" share helpers (NORTH_STAR §A11 item 4). The Rust side is
 * `src-tauri/src/share.rs`; keep the id rule and the frame layout in step
 * with it.
 */
import type { SharedMedia } from "../backend/Backend";

const UUID = /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/;

/** Whether `id` is a canonical UUID, the only share id the shell accepts. */
export function isShareId(id: string | null | undefined): id is string {
  return typeof id === "string" && UUID.test(id);
}

/**
 * Decode the raw `take_shared_media` response: a 4-byte big-endian length,
 * `{mime, name, ext}` as UTF-8 JSON, then the original file bytes untouched.
 */
export function decodeSharedFrame(body: ArrayBuffer | Uint8Array): SharedMedia {
  const buf = body instanceof Uint8Array ? body : new Uint8Array(body);
  if (buf.byteLength < 4) throw new Error("the shared image arrived incomplete");
  const len = new DataView(buf.buffer, buf.byteOffset, buf.byteLength).getUint32(0, false);
  if (4 + len > buf.byteLength) throw new Error("the shared image arrived incomplete");
  const meta = JSON.parse(new TextDecoder().decode(buf.subarray(4, 4 + len))) as { mime?: string; name?: string };
  return { mime: meta.mime ?? "", name: meta.name ?? "", bytes: buf.subarray(4 + len) };
}
