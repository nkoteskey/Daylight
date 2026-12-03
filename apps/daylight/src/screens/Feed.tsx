import { useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { ChainRule, formatDate } from "@daylight/ui";
import { useBackend } from "../backend";
import type { SubscriptionKind } from "../backend/Backend";
import { useAsync } from "../components/useAsync";
import { useFeedFilters } from "../components/Shell";
import { activeFilterCount, applyFilters, DEFAULT_FILTERS, formula, normalizeTopic, rank, REQUIRED_PILLAR_MIN, STARTER_TOPICS, type FeedFilters } from "../lib/feedFilters";

// Re-exported so existing imports (`../screens/Feed`) and vitest keep
// working; the pure contract itself lives in `lib/feedFilters.ts` to
// avoid a circular import with `components/Shell.tsx`, which provides it.
export { activeFilterCount, applyFilters, DEFAULT_FILTERS, formula, rank, REQUIRED_PILLAR_MIN, STARTER_TOPICS };
export type { FeedFilters };

/** Why a story is in the feed, when it is not from the open network. */
const VIA_LABEL: Record<SubscriptionKind, string> = {
  identity: "From a reporter you follow",
  outlet: "From an outlet you follow",
  rss: "From a feed you added",
  topic: "From a topic you follow",
};

export function Feed() {
  const backend = useBackend();
  const { filters, setFilters } = useFeedFilters();
  const { data, error, loading, reload } = useAsync(() => backend.openFeed(filters.sortMode), [filters.sortMode]);
  const [addingTopic, setAddingTopic] = useState(false);
  const [topicInput, setTopicInput] = useState("");
  const [topicError, setTopicError] = useState<string | null>(null);
  const topicField = useRef<HTMLInputElement>(null);
  // Bring the inline field into view when it opens (optional call: jsdom
  // has no scrollIntoView — sim review N1).
  useEffect(() => {
    if (addingTopic) topicField.current?.scrollIntoView?.({ inline: "end", block: "nearest" });
  }, [addingTopic]);

  const filtered = useMemo(() => (data ? applyFilters(data.items, filters) : []), [data, filters]);
  const hiddenByFilters = data ? data.items.length - filtered.length : 0;

  const followedTopics = useMemo(() => new Set((data?.subscriptions ?? []).filter((s) => s.kind === "topic").map((s) => s.target.toLowerCase())), [data]);
  // The reader's last explicit choice (persisted, A3); automatic once
  // ≥1 topic is followed if they have never chosen.
  // A persisted "following" cannot outlive the topics it was about: with
  // nothing followed the lens is always Everything (sim review 2026-09-13,
  // BLOCKER-1 — the saved lens emptied the feed and hid its own control).
  const topicView = followedTopics.size > 0 ? (filters.topicView ?? "following") : "everything";
  const lensed = topicView === "following" ? filtered.filter((it) => it.via !== "network") : filtered;
  const hiddenByLens = filtered.length - lensed.length;
  // Forget a saved lens once nothing is followed, so following a topic
  // later starts from the automatic default (sim review N6).
  useEffect(() => {
    if (data && followedTopics.size === 0 && filters.topicView !== null) setFilters({ ...filters, topicView: null });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data, followedTopics.size]);
  const visible = useMemo(() => rank(lensed, filters.sortMode), [lensed, filters.sortMode]);

  const chips = useMemo(() => {
    const set = new Set(STARTER_TOPICS);
    for (const t of followedTopics) set.add(t);
    return Array.from(set);
  }, [followedTopics]);

  const toggleTopic = (topic: string) => {
    const existing = data?.subscriptions.find((s) => s.kind === "topic" && s.target.toLowerCase() === topic);
    if (existing) backend.removeSubscription(existing.id).then(reload);
    else backend.addSubscription({ kind: "topic", target: topic }).then(reload);
  };

  // B2: "+ Topic" — submit follows it immediately (the existing
  // `addSubscription` seam), so it appears as a chip and persists the
  // same way any other subscription does; invalid or duplicate input is
  // silently rejected and the field stays open for a correction.
  const submitTopic = () => {
    const topic = normalizeTopic(topicInput);
    if (!topic) {
      setTopicError("Letters, digits, spaces and hyphens — up to 32 characters.");
      return;
    }
    if (chips.includes(topic)) {
      setTopicError(followedTopics.has(topic) ? "You already follow that topic." : "That topic is already in the row — tap it to follow.");
      return;
    }
    backend.addSubscription({ kind: "topic", target: topic }).then(reload);
    setTopicInput("");
    setTopicError(null);
    setAddingTopic(false);
  };
  const cancelTopic = () => {
    setTopicInput("");
    setTopicError(null);
    setAddingTopic(false);
  };

  const activeFilters = activeFilterCount(filters);

  return (
    <div className="page">
      <div className="page__head">
        <div className="dl-eyebrow">Top stories</div>
        <h1 className="page__title page__title--feed">Stories with the most evidence, first.</h1>
        <p>
          {filters.sortMode === "newest"
            ? "Newest first, as you chose. Each story still shows how much of its record was checked. "
            : "Sorted by how much of each story's record was checked, never by clicks or popularity. "}
          You can change this in <Link to="/settings">Reading filters</Link>; they are all off to start.
        </p>
        {/* ux-review-2026-10-31 §4: one line, shown until dismissed; not an onboarding screen. */}
        {!filters.scoreExplainerDismissed && (
          <div className="feed-explainer">
            <p>
              Each story carries a five-link evidence chain: capture, storage, identity, edits, citations. Open a story to see every link. Daylight
              never says a story is true.
            </p>
            <button type="button" className="dl-btn" onClick={() => setFilters({ ...filters, scoreExplainerDismissed: true })}>
              Got it
            </button>
          </div>
        )}
        {activeFilters > 0 && (
          <div className="row">
            <Link to="/settings" className="dl-btn dl-btn--amber">
              Filters on · {activeFilters}
            </Link>
          </div>
        )}
      </div>

      {data?.hasSamples && (
        <div className="banner" role="note">
          <b>Sample articles</b>
          They show how Daylight works until reporters publish here. <Link to="/settings">Remove sample articles</Link>
        </div>
      )}

      <div className="stack stack--tight">
        <div className="row topics" role="group" aria-label="Follow a topic">
          {addingTopic ? (
            <input
              autoFocus
              ref={topicField}
              className="dl-input"
              style={{ width: 160, display: "inline-block" }}
              maxLength={32}
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              value={topicInput}
              onChange={(e) => {
                setTopicInput(e.target.value);
                setTopicError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  submitTopic();
                } else if (e.key === "Escape") {
                  cancelTopic();
                }
              }}
              onBlur={() => {
                if (!topicInput.trim()) cancelTopic();
              }}
              placeholder="Add a topic"
              aria-label="Add a topic"
              aria-invalid={topicError ? true : undefined}
            />
          ) : (
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setAddingTopic(true)}>
              + Topic
            </button>
          )}
          {chips.map((t) => {
            const followed = followedTopics.has(t);
            return (
              <button key={t} type="button" className="dl-btn" aria-pressed={followed} onClick={() => toggleTopic(t)}>
                {t}
              </button>
            );
          })}
        </div>
        {topicError && (
          <p className="dl-small dl-muted" role="status">
            {topicError}
          </p>
        )}
        {followedTopics.size > 0 && (
          <div className="row" role="group" aria-label="Topic view">
            <button type="button" className="dl-btn" aria-pressed={topicView === "following"} onClick={() => setFilters({ ...filters, topicView: "following" })}>
              Following
            </button>
            <button type="button" className="dl-btn" aria-pressed={topicView === "everything"} onClick={() => setFilters({ ...filters, topicView: "everything" })}>
              Everything
            </button>
          </div>
        )}
      </div>

      <div className="feed">
        <div className="feed__list" aria-label="Publications" aria-busy={loading}>
          {error && <p className="dl-muted">{error}</p>}
          {data && visible.length === 0 && (
            <p className="dl-muted">
              {hiddenByLens > 0
                ? `Nothing in your topics yet (${hiddenByLens} more outside them${hiddenByFilters > 0 ? `, ${hiddenByFilters} hidden by your filters` : ""}).`
                : hiddenByFilters > 0
                  ? `Nothing passes your filters (${hiddenByFilters} hidden).`
                  : "No one has published here yet. Follow a reporter or an outlet in Settings, or publish something yourself."}
            </p>
          )}
          {visible.map((it) => (
            <article key={it.ref} className="feed-card">
              {/* Two lines, each joined by " · ": who it's from, then when and
                  why it's here. Six separate chips wrapped at random and
                  read as clutter (owner, 2026-11-08: "too busy"). */}
              <div className="feed-card__meta">
                <span>
                  {[
                    it.kind === "primary_source" ? "Original document" : it.outlet ?? "Independent",
                    it.bylines.map((b) => `${b.displayName} (${b.level} of 5 identity checks${b.bonded ? ", has a bond" : ""})`).join(", "),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
                <span className="feed-card__when">
                  {[formatDate(it.publishedAt), `${Math.max(1, Math.round(it.words / 220))} min read`, it.via !== "network" ? VIA_LABEL[it.via] : null, it.cached ? "Saved on this device" : null]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <Link to={`/article/${it.ref}`} className="feed-card__title">
                {it.title}
              </Link>
              <ChainRule score={it.score} scale="feed" />
              {it.summary && <p className="feed-card__summary">{it.summary}</p>}
            </article>
          ))}
          {data && hiddenByFilters > 0 && visible.length > 0 && <p className="dl-small dl-muted">{hiddenByFilters} hidden by your filters.</p>}
        </div>
      </div>
    </div>
  );
}
