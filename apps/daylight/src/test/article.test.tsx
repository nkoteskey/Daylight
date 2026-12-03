import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { FIXTURE_REFS } from "../backend/FixtureBackend";
import { Shell } from "../components/Shell";
import { Article } from "../screens/Article";

function renderArticle(ref: string) {
  return render(
    <BackendProvider backend={new FixtureBackend()}>
      <MemoryRouter initialEntries={[`/article/${ref}`]}>
        <Routes>
          <Route element={<Shell />}>
            <Route path="/article/:ref" element={<Article />} />
          </Route>
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Article evidence panel", () => {
  it("renders all eight items from the fixture, in order", async () => {
    renderArticle(FIXTURE_REFS.river);
    await screen.findAllByText("The river that disappeared from the maps");
    // Two panels are in the DOM (aside + the phone copy after the story); CSS chooses. Inspect the aside.
    const aside = screen.getByRole("complementary", { name: "Evidence" });
    const headings = within(aside)
      .getAllByRole("heading", { level: 3 })
      .map((h) => h.textContent?.replace(/\s+/g, " ").trim());
    expect(headings).toEqual(["1 What was checked", "2 Who wrote it", "3 Track record", "4 Dawnline · Edit history", "5 Sources", "6 Challenges and replies", "7 Other coverage", "8 Tip"]);

    // 1 — the chain rule with the aggregate.
    expect(within(aside).getByRole("group", { name: /^Daylight Score \d+ of 100/ })).toBeInTheDocument();
    // 2 — byline chips incl. the automated check, named as one, and the bond chip absent on a reporter (bond is on the outlet).
    expect(within(aside).getByText("anikasharma.press")).toBeInTheDocument();
    const machine = within(aside).getByRole("button", { name: "Automated check: capture file is intact" });
    expect(machine).toHaveAttribute("title", "Automated check");
    fireEvent.click(machine);
    expect(within(aside).queryByText("Cross-platform link")).toBeNull();
    // 3 — track record counts with links.
    expect(within(aside).getByText("Corrections")).toBeInTheDocument();
    expect(within(aside).getByRole("link", { name: /The river that disappeared from the maps · v3/ })).toBeInTheDocument();
    // 4 — history as diffs with signed reasons.
    expect(within(aside).getByText("Correction")).toBeInTheDocument();
    expect(within(aside).getByLabelText("Changes in version 3")).toBeInTheDocument();
    // 5 — citations say what they resolve to.
    expect(within(aside).getAllByText(/signed original/).length).toBeGreaterThan(0);
    expect(within(aside).getAllByText(/saved copy/).length).toBeGreaterThan(0);
    // 6 — challenge with an accepted response and an open one.
    expect(within(aside).getByText(/Accepted\. A correction was published/)).toBeInTheDocument();
    expect(within(aside).getByText(/No reply yet/)).toBeInTheDocument();
    // 7 — coverage of the same primary source by the other outlet.
    expect(within(aside).getByRole("link", { name: "Forty-one boatmen, one channel shift" })).toBeInTheDocument();
    // 8 — the tip affordance at the end, 0% fee.
    expect(within(aside).getByRole("button", { name: "Tip this reporter" })).toBeInTheDocument();
  });

  it("shows the forecast resolved false, side by side, not scored", async () => {
    renderArticle(FIXTURE_REFS.river);
    const section = await screen.findByLabelText("Forecasts");
    expect(within(section).getByText("false")).toBeInTheDocument();
    expect(within(section).getByText(/not scored/)).toBeInTheDocument();
  });

  it("renders a primary source published by an institution", async () => {
    renderArticle(FIXTURE_REFS.ruling);
    expect(await screen.findByText(/Original document · ruling · RCI\/2026\/017/)).toBeInTheDocument();
    const aside = screen.getByRole("complementary", { name: "Evidence" });
    expect(within(aside).getByText("riverinecommission.example")).toBeInTheDocument();
    // Coverage lists both outlets that cite this ruling.
    expect(within(aside).getByRole("link", { name: "The river that disappeared from the maps" })).toBeInTheDocument();
    expect(within(aside).getByRole("link", { name: "Forty-one boatmen, one channel shift" })).toBeInTheDocument();
  });

  it("keeps the offline copy's fingerprint under Technical details, out of the sentence", async () => {
    // docs/PLAIN_WORDS.md rule 3: hashes sit only under "Technical details".
    renderArticle(FIXTURE_REFS.river);
    fireEvent.click(await screen.findByRole("button", { name: "Save an offline copy" }));
    const line = await screen.findByText(/It can be checked later without a network connection\.$/);
    expect(line.textContent).not.toMatch(/fingerprint/i);
    const tech = line.parentElement?.querySelector("details");
    expect(tech?.querySelector("summary")?.textContent).toBe("Technical details");
    expect(tech?.textContent).toMatch(/File fingerprint \(BLAKE3\) [0-9a-f]{16}/);
  });

  it("saves a plain-text record, outside Technical details, with the file name kept inside them", async () => {
    renderArticle(FIXTURE_REFS.river);
    const button = await screen.findByRole("button", { name: "Save as plain text" });
    expect(button.closest("details")).toBeNull();
    fireEvent.click(button);
    const line = await screen.findByText(/^Saved a plain-text record of this story in Daylight's exports folder/);
    expect(line.textContent).not.toMatch(/fingerprint|\.txt|[0-9a-f]{16}/i);
    const tech = line.parentElement?.querySelector("details");
    expect(tech?.querySelector("summary")?.textContent).toBe("Technical details");
    expect(tech?.textContent).toMatch(/the-river-that-disappeared-from-the-maps-[0-9a-f]{8}\.daylight\.txt · File fingerprint \(BLAKE3\) [0-9a-f]{16}/);
  });

  it("offers no plain-text record on a phone, where the exports folder is out of reach", async () => {
    const ua = vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X)");
    try {
      renderArticle(FIXTURE_REFS.river);
      await screen.findByRole("button", { name: "Save an offline copy" });
      await waitFor(() => expect(screen.queryByRole("button", { name: "Save as plain text" })).toBeNull());
    } finally {
      ua.mockRestore();
    }
  });

  it("names the writer under the headline and leaves who vouched for them to the panel (D4)", async () => {
    const { container } = renderArticle(FIXTURE_REFS.river);
    await screen.findAllByText("The river that disappeared from the maps");
    const byline = container.querySelector<HTMLElement>("#byline")!;
    expect(within(byline).getByRole("link", { name: "Anika Sharma" })).toHaveAttribute("href", expect.stringContaining("/ledger/"));
    expect(byline.querySelector(".dl-chips")).toBeNull();
    expect(within(byline).queryByText("anikasharma.press")).toBeNull();
    const aside = screen.getByRole("complementary", { name: "Evidence" });
    expect(within(aside).getByLabelText("Attestations for Anika Sharma")).toBeInTheDocument();
  });

  it("puts the phone copy of the panel after the story, not before it (D1)", async () => {
    const { container } = renderArticle(FIXTURE_REFS.river);
    await screen.findAllByText("The river that disappeared from the maps");
    const body = container.querySelector(".article__body")!;
    const phonePanel = container.querySelector(".article__mobile-panel")!;
    expect(body.compareDocumentPosition(phonePanel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(container.querySelector(".article__byline")!.compareDocumentPosition(phonePanel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  // jsdom lays nothing out: `shown` decides which copy of the panel counts as
  // rendered, and the section sits 500px down, the aside's top at 100px.
  async function followDeepLink(shown: string) {
    const spies = [
      vi.spyOn(HTMLElement.prototype, "getClientRects").mockImplementation(function (this: HTMLElement) {
        return (this.closest(shown) ? [{}] : []) as unknown as DOMRectList;
      }),
      vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
        return { top: this.id === "evidence-4" ? 500 : this.classList.contains("article__aside") ? 100 : 0 } as DOMRect;
      }),
    ];
    const asideScroll = vi.spyOn(Element.prototype, "scrollTop", "set");
    const windowScroll = vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    window.location.hash = "#evidence-4";
    try {
      renderArticle(FIXTURE_REFS.river);
      await screen.findAllByText("The river that disappeared from the maps");
      expect(document.querySelectorAll("[id='evidence-4']").length).toBe(2);
      return { asideScroll: [...asideScroll.mock.calls], asideTargets: [...asideScroll.mock.contexts], windowScroll: [...windowScroll.mock.calls] };
    } finally {
      window.location.hash = "";
      for (const s of spies) s.mockRestore();
      asideScroll.mockRestore();
      windowScroll.mockRestore();
    }
  }

  it("on desktop, scrolls a deep link inside the aside and leaves the story in place", async () => {
    const r = await followDeepLink(".article__aside");
    expect(r.windowScroll).toEqual([]);
    expect(r.asideScroll).toEqual([[400]]);
    expect((r.asideTargets[0] as HTMLElement).classList.contains("article__aside")).toBe(true);
  });

  it("on a phone, scrolls a deep link to the panel after the story, clear of the masthead", async () => {
    const r = await followDeepLink(".article__mobile-panel");
    expect(r.asideScroll).toEqual([]);
    // 500px down, less the masthead (no height in jsdom) and a 16px gap.
    expect(r.windowScroll).toEqual([[{ top: 484 }]]);
  });

  it("gives the sticky aside the masthead's height, so it sticks below it", async () => {
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("masthead") ? 71 : 0;
    });
    try {
      const { container } = renderArticle(FIXTURE_REFS.river);
      await screen.findAllByText("The river that disappeared from the maps");
      const article = container.querySelector<HTMLElement>(".article");
      expect(article?.style.getPropertyValue("--masthead-h")).toBe("71px");
    } finally {
      height.mockRestore();
    }
  });

  it("labels the fixture as example data", async () => {
    renderArticle(FIXTURE_REFS.river);
    expect(await screen.findByRole("note")).toHaveTextContent(/Example data/);
  });
});
