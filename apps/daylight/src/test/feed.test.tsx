import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Shell } from "../components/Shell";
import { DEFAULT_FILTERS, Feed, activeFilterCount, applyFilters, formula, rank, STARTER_TOPICS } from "../screens/Feed";
import { Settings } from "../screens/Settings";
import type { FeedItem } from "../backend/Backend";

const item = (over: Partial<FeedItem>): FeedItem => ({
  ref: "r",
  title: "t",
  kind: "article",
  bylines: [{ identityId: "a", displayName: "A", level: 1, layers: ["domain_verified"], bonded: false }],
  publishedAt: 1,
  score: { capture: 10, storage: 20, identity: 5, edits: 20, citations: 10 },
  language: "en",
  via: "identity",
  words: 100,
  cached: true,
  ...over,
});

/** Every screen that reads/writes filters sits under `Shell` in the real
 *  app (`App.tsx`) — `Shell` is what provides the shared filters context
 *  (owner decision, 2026-09-13) — so tests render through
 *  it too instead of mounting a screen standalone. */
function renderWithBackend(backend: FixtureBackend, initialPath: string) {
  return render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={[initialPath]}>
        <Routes>
          <Route element={<Shell />}>
            <Route path="/feed" element={<Feed />} />
            <Route path="/settings" element={<Settings />} />
          </Route>
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

function renderApp(initialPath: string) {
  return renderWithBackend(new FixtureBackend(), initialPath);
}

describe("feed filter/rank contract (pure)", () => {
  it("applyFilters hides by score, pillars, layers, bond and block-list", () => {
    const items = [item({ ref: "1" }), item({ ref: "2", score: { capture: 20, storage: 20, identity: 20, edits: 20, citations: 20 }, bylines: [{ identityId: "b", displayName: "B", level: 4, layers: ["domain_verified", "press_credential"], bonded: true }] })];
    expect(applyFilters(items, DEFAULT_FILTERS).map((i) => i.ref)).toEqual(["1", "2"]);
    expect(applyFilters(items, { ...DEFAULT_FILTERS, minScore: 70 }).map((i) => i.ref)).toEqual(["2"]);
    expect(applyFilters(items, { ...DEFAULT_FILTERS, requiredPillars: ["identity"] }).map((i) => i.ref)).toEqual(["2"]);
    expect(applyFilters(items, { ...DEFAULT_FILTERS, requiredLayers: ["press_credential"] }).map((i) => i.ref)).toEqual(["2"]);
    expect(applyFilters(items, { ...DEFAULT_FILTERS, bondedOnly: true }).map((i) => i.ref)).toEqual(["2"]);
    expect(applyFilters(items, { ...DEFAULT_FILTERS, blockedIdentityIds: ["b"] }).map((i) => i.ref)).toEqual(["1"]);
  });

  it("formula states every active clause and the evidence-ranked order", () => {
    // 2026-09-13 [OWNER] decision: default
    // order is the Daylight Score, descending — this used to assert
    // "order: newest first (no ranking)".
    expect(formula({ ...DEFAULT_FILTERS, minScore: 50, bondedOnly: true, requiredPillars: ["capture"] })).toBe("show if score ≥ 50\n   and capture ≥ 10\n   and byline has bond\norder: evidence — Daylight Score, highest first");
    expect(formula({ ...DEFAULT_FILTERS, sortMode: "newest" })).toBe("show if score ≥ 0\norder: newest first");
  });

  it("activeFilterCount ignores the sort mode", () => {
    expect(activeFilterCount(DEFAULT_FILTERS)).toBe(0);
    expect(activeFilterCount({ ...DEFAULT_FILTERS, sortMode: "newest" })).toBe(0);
    expect(activeFilterCount({ ...DEFAULT_FILTERS, minScore: 10, bondedOnly: true })).toBe(2);
  });

  it("rank orders by Daylight Score descending, then date, then ref — never by reads or recency tricks", () => {
    const low = item({ ref: "low", score: { capture: 0, storage: 20, identity: 0, edits: 20, citations: 0 }, publishedAt: 1000 });
    const high = item({ ref: "high", score: { capture: 20, storage: 20, identity: 20, edits: 20, citations: 20 }, publishedAt: 1 });
    const midNewer = item({ ref: "mid-newer", score: { capture: 10, storage: 20, identity: 0, edits: 20, citations: 0 }, publishedAt: 500 });
    const midOlder = item({ ref: "mid-older", score: { capture: 10, storage: 20, identity: 0, edits: 20, citations: 0 }, publishedAt: 100 });
    expect(rank([low, midOlder, high, midNewer], "evidence").map((i) => i.ref)).toEqual(["high", "mid-newer", "mid-older", "low"]);
    expect(rank([low, midOlder, high, midNewer], "newest").map((i) => i.ref)).toEqual(["low", "mid-newer", "mid-older", "high"]);

    // Equal score and date: ref order, for a deterministic total order.
    const a = item({ ref: "a", publishedAt: 1 });
    const z = item({ ref: "z", publishedAt: 1 });
    expect(rank([z, a], "evidence").map((i) => i.ref)).toEqual(["a", "z"]);
  });
});

describe("Feed screen", () => {
  it("first run renders the feed with articles, ranked by evidence, no onboarding", async () => {
    renderApp("/feed");
    expect(screen.queryByText(/no account, no identity/i)).toBeNull();
    await screen.findByText("The river that disappeared from the maps");
    const cards = Array.from(document.querySelectorAll(".feed-card__title")).map((el) => el.textContent);

    // Independently re-derive the expected order from the same fixture
    // data and the same pure `rank`, rather than hand-picking titles —
    // the point is that *some* real evidence order is showing, not one
    // specific fixture's numbers.
    const page = await new FixtureBackend().openFeed();
    const expected = rank(page.items, "evidence").map((i) => i.title);
    expect(cards).toEqual(expected);
    // And it is not simply newest-first (the pre-2026-09-13 contract).
    const chronological = rank(page.items, "newest").map((i) => i.title);
    expect(expected).not.toEqual(chronological);
  });

  it("shows a topics chip row; a chip tap follows/unfollows the topic subscription", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    const riversChip = screen.getByRole("button", { name: "rivers" });
    expect(riversChip).toHaveAttribute("aria-pressed", "true"); // the fixture already follows "rivers"

    fireEvent.click(riversChip);
    await screen.findByRole("button", { name: "rivers", pressed: false });
  });

  it("shows Following/Everything only once a topic is followed, and toggles the lens", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    expect(screen.getByRole("group", { name: "Topic view" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Following" })).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(screen.getByRole("button", { name: "Everything" }));
    expect(screen.getByRole("button", { name: "Everything" })).toHaveAttribute("aria-pressed", "true");

    // Unfollow every topic: the segmented control disappears.
    fireEvent.click(screen.getByRole("button", { name: "rivers" }));
    await screen.findByRole("button", { name: "rivers", pressed: false });
    expect(screen.queryByRole("group", { name: "Topic view" })).toBeNull();
  });

  it("filters are absent from the feed and present in Settings", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    expect(screen.queryByLabelText("Minimum Score")).toBeNull();
    expect(screen.queryByLabelText("Filter formula")).toBeNull();
    expect(screen.queryByText(/^Filters on ·/)).toBeNull();

    renderApp("/settings");
    await screen.findByLabelText("Minimum Score");
    expect(screen.getByLabelText("Filter formula")).toBeInTheDocument();
  });

  it("moving the score filter in Settings hides low-scoring articles on Feed, in the same session", async () => {
    render(
      <BackendProvider backend={new FixtureBackend()}>
        <MemoryRouter initialEntries={["/feed"]}>
          <Routes>
            <Route element={<Shell />}>
              <Route path="/feed" element={<Feed />} />
              <Route path="/settings" element={<Settings />} />
            </Route>
          </Routes>
        </MemoryRouter>
      </BackendProvider>,
    );
    await screen.findByText("The river that disappeared from the maps");
    expect(screen.getByText("Interim order on the Subansiri reach survey petition")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("link", { name: "Reading filters" }));
    fireEvent.change(await screen.findByLabelText("Minimum Score"), { target: { value: "90" } });

    // Return via the Settings "Back to the feed" link (added after the
    // 2026-09-13 sim review: on a phone the masthead wordmark was under the
    // status bar, so this link is the reader's real way back).
    fireEvent.click(screen.getByRole("link", { name: "Back to the feed" }));
    await screen.findByLabelText("Publications");
    expect(screen.queryByText("The river that disappeared from the maps")).toBeNull();
    // The pill must appear when a filter is active, and the empty state
    // must say why the feed is empty.
    expect(await screen.findByText(/^Filters on · 1/)).toBeInTheDocument();
    expect(await screen.findByText(/Nothing passes your filters \(\d+ hidden\)\./)).toBeInTheDocument();
  });
});

describe("topic lens cannot outlive its topics (2026-09-13 BLOCKER-1)", () => {
  it("unfollowing the last topic while on Following shows everything again", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    fireEvent.click(screen.getByRole("button", { name: "rivers" }));
    await screen.findByRole("button", { name: "rivers", pressed: true });
    fireEvent.click(screen.getByRole("button", { name: "Following" }));
    // Unfollow the only topic: the lens control disappears AND the feed is
    // whole again — never an empty feed claiming nobody has published.
    fireEvent.click(screen.getByRole("button", { name: "rivers" }));
    await screen.findByRole("button", { name: "rivers", pressed: false });
    expect(screen.queryByRole("group", { name: "Topic view" })).toBeNull();
    expect(await screen.findByText("The river that disappeared from the maps")).toBeInTheDocument();
    expect(screen.queryByText(/No one has published here yet/)).toBeNull();
  });

  it("+ Topic explains a rejection instead of staying silent", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    fireEvent.click(screen.getByRole("button", { name: "+ Topic" }));
    const field = await screen.findByLabelText("Add a topic");
    fireEvent.change(field, { target: { value: "!!!" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(await screen.findByRole("status")).toHaveTextContent(/Letters, digits, spaces and hyphens/);
    fireEvent.change(field, { target: { value: "rivers" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(await screen.findByRole("status")).toHaveTextContent(/already/);
  });
});

describe("sample set", () => {
  it("the browser fixture set never shows the sample banner (that is the 'Example data' banner's job)", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");
    expect(screen.queryByText("Sample articles")).toBeNull();
  });

  it("Settings' 'Remove sample articles' row is absent when there is nothing to remove", async () => {
    renderApp("/settings");
    await screen.findByLabelText("Minimum Score");
    expect(screen.queryByText("Remove sample articles")).toBeNull();
  });
});

describe("reading prefs persist through the core, not the browser (round 2, A1–A4)", () => {
  it("min score, sort mode and theme survive an unmount/remount of Shell against the same backend instance", async () => {
    const backend = new FixtureBackend();
    const { unmount } = renderWithBackend(backend, "/settings");
    await screen.findByLabelText("Minimum Score");

    fireEvent.change(screen.getByLabelText("Minimum Score"), { target: { value: "60" } });
    fireEvent.click(screen.getByRole("radio", { name: "Newest first" }));
    fireEvent.click(screen.getByRole("button", { name: "Night" }));

    // Past the write-through debounce (250ms), so the value already
    // reached the backend rather than relying on the unmount flush.
    await new Promise((r) => setTimeout(r, 300));
    unmount();

    renderWithBackend(backend, "/settings");
    expect(await screen.findByLabelText("Minimum Score")).toHaveValue("60");
    expect(screen.getByRole("radio", { name: "Newest first" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Night" })).toHaveAttribute("aria-pressed", "true");
  });

  it("a debounced change not yet flushed is still written on unmount", async () => {
    const backend = new FixtureBackend();
    const { unmount } = renderWithBackend(backend, "/settings");
    await screen.findByLabelText("Minimum Score");

    fireEvent.change(screen.getByLabelText("Minimum Score"), { target: { value: "35" } });
    unmount(); // well inside the 250ms debounce window — must flush, not drop.

    expect((await backend.readingPrefs()).minScore).toBe(35);
  });

  it("'Reset reading filters' (A4) restores every filter, sort and topic view to default, but never the theme", async () => {
    renderApp("/settings");
    await screen.findByLabelText("Minimum Score");

    fireEvent.change(screen.getByLabelText("Minimum Score"), { target: { value: "80" } });
    fireEvent.click(screen.getByRole("radio", { name: "Newest first" }));
    fireEvent.click(screen.getByRole("button", { name: "Night" }));
    fireEvent.click(screen.getByRole("button", { name: "Reset reading filters" }));
    expect(screen.getByLabelText("Minimum Score")).toHaveValue("0");
    expect(screen.getByRole("radio", { name: "Highest Daylight Score first" })).toBeChecked();
    // Theme lives in its own "Appearance" section; Reset does not touch it.
    expect(screen.getByRole("button", { name: "Night" })).toHaveAttribute("aria-pressed", "true");
  });

  it("STARTER_TOPICS carries the owner's two new topics after the original six, in order", () => {
    expect(STARTER_TOPICS).toEqual(["rivers", "infrastructure", "housing", "technology", "health", "climate", "revelations", "politics"]);
  });

  it("'+ Topic' (B2) adds a followed chip and lists it in Settings; invalid input is rejected", async () => {
    renderApp("/feed");
    await screen.findByText("The river that disappeared from the maps");

    fireEvent.click(screen.getByRole("button", { name: "+ Topic" }));
    const input = screen.getByLabelText("Add a topic");

    // Invalid (punctuation outside letters/digits/spaces/hyphens): silently
    // rejected, the field stays open so the reader can correct it.
    fireEvent.change(input, { target: { value: "Not Valid!" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(screen.queryByRole("button", { name: /not valid/i })).toBeNull();
    expect(screen.getByLabelText("Add a topic")).toBeInTheDocument();

    // Valid: lowercased, trimmed, followed immediately, field closes.
    fireEvent.change(input, { target: { value: "  Local Schools  " } });
    fireEvent.keyDown(input, { key: "Enter" });
    await screen.findByRole("button", { name: "local schools", pressed: true });
    expect(screen.queryByLabelText("Add a topic")).toBeNull();

    // B3: listed among Settings' subscriptions (the row reads "topic ·
    // local schools" across two nested spans, so match on the container
    // rather than an exact node's own text).
    fireEvent.click(screen.getByRole("link", { name: "You" }));
    await screen.findByLabelText("Minimum Score");
    await waitFor(() => expect(document.querySelector(".subs")?.textContent).toContain("local schools"));
  });
});
