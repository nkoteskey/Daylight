import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Civic, placeName } from "../screens/Civic";
import { Bill } from "../screens/Bill";

function renderCivic(backend = new FixtureBackend()) {
  render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={["/civic"]}>
        <Routes>
          <Route path="/civic" element={<Civic />} />
          <Route path="/measure/*" element={<Bill />} />
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Civic list", () => {
  it("lists bills in the record's own words and opens one", async () => {
    renderCivic();
    const rows = await screen.findAllByTestId("measure-row");
    expect(rows).toHaveLength(1);
    expect(within(rows[0]).getByText("H.R. 1 (119th)")).toBeInTheDocument();
    expect(within(rows[0]).getByText("2025-07-04 · Became Public Law No: 119-21.")).toBeInTheDocument();
    // Alerts say where they were worked out.
    expect(screen.getByText("Worked out on this device")).toBeInTheDocument();
    // No verdict words.
    expect(document.body.textContent).not.toMatch(/trustworthy|credible|good bill|bad bill/i);

    fireEvent.click(within(rows[0]).getByText("One Big Beautiful Bill Act"));
    expect(await screen.findByLabelText(/Bill Daylight Score/)).toBeInTheDocument();
  });

  it("checks for new bills and says what the host can see", async () => {
    renderCivic();
    expect(await screen.findByText(/That site sees your IP address, not which bill you open\./)).toBeInTheDocument();
    fireEvent.click(screen.getByText("Check for new bills"));
    expect(await screen.findByText("Nothing new.")).toBeInTheDocument();
    expect(await screen.findByText(/Last checked 2026-11-08\./)).toBeInTheDocument();
    expect(screen.queryByText("Who sends these bills")).not.toBeInTheDocument();
  });

  it("names places plainly", () => {
    expect(placeName("ocd-division/country:us")).toBe("United States (Congress)");
    expect(placeName("ocd-division/country:us/state:ca")).toBe("CA (state)");
  });
});
