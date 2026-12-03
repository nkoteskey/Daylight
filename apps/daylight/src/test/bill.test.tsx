import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Bill } from "../screens/Bill";
import { SAMPLE_MEASURE_ROUTE, legacyBillRoute, measurePath, measureRoute, routeFromPathname } from "../civicRoutes";

function renderBill(path = measurePath(SAMPLE_MEASURE_ROUTE)) {
  render(
    <BackendProvider backend={new FixtureBackend()}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/measure/*" element={<Bill />} />
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Bill (civic layer)", () => {
  it("renders the bill as receipts: score, what moved, verified count, versions, ledger", async () => {
    renderBill();
    expect(await screen.findByText("One Big Beautiful Bill Act")).toBeInTheDocument();
    // The bill Daylight Score renders through the same chain rule.
    expect(screen.getByLabelText(/Bill Daylight Score/)).toBeInTheDocument();
    // Early-warning alerts carry the verbatim action and a source link.
    // The page shows the date beside the line, so the line itself drops the
    // "H.R. 1 (119th): … [2025-05-20]" wrapping a standalone alert carries.
    expect(screen.getByText(/^Reported by the Committee on Budget\. H\. Rept\. 119-106\.$/)).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("H.R. 1 (119th):");
    // A bill's pillars say what they check on government documents, not photos.
    expect(screen.getByText(/copied straight from the official record/)).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("photos and video");
    // The government's own signature on a version, named verbatim.
    const official = screen.getAllByTestId("official-signature");
    expect(official).toHaveLength(1);
    expect(official[0]).toHaveTextContent("Signed by the U.S. Government Publishing Office on 2025-05-21");
    expect(within(official[0]).getByText("Official PDF")).toBeInTheDocument();
    // Verified constituents: numbers only, no names.
    const count = screen.getByTestId("district-count");
    expect(count).toHaveTextContent("4,200");
    expect(count).toHaveTextContent("1,100 support");
    expect(count).toHaveTextContent("3,100 oppose");
    expect(count).not.toHaveTextContent("agent");
    // Said beside voted, with a boolean rather than an adjective.
    expect(screen.getByText("vote matched the commitment: no")).toBeInTheDocument();
    // Every version links to its own text; links are named by where they go.
    expect(screen.getAllByRole("link", { name: /Read this draft/ })).toHaveLength(2);
    expect(screen.getAllByRole("link", { name: /House vote 145/ }).length).toBeGreaterThanOrEqual(1);
    // House roll calls open the Clerk's readable page, not the raw XML.
    expect(screen.getAllByRole("link", { name: /House vote 145/ })[0]).toHaveAttribute("href", "https://clerk.house.gov/Votes/2025145");
    // The fictional ledger row has no real source: it says so, no dead link.
    expect(screen.getAllByText("(sample, no link)").length).toBeGreaterThanOrEqual(1);
    expect(document.querySelector('a[href*="example.invalid"]')).toBeNull();
  });

  it("opens a version to show every line it changed, verbatim, with both hashes", async () => {
    renderBill();
    await screen.findByText("One Big Beautiful Bill Act");
    // The first version has nothing before it, so only the second can open.
    const toggles = screen.getAllByRole("button", { name: "Show what changed" });
    expect(toggles).toHaveLength(1);
    const toggle = toggles[0];
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    const change = await screen.findByRole("group", { name: "Change 1 of 1" });
    // The section heading the change sits under, then the added line itself.
    expect(within(change).getAllByText("SEC. 2. TABLE OF CONTENTS.")).toHaveLength(2);
    expect(within(change).getByText("Added:")).toBeInTheDocument();
    expect(change).toHaveTextContent("Earlier text line 3 · this text line 3");
    // Both hashes are given in full so the comparison can be checked.
    const panel = within(document.getElementById(toggle.getAttribute("aria-controls") ?? "") as HTMLElement);
    expect(panel.getByText(/Compared with Reported in House/)).toBeInTheDocument();
    expect(panel.getByTitle("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")).toBeInTheDocument();
    expect(panel.getByTitle("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Hide what changed" }));
    expect(screen.queryByRole("group", { name: "Change 1 of 1" })).not.toBeInTheDocument();
  });

  it("never uses characterising language in its own copy", async () => {
    renderBill();
    await screen.findByText("One Big Beautiful Bill Act");
    const text = document.body.textContent ?? "";
    // The one place “disputed” may appear is the rule that forbids it as a label.
    expect(text).toContain("labelled “context”, never “disputed”");
    const own = text.replace("never “disputed”", "");
    for (const word of ["shady", "generous", "corrupt", "clearly", "obviously", "disputed"]) {
      expect(own.toLowerCase()).not.toContain(word);
    }
  });
});

describe("measure routes (ADR-0023)", () => {
  it("match the core's encoding and map old US ids", () => {
    expect(measureRoute("ocd-division/country:us", "us-congress", "119", "HR 1")).toBe(SAMPLE_MEASURE_ROUTE);
    expect(legacyBillRoute("119-hr-1")).toBe(SAMPLE_MEASURE_ROUTE);
    expect(legacyBillRoute("118-sjres-7")).toBe("ocd-division%2Fcountry%3Aus/us-congress/118/SJRES%207");
    expect(legacyBillRoute("hr-1")).toBeNull();
    expect(routeFromPathname(measurePath(SAMPLE_MEASURE_ROUTE))).toBe(SAMPLE_MEASURE_ROUTE);
    expect(measureRoute("ocd-division/country:us/state:ca/place:oakland", "oakland-city-council", "2026", "26-0117")).toBe(
      "ocd-division%2Fcountry%3Aus%2Fstate%3Aca%2Fplace%3Aoakland/oakland-city-council/2026/26-0117",
    );
  });

  it("says a measure the device doesn't hold isn't held", async () => {
    renderBill(measurePath(measureRoute("ocd-division/country:gb", "uk-parliament", "2024-25", "Bill 12")));
    expect(await screen.findByText(/not held on this device/)).toBeInTheDocument();
  });
});
