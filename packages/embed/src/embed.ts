/**
 * `mountEmbed`: fetch or take a bundle, verify it offline in the browser,
 * and render the chain rule with a byline block — the `packages/embed`
 * surface of `docs/PRODUCT_PLAN.md` §3.3 ("verify anywhere").
 *
 * The byline shows each identity's display name (only when a verified
 * identity document for it is in the bundle) and its fingerprint. The
 * four-word address is **not** shown: producing it needs the
 * `four-word-networking` wordlist and encoder, which the embed does not
 * carry (seam: see the package README; production target is a wordlist
 * module pinned to the same encoder version as x0xd).
 */

import { verifyBundle, type BundleReport } from "./bundle.js";
import { renderChainRule, type ChainRuleHandle, type ChainRuleScale, type ChainRuleTheme } from "./chain-rule.js";
import { copy } from "./copy.js";
import type { JsonValue } from "./json.js";

/** Options for {@link mountEmbed}. Exactly one of `bundleUrl` / `bundleJson`. */
export interface EmbedOptions {
  /** URL of a bundle JSON to fetch (same-origin or CORS-enabled). */
  bundleUrl?: string;
  /** Bundle JSON text, or a parsed value from `parseJson`. */
  bundleJson?: string | JsonValue;
  /** Chain-rule scale; default `inline`. */
  scale?: ChainRuleScale;
  /** Colour scheme; default `auto`. */
  theme?: ChainRuleTheme;
  /** Show the title above the byline (default true). */
  showTitle?: boolean;
  /** Show the version history under the rule (default true). */
  showHistory?: boolean;
  /** Custom fetch, for tests and non-browser hosts. */
  fetch?: (url: string) => Promise<{ ok: boolean; status: number; text(): Promise<string> }>;
  /** Date formatting for byline and history; default `toLocaleDateString`. */
  formatDate?: (unixMillis: number) => string;
}

/** What {@link mountEmbed} resolves to. */
export interface EmbedHandle {
  readonly el: HTMLElement;
  readonly report: BundleReport;
  readonly chain: ChainRuleHandle | null;
  destroy(): void;
}

const EMBED_STYLE_ID = "dl-embed-style";

/** The embed's own stylesheet (byline block, status, history). */
export const EMBED_CSS = `
.dl-embed{display:grid;gap:10px;font-family:var(--dl-ff-body,'Source Serif 4',Georgia,serif);color:inherit;min-width:0}
.dl-embed__title{font-family:var(--dl-ff-body,'Source Serif 4',Georgia,serif);font-size:22px;line-height:1.2;font-weight:400;margin:0}
.dl-embed__byline{font-family:'Source Sans 3','Source Sans Pro',-apple-system,BlinkMacSystemFont,'Helvetica Neue',sans-serif;font-size:14px;line-height:1.4;display:flex;flex-wrap:wrap;gap:4px 12px;align-items:baseline;margin:0;padding:0;list-style:none}
.dl-embed__name{font-weight:500}
.dl-embed__fp{font-family:'JetBrains Mono',ui-monospace,Menlo,Consolas,monospace;font-size:14px;letter-spacing:0}
.dl-embed__status,.dl-embed__problems{font-family:'Source Sans 3','Source Sans Pro',-apple-system,BlinkMacSystemFont,'Helvetica Neue',sans-serif;font-size:14px;line-height:1.5;margin:0}
.dl-embed__problems{padding-left:16px}
.dl-embed__history{font-family:'Source Sans 3','Source Sans Pro',-apple-system,BlinkMacSystemFont,'Helvetica Neue',sans-serif;font-size:14px;line-height:1.5}
.dl-embed__history summary{cursor:pointer;font-size:14px;font-weight:500}
.dl-embed__history ol{margin:6px 0 0;padding-left:18px;display:grid;gap:4px}
.dl-embed__history code{font-family:'JetBrains Mono',ui-monospace,Menlo,Consolas,monospace;font-size:14px}
`;

function ensureEmbedStyles(el: HTMLElement): void {
  const root = el.getRootNode();
  const host: ParentNode = root instanceof ShadowRoot ? root : el.ownerDocument.head;
  if (host.querySelector(`#${EMBED_STYLE_ID}`)) return;
  const style = el.ownerDocument.createElement("style");
  style.id = EMBED_STYLE_ID;
  style.textContent = EMBED_CSS;
  host.appendChild(style);
}

/** Mount the embed into `el`. Resolves once the bundle is verified and rendered. */
export async function mountEmbed(el: HTMLElement, opts: EmbedOptions): Promise<EmbedHandle> {
  const doc = el.ownerDocument;
  ensureEmbedStyles(el);
  el.classList.add("dl-embed");
  el.replaceChildren();
  const loading = doc.createElement("p");
  loading.className = "dl-embed__status";
  loading.textContent = copy.loading;
  el.appendChild(loading);

  let input: string | JsonValue;
  if (opts.bundleJson !== undefined) {
    input = opts.bundleJson;
  } else if (opts.bundleUrl !== undefined) {
    const f = opts.fetch ?? ((u: string) => fetch(u));
    try {
      const res = await f(opts.bundleUrl);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      input = await res.text();
    } catch (e) {
      loading.textContent = copy.fetchFailed((e as Error).message);
      const report = verifyBundle("");
      return { el, report, chain: null, destroy: () => el.replaceChildren() };
    }
  } else {
    throw new Error("mountEmbed: pass bundleUrl or bundleJson");
  }

  const report = verifyBundle(input);
  el.replaceChildren();
  const fmt = opts.formatDate ?? ((ms: number) => new Date(ms).toLocaleDateString(undefined, { year: "numeric", month: "long", day: "numeric" }));

  const head = report.presented;
  if (head && (opts.showTitle ?? true)) {
    const h = doc.createElement("h3");
    h.className = "dl-embed__title";
    h.textContent = head.title;
    el.appendChild(h);
  }

  if (head) {
    const byline = doc.createElement("ul");
    byline.className = "dl-embed__byline";
    byline.setAttribute("aria-label", "Byline");
    for (const id of head.byline) {
      const li = doc.createElement("li");
      const ident = report.identities[id];
      const name = doc.createElement("span");
      name.className = "dl-embed__name";
      name.textContent = ident?.documentVerified && ident.displayName ? ident.displayName : copy.unnamed;
      const fp = doc.createElement("code");
      fp.className = "dl-embed__fp";
      fp.textContent = ident?.fingerprint ?? id.slice(0, 16);
      fp.title = copy.fingerprintNote;
      fp.dataset["dlGap"] = "four-word-address";
      li.append(name, doc.createTextNode(" "), fp);
      byline.appendChild(li);
    }
    const when = doc.createElement("li");
    when.textContent = fmt(head.publishedAt);
    byline.appendChild(when);
    el.appendChild(byline);
  }

  let chain: ChainRuleHandle | null = null;
  if (report.report) {
    const chainEl = doc.createElement("div");
    el.appendChild(chainEl);
    const chainOpts: Parameters<typeof renderChainRule>[2] = { pillarFacts: report.pillarFacts };
    if (opts.scale) chainOpts.scale = opts.scale;
    if (opts.theme) chainOpts.theme = opts.theme;
    chain = renderChainRule(chainEl, report.score, chainOpts);
  }

  const status = doc.createElement("p");
  status.className = "dl-embed__status";
  const okRecords = report.records.filter((r) => r.ok).length;
  const okBlobs = report.blobs.filter((b) => b.ok).length;
  const parts = [report.ok ? copy.verifiedOffline(okRecords, okBlobs) : copy.notVerified];
  const allVersions = [...report.laterVersions].reverse().concat(report.versions);
  if (head && report.versions.length > 0) {
    parts.push(copy.version(report.versions.length, allVersions.length));
    if (head.edit) parts.push(copy.edited(head.edit.reason, fmt(head.publishedAt)));
  }
  status.textContent = parts.join(" · ");
  el.appendChild(status);

  if (report.problems.length > 0) {
    const ul = doc.createElement("ul");
    ul.className = "dl-embed__problems";
    for (const p of report.problems) {
      const li = doc.createElement("li");
      li.textContent = p;
      ul.appendChild(li);
    }
    el.appendChild(ul);
  }

  if (head && (opts.showHistory ?? true) && allVersions.length > 1) {
    const details = doc.createElement("details");
    details.className = "dl-embed__history";
    const summary = doc.createElement("summary");
    summary.textContent = copy.historyHeading(allVersions.length);
    const ol = doc.createElement("ol");
    ol.setAttribute("reversed", "");
    for (const v of allVersions) {
      const li = doc.createElement("li");
      if (v.contentHash === head.contentHash) li.setAttribute("aria-current", "true");
      const code = doc.createElement("code");
      code.textContent = v.contentHash.slice(0, 16);
      li.append(doc.createTextNode(`${fmt(v.publishedAt)} — ${v.edit ? `${v.edit.reason}: ${v.edit.note}` : copy.firstPublication} `), code);
      ol.appendChild(li);
    }
    details.append(summary, ol);
    el.appendChild(details);
  }

  return {
    el,
    report,
    chain,
    destroy() {
      chain?.destroy();
      el.replaceChildren();
      el.classList.remove("dl-embed");
    },
  };
}
