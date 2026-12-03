/** Deterministic fake 32-byte ids for fixture records. Not real hashes. */
export function fakeHash(label: string): string {
  // FNV-1a over the label, expanded to 64 hex chars by re-hashing with a counter.
  let out = "";
  for (let round = 0; out.length < 64; round++) {
    let h = 0x811c9dc5;
    const s = `${label}#${round}`;
    for (let i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    out += h.toString(16).padStart(8, "0");
  }
  return out.slice(0, 64);
}

export function fingerprint(hex: string): string {
  return `${hex.slice(0, 4)} · ${hex.slice(4, 8)} · ${hex.slice(8, 12)} · ${hex.slice(12, 16)}`;
}

export const ms = (iso: string) => Date.parse(iso);
