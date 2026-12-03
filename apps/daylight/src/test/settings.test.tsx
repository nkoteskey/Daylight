import { render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Shell } from "../components/Shell";
import { Settings } from "../screens/Settings";

function renderSettings(backend = new FixtureBackend()) {
  return render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={["/settings"]}>
        <Routes>
          <Route element={<Shell />}>
            <Route path="/settings" element={<Settings />} />
          </Route>
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

/** True when `a` comes before `b` in the document. */
const before = (a: Element, b: Element) => Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);

describe("Settings order (UX review §5)", () => {
  it("puts reading first, then sending, then the identity, provenance, Panic and diagnostics", async () => {
    renderSettings();
    const identity = await screen.findByRole("region", { name: "Your key and your devices" });
    const order = [
      screen.getByRole("region", { name: "Reading filters" }),
      screen.getByRole("region", { name: "Appearance" }),
      screen.getByRole("region", { name: "Send something to a reporter" }),
      identity,
      screen.getByRole("region", { name: "Checking photos and videos on this device" }),
      screen.getByRole("button", { name: /Panic/i }),
      screen.getByRole("region", { name: "Diagnostics" }),
    ];
    for (let i = 1; i < order.length; i++) expect(before(order[i - 1], order[i])).toBe(true);

    // Key, recovery and devices all sit inside the identity section.
    for (const name of ["Recovery", "Signing key", "Devices"]) expect(within(identity).getByRole("region", { name })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Publish on Daylight" })).toBeNull();
  });

  it("shows an unset recovery at the top of the identity section, not the top of the page", async () => {
    renderSettings();
    const identity = await screen.findByRole("region", { name: "Your key and your devices" });
    const recovery = within(identity).getByRole("region", { name: "Recovery" });
    expect(before(recovery, within(identity).getByRole("region", { name: "Signing key" }))).toBe(true);
    expect(within(recovery).getByText(/Not set up yet/)).toHaveClass("notice--amber");
    expect(before(screen.getByRole("region", { name: "Reading filters" }), recovery)).toBe(true);
  });

  it("offers publishing in the identity's place when there's no account", async () => {
    renderSettings(new FixtureBackend({ withIdentity: false }));
    const publish = await screen.findByRole("region", { name: "Publish on Daylight" });
    expect(before(screen.getByRole("region", { name: "Send something to a reporter" }), publish)).toBe(true);
    expect(screen.queryByRole("region", { name: "Your key and your devices" })).toBeNull();
  });
});
