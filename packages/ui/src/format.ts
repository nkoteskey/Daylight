/** Small formatting helpers shared by the components. */

export function formatDate(ms: number): string {
  const d = new Date(ms);
  const y = d.getUTCFullYear();
  const m = String(d.getUTCMonth() + 1).padStart(2, "0");
  const day = String(d.getUTCDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function formatDateTime(ms: number): string {
  const d = new Date(ms);
  const hh = String(d.getUTCHours()).padStart(2, "0");
  const mm = String(d.getUTCMinutes()).padStart(2, "0");
  return `${formatDate(ms)} · ${hh}:${mm} UTC`;
}

/** Minor units (6 decimals for USDC) → "$5,000". */
export function formatMinor(minor: number, asset: string): string {
  const major = minor / 1_000_000;
  const s = major.toLocaleString("en-US", { maximumFractionDigits: 2 });
  return asset === "USDC" ? `$${s}` : `${s} ${asset}`;
}

/** Abbreviate a 64-hex content hash as `9f2a · 7c81 · 4d10 · c41e`. */
export function shortHash(hex: string): string {
  const h = hex.replace(/^0x/, "");
  if (h.length < 16) return h;
  return `${h.slice(0, 4)} · ${h.slice(4, 8)} · ${h.slice(8, 12)} · ${h.slice(12, 16)}`;
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}
