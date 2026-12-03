import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { vi } from "vitest";
import { BackendProvider, FixtureBackend } from "../backend";
import type { DraftMedia } from "../backend/Backend";
import { FIXTURE_REFS } from "../backend/FixtureBackend";
import { ID } from "../backend/fixtures/identities";
import { MediaOptions } from "../components/MediaOptions";
import { Shell } from "../components/Shell";
import { Article } from "../screens/Article";
import { Ledger } from "../screens/Ledger";
import { Settings } from "../screens/Settings";

function renderAt(path: string) {
  return render(
    <BackendProvider backend={new FixtureBackend()}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route element={<Shell />}>
            <Route path="/article/:ref" element={<Article />} />
            <Route path="/ledger/:id" element={<Ledger />} />
            <Route path="/settings" element={<Settings />} />
          </Route>
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Reference pairs and capture tiers on the article", () => {
  it("names the tier, says where Apple can be checked, and opens the compare view", async () => {
    renderAt(`/article/${FIXTURE_REFS.river}`);
    const media = await screen.findByRole("region", { name: "Media" });
    expect(within(media).getByText(/Signed by the camera itself/)).toBeInTheDocument();
    expect(within(media).getByText(/can be checked only on an Apple device/)).toBeInTheDocument();
    fireEvent.click(within(media).getByRole("button", { name: "Compare with the original" }));
    const dialog = await screen.findByRole("dialog", { name: "Reference and published image" });
    expect(within(dialog).getByText("Resized to 1800×1200")).toBeInTheDocument();
    expect(within(dialog).getByText(/Redacted 1 region/)).toBeInTheDocument();
  });

  it("links each byline name to that identity's ledger", async () => {
    renderAt(`/article/${FIXTURE_REFS.river}`);
    const links = await screen.findAllByRole("link", { name: "Anika Sharma" });
    expect(links[0]).toHaveAttribute("href", `/ledger/${ID.anika}`);
  });
});

describe("Ledger", () => {
  it("lists events newest first with plain counts and no ranking", async () => {
    renderAt(`/ledger/${ID.anika}`);
    expect(await screen.findByRole("heading", { name: "Anika Sharma" })).toBeInTheDocument();
    const counts = screen.getByLabelText("Counts");
    expect(within(counts).getByText("Correction")).toBeInTheDocument();
    const events = within(screen.getByRole("list", { name: "Events" })).getAllByRole("listitem");
    expect(events.length).toBeGreaterThan(1);
    expect(screen.queryByText(/score|rank|trust grade/i)).toBeNull();
  });
});

describe("Settings: provenance on this device", () => {
  it("is honest that Apple credentials can't be checked in the browser", async () => {
    renderAt("/settings");
    const section = await screen.findByRole("region", { name: "Checking photos and videos on this device" });
    expect(await within(section).findByText(/can't be checked on web yet/)).toBeInTheDocument();
  });
});

describe("Desk media options", () => {
  const base: DraftMedia = { localId: "m1", name: "square.jpg", mime: "image/jpeg", bytes: 10, role: "primary", manifestAttached: false };

  function renderOptions(media: DraftMedia, isEdit = false) {
    const onChange = vi.fn();
    render(
      <BackendProvider backend={new FixtureBackend()}>
        <MediaOptions media={media} isEdit={isEdit} onChange={onChange} />
      </BackendProvider>,
    );
    return onChange;
  }

  it("stages a reference and defaults to withholding it at first publish", async () => {
    const onChange = renderOptions(base);
    fireEvent.change(screen.getByLabelText("Reference image for square.jpg"), { target: { files: [new File(["ref"], "ref.jpg", { type: "image/jpeg" })] } });
    await vi.waitFor(() => expect(onChange).toHaveBeenCalled());
    expect(onChange.mock.calls[0][0].reference).toMatchObject({ disposition: "withhold", confirmedSafe: false });
  });

  it("asks for the separate permanent-publish confirmation", () => {
    renderOptions({ ...base, reference: { localId: "m1-ref", disposition: "publish", confirmedSafe: false, transforms: [] } });
    expect(screen.getByText(/safe to publish permanently/)).toBeInTheDocument();
  });

  it("offers reveal, not withhold, on an edit", () => {
    renderOptions({ ...base, reference: { localId: "m1-ref", disposition: "reveal", confirmedSafe: false, transforms: [] } }, true);
    expect(screen.getByText(/Reveal a reference withheld/)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /Withhold it/ })).toBeDisabled();
  });

  it("keeps per-file signing off by default and explains the tradeoff", () => {
    renderOptions(base);
    const box = screen.getByRole("checkbox", { name: /Also sign this file individually/ });
    expect(box).not.toBeChecked();
    expect(screen.getByText(/can help someone trace a shared source/)).toBeInTheDocument();
  });
});

describe("Fixture publish mirrors the core rules", () => {
  it("refuses an unconfirmed permanent reference", async () => {
    const b = new FixtureBackend();
    await expect(
      b.publish({
        title: "T",
        body: "B",
        language: "en",
        claims: [],
        citations: [],
        sources: [],
        noGeneratedContent: true,
        media: [{ localId: "m", name: "m.jpg", mime: "image/jpeg", bytes: 1, role: "primary", manifestAttached: false, reference: { localId: "r", disposition: "publish", confirmedSafe: false, transforms: [] } }],
      }),
    ).rejects.toThrow(/safe to publish permanently/);
  });
});
