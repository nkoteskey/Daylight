/**
 * Reading filters + sort mode: the pure contract, kept dependency-free
 * (no React, no Shell, no screens) so `Shell.tsx` (which provides this
 * state) and `Feed.tsx` / `Settings.tsx` (which read and write it) can
 * both import it without a circular module dependency.
 *
 * Owner decision, 2026-09-13: evidence-ranked default
 * feed, zero-setup first run, filters in Settings.
 */
import { aggregate, type AttestationLayer, type PillarKey, type Theme } from "@daylight/ui";
import type { FeedItem, ReadingPrefs, SortMode, TopicView } from "../backend/Backend";

export interface FeedFilters {
  minScore: number;
  requiredPillars: PillarKey[];
  requiredLayers: AttestationLayer[];
  bondedOnly: boolean;
  /** Which identities are hidden this session. Derived from the
   *  block-lists Settings shows (`LocalState.block_lists`, which round-
   *  trip on their own); not itself one of the persisted `ReadingPrefs`
   *  fields (round 2 brief A1 lists exactly seven — this is not one of
   *  them), so it resets with the shell rather than surviving a restart. */
  blockedIdentityIds: string[];
  /** `evidence` (default, the Daylight Score) or `newest` (chronological). */
  sortMode: SortMode;
  /** The reader's last explicit topic-view choice; `null` is automatic
   *  (Feed picks "following" once ≥1 topic is followed). Persisted. */
  topicView: TopicView;
  /** The reader's chosen ground; persisted and applied on load. */
  theme: Theme;
  /** The reader dismissed the Score explainer under the feed header
   *  (ux-review-2026-10-31 §4). Persisted; not a filter, so neither
   *  `activeFilterCount` nor "Reset reading filters" touches it. */
  scoreExplainerDismissed: boolean;
}

export const DEFAULT_FILTERS: FeedFilters = { minScore: 0, requiredPillars: [], requiredLayers: [], bondedOnly: false, blockedIdentityIds: [], sortMode: "evidence", topicView: null, theme: "system", scoreExplainerDismissed: false };

/** Threshold for a "required" pillar: at least half lit. Shown in the formula. */
export const REQUIRED_PILLAR_MIN = 10;

/** A fixed starter set so the topic row is never empty on a quiet feed
 *  (A3: publications carry no topic tags yet, so this plus whatever the
 *  reader already follows is the whole chip set). Order is part of the
 *  contract (owner, 2026-09-13): the original six, then the two new ones. */
export const STARTER_TOPICS = ["rivers", "infrastructure", "housing", "technology", "health", "climate", "revelations", "politics"];

/** A reader-added topic's admission rule (B2): lowercase-trimmed, 1–32
 *  characters, letters/digits/spaces/hyphens only. Returns the normalised
 *  value to follow, or `null` when `raw` fails the rule. Dedup against
 *  the chip row is the caller's job (it knows the current chip set). */
export function normalizeTopic(raw: string): string | null {
  const v = raw.trim().toLowerCase();
  return /^[a-z0-9 -]{1,32}$/.test(v) ? v : null;
}

/** `f`'s persisted subset, in the shape the core stores. `blockedIdentityIds`
 *  is deliberately excluded (see the field doc on `FeedFilters`). */
export function prefsFromFilters(f: FeedFilters): ReadingPrefs {
  return {
    minScore: f.minScore,
    requiredPillars: f.requiredPillars,
    requiredLayers: f.requiredLayers,
    bondedOnly: f.bondedOnly,
    sortMode: f.sortMode,
    topicView: f.topicView,
    theme: f.theme,
    scoreExplainerDismissed: f.scoreExplainerDismissed,
  };
}

/** `p` widened back into a `FeedFilters`, with `blockedIdentityIds` reset
 *  to empty (session-only; see the field doc on `FeedFilters`). */
export function filtersFromPrefs(p: ReadingPrefs): FeedFilters {
  return {
    ...DEFAULT_FILTERS,
    minScore: p.minScore,
    requiredPillars: p.requiredPillars as PillarKey[],
    requiredLayers: p.requiredLayers as AttestationLayer[],
    bondedOnly: p.bondedOnly,
    sortMode: p.sortMode,
    topicView: p.topicView,
    theme: p.theme,
    scoreExplainerDismissed: p.scoreExplainerDismissed,
  };
}

/** Pure, so the formula shown is the code that runs. Hides from this reader only. */
export function applyFilters(items: FeedItem[], f: FeedFilters): FeedItem[] {
  return items.filter((it) => {
    if (aggregate(it.score) < f.minScore) return false;
    if (f.requiredPillars.some((p) => it.score[p] < REQUIRED_PILLAR_MIN)) return false;
    if (f.requiredLayers.some((l) => !it.bylines.some((b) => b.layers.includes(l)))) return false;
    if (f.bondedOnly && !it.bylines.some((b) => b.bonded)) return false;
    if (it.bylines.some((b) => f.blockedIdentityIds.includes(b.identityId))) return false;
    return true;
  });
}

/** How many of `f`'s admission filters are non-default. The sort mode is
 *  a display preference, not a filter, so it is not counted here. */
export function activeFilterCount(f: FeedFilters): number {
  return (f.minScore > 0 ? 1 : 0) + f.requiredPillars.length + f.requiredLayers.length + (f.bondedOnly ? 1 : 0) + f.blockedIdentityIds.length;
}

export function formula(f: FeedFilters): string {
  const parts = [`score ≥ ${f.minScore}`];
  if (f.requiredPillars.length) parts.push(...f.requiredPillars.map((p) => `${p} ≥ ${REQUIRED_PILLAR_MIN}`));
  if (f.requiredLayers.length) parts.push(...f.requiredLayers.map((l) => `byline has ${l}`));
  if (f.bondedOnly) parts.push("byline has bond");
  if (f.blockedIdentityIds.length) parts.push(`byline ∉ block-list (${f.blockedIdentityIds.length})`);
  // 2026-09-13 [OWNER] decision: default
  // order is the Daylight Score, descending — not chronological. This
  // line used to read "newest first (no ranking)".
  const order = f.sortMode === "newest" ? "newest first" : "evidence — Daylight Score, highest first";
  return `show if ${parts.join("\n   and ")}\norder: ${order}`;
}

/** Score descending, published date descending, ref for a total order —
 *  or, in `"newest"`, published date descending then ref. No boosts, no
 *  recency weighting beyond the tiebreak, no engagement signal of any
 *  kind. Mirrors `daylight_app_core::feed::rank` exactly so the Tauri and
 *  browser paths read the same. */
export function rank(items: FeedItem[], mode: SortMode): FeedItem[] {
  const copy = [...items];
  if (mode === "newest") {
    copy.sort((a, b) => b.publishedAt - a.publishedAt || a.ref.localeCompare(b.ref));
  } else {
    copy.sort((a, b) => aggregate(b.score) - aggregate(a.score) || b.publishedAt - a.publishedAt || a.ref.localeCompare(b.ref));
  }
  return copy;
}
