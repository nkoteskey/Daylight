/** Which tipping adapter applies (DESIGN_CONTRACT_TIPPING §iOS adapter). */
export function tipPlatform(): "ios" | "other" {
  if (typeof navigator === "undefined") return "other";
  const ua = navigator.userAgent || "";
  const iosUa = /iPhone|iPad|iPod/.test(ua);
  const iPadOs = navigator.platform === "MacIntel" && (navigator as Navigator & { maxTouchPoints?: number }).maxTouchPoints! > 1;
  return iosUa || iPadOs ? "ios" : "other";
}

/**
 * Whether a file the app saves in its exports folder can be opened outside
 * Daylight. On a phone the folder sits in the app's own storage, out of
 * reach until there is a share button (docs/PLAIN_WORDS.md, Still to come),
 * so a screen that promises "any text editor can open it" stays off there.
 */
export function savedFilesReachable(): boolean {
  if (typeof navigator === "undefined") return true;
  return tipPlatform() !== "ios" && !/Android/.test(navigator.userAgent || "");
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && (Boolean(window.__TAURI__) || Boolean(window.__TAURI_INTERNALS__));
}

/** Simple viewport check; the CSS breakpoint is the source of truth for layout. */
export function isNarrow(): boolean {
  return typeof window !== "undefined" && window.matchMedia ? window.matchMedia("(max-width: 767px)").matches : false;
}
