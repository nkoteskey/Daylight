import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Shell } from "../components/Shell";
import { Feed } from "../screens/Feed";
import { Settings } from "../screens/Settings";
import { activeFilterCount, DEFAULT_FILTERS, filtersFromPrefs, prefsFromFilters } from "../lib/feedFilters";

// ux-review-2026-10-31 §4: one explainer line under the feed header,
// shown until the reader dismisses it, and the dismissal persisted
// through the core's ReadingPrefs (never the browser; ADR-0005).

const EXPLAINER = /Each story carries a five-link evidence chain/;

function renderAt(backend: FixtureBackend, path: string) {
  return render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={[path]}>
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

describe("Feed Score explainer (§4)", () => {
  it("shows under the feed header until dismissed, and stays dismissed after a remount", async () => {
    const backend = new FixtureBackend();
    const { unmount } = renderAt(backend, "/feed");
    expect(await screen.findByText(EXPLAINER)).toBeInTheDocument();
    expect(screen.getByText(EXPLAINER)).toHaveTextContent("capture, storage, identity, edits, citations");

    fireEvent.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByText(EXPLAINER)).toBeNull();
    await waitFor(async () => expect((await backend.readingPrefs()).scoreExplainerDismissed).toBe(true));
    unmount();

    renderAt(backend, "/feed");
    await screen.findByText("The river that disappeared from the maps");
    expect(screen.queryByText(EXPLAINER)).toBeNull();
  });

  it("is not a filter: dismissing it adds nothing to the filter count", () => {
    expect(activeFilterCount({ ...DEFAULT_FILTERS, scoreExplainerDismissed: true })).toBe(0);
  });

  it("round-trips through ReadingPrefs, which is written whole", () => {
    const f = { ...DEFAULT_FILTERS, minScore: 40, scoreExplainerDismissed: true };
    expect(prefsFromFilters(f).scoreExplainerDismissed).toBe(true);
    expect(filtersFromPrefs(prefsFromFilters(f)).scoreExplainerDismissed).toBe(true);
  });

  it("'Reset reading filters' does not bring it back", async () => {
    const backend = new FixtureBackend();
    await backend.setReadingPrefs({ ...prefsFromFilters(DEFAULT_FILTERS), minScore: 80, scoreExplainerDismissed: true });
    renderAt(backend, "/settings");
    expect(await screen.findByLabelText("Minimum Score")).toHaveValue("80");

    fireEvent.click(screen.getByRole("button", { name: "Reset reading filters" }));
    expect(screen.getByLabelText("Minimum Score")).toHaveValue("0");
    await waitFor(async () => expect((await backend.readingPrefs()).minScore).toBe(0));
    expect((await backend.readingPrefs()).scoreExplainerDismissed).toBe(true);
  });
});
