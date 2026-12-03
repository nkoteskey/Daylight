import { render, screen } from "@testing-library/react";
import { TrackRecord } from "./TrackRecord";
import type { TrackRecordData } from "./types";

const at = Date.UTC(2026, 3, 21);
const data: TrackRecordData = {
  corrections: [],
  retractions: [],
  challengesOpen: [],
  challengesClosed: [
    { label: "The river that disappeared from the maps · “moved approximately 1.2 kilometres north…”", ref: "c1", href: "/article/a", at },
  ],
  forecastsResolved: [],
  forecastsOpen: [],
  medianHoursToResponse: 31,
};

describe("TrackRecord", () => {
  it("keeps each count beside its label and puts the linked records in their own full-width entry", () => {
    const { container } = render(<TrackRecord data={data} subject="Anika Sharma" />);
    const row = screen.getByText("Closed challenges").closest(".dl-track__row")!;
    const cells = Array.from(row.children).map((c) => `${c.tagName.toLowerCase()}.${c.className}`);
    // UX review D3: the long record title used to share the count's column and
    // squeezed the label until the two overlapped.
    expect(cells).toEqual(["dt.", "dd.dl-track__count", "dd.dl-track__records"]);
    expect(row.querySelector(".dl-track__count")).toHaveTextContent(/^1$/);
    expect(row.querySelector(".dl-track__records a")).toHaveAttribute("href", "/article/a");

    // A row with nothing to link has only the label and the count.
    const empty = screen.getByText("Corrections").closest(".dl-track__row")!;
    expect(empty.querySelectorAll("dd")).toHaveLength(1);

    // Counts are ordinary text, not machine text (DESIGN_BRIEF §Readability).
    expect(container.querySelector(".dl-track .dl-mono")).toBeNull();
    expect(screen.getByText("31 hours")).toHaveClass("dl-track__count");
  });
});
