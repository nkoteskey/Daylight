import type { MouseEvent, ReactNode } from "react";
import { isTauri } from "../lib/platform";

/**
 * Open a page outside Daylight in the system browser.
 *
 * Inside the Tauri shell a plain `<a target="_blank">` does nothing on
 * iOS (WKWebView has no second window to open it in), so links that
 * leave the app go through the opener plugin (`opener:allow-open-url`
 * in `src-tauri/capabilities/default.json`). In a plain browser the
 * anchor works as written. The reader never fetches these pages itself
 * (ADR-0020 §5): the system browser does, when the reader taps.
 */
export async function openExternal(url: string): Promise<void> {
  if (isTauri()) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

/** Where a record's link should send a person, and what to call it. */
export interface LinkTarget {
  /** The page a person can read. `null` when the record has no real link (sample data). */
  href: string | null;
  /** Short name of the place, e.g. "Congress.gov" or "House vote 145". */
  label: string;
}

/**
 * Name a link by where it goes, so a reader knows before tapping.
 *
 * House roll calls are stored as the Clerk's XML (the primary source the
 * record hashes); a person is sent to the Clerk's page for the same vote,
 * which shows the same tally in words. The record itself is unchanged.
 */
export function linkTarget(url: string): LinkTarget {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return { href: null, label: "no link" };
  }
  const host = u.hostname.replace(/^www\./, "");
  if (host.endsWith(".invalid") || host === "example.com") return { href: null, label: "sample, no link" };
  const house = /^\/evs\/(\d{4})\/roll(\d+)\.xml$/i.exec(u.pathname);
  if (host === "clerk.house.gov" && house) {
    const n = Number(house[2]);
    return { href: `https://clerk.house.gov/Votes/${house[1]}${n}`, label: `House vote ${n}` };
  }
  const senate = /vote_\d+_\d+_0*(\d+)\.(?:htm|xml)$/i.exec(u.pathname);
  if (host === "senate.gov" && senate) return { href: url, label: `Senate vote ${senate[1]}` };
  const names: Record<string, string> = {
    "congress.gov": "Congress.gov",
    "api.congress.gov": "Congress.gov",
    "govinfo.gov": "GovInfo",
    "cbo.gov": "CBO",
    "fec.gov": "FEC",
    "api.open.fec.gov": "FEC",
    "clerk.house.gov": "House Clerk",
    "senate.gov": "Senate.gov",
    "lda.senate.gov": "Lobbying filings",
  };
  return { href: url, label: names[host] ?? host };
}

/**
 * A link that leaves Daylight. Its text defaults to the name of the place
 * it opens ("Congress.gov", "House vote 145"); a record with no real link
 * shows that in words instead of an underline that goes nowhere.
 */
export function ExternalLink({ url, children, className = "dl-extlink" }: { url: string; children?: ReactNode; className?: string }) {
  const t = linkTarget(url);
  if (!t.href) return <span className="dl-small dl-muted">({t.label})</span>;
  const href = t.href;
  const onClick = (e: MouseEvent<HTMLAnchorElement>) => {
    if (!isTauri()) return;
    e.preventDefault();
    void openExternal(href);
  };
  return (
    <a className={className} href={href} target="_blank" rel="noreferrer" onClick={onClick}>
      {children ?? t.label}
      <span className="dl-visually-hidden"> (opens outside Daylight)</span>
    </a>
  );
}
