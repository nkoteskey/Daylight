import { NavLink, Outlet as RouterOutlet, Link, useLocation } from "react-router-dom";
import { setTheme } from "@daylight/ui";
import { useBackend } from "../backend";
import { useAsync } from "./useAsync";
import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import type { Whoami } from "../backend/Backend";
import { DEFAULT_FILTERS, filtersFromPrefs, prefsFromFilters, type FeedFilters } from "../lib/feedFilters";
import { PublishIdentityDialog } from "./PublishFlows";

const WhoamiCtx = createContext<{ whoami: Whoami | undefined; reload: () => void }>({ whoami: undefined, reload: () => {} });
export const useWhoami = () => useContext(WhoamiCtx);

/** Reading filters, the sort mode, the topic-view lens and the theme
 *  (round 2 A3): lives above the `<Outlet>` so Feed and Settings share
 *  one value, seeded from — and written through to — the core's
 *  `ReadingPrefs` (never the browser; ADR-0005). */
const FiltersCtx = createContext<{ filters: FeedFilters; setFilters: (f: FeedFilters) => void }>({
  filters: DEFAULT_FILTERS,
  setFilters: () => {},
});
export const useFeedFilters = () => useContext(FiltersCtx);

/** Coalesce rapid changes (a dragged slider) into one write; flushed
 *  immediately on unmount so nothing in the last window is lost (A3). */
const PERSIST_DEBOUNCE_MS = 250;

/** Which paths light each primary tab (UX review 2026-10-31 §2). A prefix
 *  ending in "/" matches everything under it; otherwise the path itself
 *  and its children. */
const TAB_ROUTES = {
  read: ["/feed", "/article/", "/ledger/"],
  check: ["/check"],
  // The Civic list, and every bill page under it. `/bill/` redirects.
  civic: ["/civic", "/measure/", "/bill/"],
  newsroom: ["/desk", "/inbox", "/attestations", "/outlet"],
  you: ["/settings"],
} as const;
type Tab = keyof typeof TAB_ROUTES;

const onTab = (pathname: string, tab: Tab) =>
  TAB_ROUTES[tab].some((p) => (p.endsWith("/") ? pathname.startsWith(p) : pathname === p || pathname.startsWith(`${p}/`)));

/** Masthead + role-gated nav (ADR-0008: reporter affordances only when an
 *  identity exists). Four tabs for everyone and Newsroom for reporters; on a
 *  phone the same tabs become a bottom bar (UX review 2026-10-31 §2). */
export function Shell() {
  const backend = useBackend();
  const { data: whoami, reload } = useAsync(() => backend.whoami(), []);
  const [filters, setFiltersState] = useState<FeedFilters | null>(null);
  const [publishing, setPublishing] = useState(false);
  const writeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingWrite = useRef<ReturnType<typeof prefsFromFilters> | null>(null);

  // Load reading prefs once on mount, before the feed renders: show
  // nothing rather than defaults-then-flash (A3).
  useEffect(() => {
    let live = true;
    backend
      .readingPrefs()
      .then((prefs) => {
        if (live) setFiltersState(filtersFromPrefs(prefs));
      })
      .catch(() => {
        // A failed load must never leave the app blank: fall back to
        // defaults (sim review 2026-09-13, MAJOR-2).
        if (live) setFiltersState(DEFAULT_FILTERS);
      });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [backend]);

  // The theme is a DOM-level effect, not just data: apply it whenever
  // the loaded/edited value changes (Settings' theme picker writes into
  // `filters` the same way every other reading pref does).
  useEffect(() => {
    if (filters) setTheme(filters.theme);
  }, [filters?.theme]);

  // Flush a pending debounced write if the shell itself unmounts (e.g.
  // navigating away mid-drag never loses the last value).
  useEffect(() => {
    const flush = () => {
      if (writeTimer.current) {
        clearTimeout(writeTimer.current);
        writeTimer.current = null;
        if (pendingWrite.current) backend.setReadingPrefs(pendingWrite.current);
      }
    };
    // iOS never unmounts React on background/kill — flush on pagehide too.
    window.addEventListener("pagehide", flush);
    return () => {
      window.removeEventListener("pagehide", flush);
      flush();
    };
  }, [backend]);

  const setFilters = useCallback(
    (f: FeedFilters) => {
      setFiltersState(f);
      pendingWrite.current = prefsFromFilters(f);
      if (writeTimer.current) clearTimeout(writeTimer.current);
      writeTimer.current = setTimeout(() => {
        writeTimer.current = null;
        const toWrite = pendingWrite.current;
        pendingWrite.current = null;
        if (toWrite) backend.setReadingPrefs(toWrite);
      }, PERSIST_DEBOUNCE_MS);
    },
    [backend],
  );

  const reporter = Boolean(whoami?.identity);
  const manages = whoami?.manages;
  const { pathname } = useLocation();
  const tab = (key: Tab, to: string, label: string) => (
    <Link to={to} aria-current={onTab(pathname, key) ? "page" : undefined}>
      {label}
    </Link>
  );

  if (!filters) return null;

  return (
    <WhoamiCtx.Provider value={{ whoami, reload }}>
      <FiltersCtx.Provider value={{ filters, setFilters }}>
        <div className="app">
          <header className="masthead">
            <Link to="/feed" className="masthead__wordmark">
              daylight
            </Link>
            <nav className="masthead__nav" aria-label="Primary">
              {tab("read", "/feed", "Read")}
              {tab("check", "/check", "Check")}
              {tab("civic", "/civic", "Civic")}
              {reporter && tab("newsroom", "/desk", "Newsroom")}
              {tab("you", "/settings", "You")}
            </nav>
            <div className="masthead__right">
              {!reporter && (
                <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setPublishing(true)}>
                  Publish
                </button>
              )}
              {/* Only what needs attention: "Offline" when the network is down. The
                  connection count lives in Settings → Diagnostics (UX review §2). */}
              <div className="masthead__status" aria-live="polite">
                {whoami?.identity && <div className="masthead__who">{whoami.identity.displayName}</div>}
                {whoami && !whoami.mesh.connected && <div className="masthead__offline">Offline</div>}
              </div>
            </div>
          </header>
          {reporter && onTab(pathname, "newsroom") && (
            <nav className="subnav" aria-label="Newsroom">
              <NavLink to="/desk">Desk</NavLink>
              <NavLink to="/inbox">Inbox</NavLink>
              <NavLink to="/attestations">Identity checks</NavLink>
              {manages && <NavLink to="/outlet">{manages.kind === "institution" ? "Institution" : "Outlet"}</NavLink>}
            </nav>
          )}
          {whoami?.source === "fixture" && (
            <div className="banner" role="note">
              <b>Example data</b>
              The stories, people, outlets and records on these screens are made up so you can try Daylight. None of them are real.
            </div>
          )}
          <main>
            <RouterOutlet />
          </main>
        </div>
        {publishing && (
          <PublishIdentityDialog
            onClose={() => setPublishing(false)}
            onCreated={() => {
              setPublishing(false);
              reload();
            }}
          />
        )}
      </FiltersCtx.Provider>
    </WhoamiCtx.Provider>
  );
}
