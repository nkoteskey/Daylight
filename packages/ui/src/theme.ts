/**
 * Theme handling and token constants. The CSS custom properties in
 * `tokens.css` are the source of truth (copied verbatim from
 * docs/design/daylight/project/tokens.css); the values here exist for the
 * rare place that needs a colour in JS (canvas, SVG export) and must stay in
 * sync with that file.
 */

export type Theme = "dark" | "light" | "system";

export const tokens = {
  amberPale: "#FFE9B3",
  amberBright: "#F4B860",
  amber: "#E89A3C",
  amberDeep: "#C77A28",
  amberEmber: "#8A4A14",
  bgDeep: "#0A0E1A",
  bgWarm: "#14151F",
  bgHaze: "#2D2419",
  bgElev: "#161A26",
  inkCream: "#E8E4D9",
  inkMuted: "#9DA0AD",
  inkFaint: "#6B6E7A",
  rule: "#2A2F3C",
  ruleFaint: "#1C2030",
  paper: "#FAF7F0",
  paper2: "#F2EDE0",
  inkDeep: "#0F1623",
  inkMid: "#4A4F5C",
  inkSoft: "#7A7E8A",
  rulePaper: "#DCD6C7",
  /** Chain-rule dim base (predawn haze), night / paper. */
  dimNight: "#2A2118",
  dimPaper: "#EADFC6",
} as const;

export const fonts = {
  display: "'Source Serif 4', 'Source Serif Pro', Georgia, 'Times New Roman', serif",
  body: "'Source Sans 3', 'Source Sans Pro', -apple-system, BlinkMacSystemFont, 'Helvetica Neue', sans-serif",
  sans: "'Source Sans 3', 'Source Sans Pro', -apple-system, BlinkMacSystemFont, 'Helvetica Neue', sans-serif",
  mono: "'JetBrains Mono', 'Berkeley Mono', ui-monospace, Menlo, Consolas, monospace",
} as const;

/** Google Fonts stylesheet URL for the three families (DESIGN_BRIEF §Typography). */
export const FONTS_HREF =
  "https://fonts.googleapis.com/css2?family=Source+Serif+4:ital,opsz,wght@0,8..60,200..900;1,8..60,200..900&family=Inter+Tight:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap";

const ATTR = "data-theme";

/** Apply a theme to the document root. `system` removes the attribute so
 * `prefers-color-scheme` decides. */
export function setTheme(theme: Theme, root: HTMLElement | null = typeof document !== "undefined" ? document.documentElement : null): void {
  if (!root) return;
  if (theme === "system") root.removeAttribute(ATTR);
  else root.setAttribute(ATTR, theme);
}

export function getTheme(root: HTMLElement | null = typeof document !== "undefined" ? document.documentElement : null): Theme {
  const v = root?.getAttribute(ATTR);
  return v === "dark" || v === "light" ? v : "system";
}

/** Whether the resolved theme is dark, honouring the attribute and the OS. */
export function isDark(): boolean {
  if (typeof document === "undefined") return true;
  const t = getTheme();
  if (t !== "system") return t === "dark";
  if (typeof window === "undefined" || !window.matchMedia) return true;
  return !window.matchMedia("(prefers-color-scheme: light)").matches;
}
