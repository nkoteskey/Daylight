import { render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { FIXTURE_REFS } from "../backend/FixtureBackend";
import { Shell } from "../components/Shell";
import { Article } from "../screens/Article";
import { Bill, LegacyBillRedirect } from "../screens/Bill";
import { SAMPLE_MEASURE_ROUTE, measurePath } from "../civicRoutes";
import { Desk } from "../screens/Desk";

function renderAt(path: string, backend = new FixtureBackend()) {
  render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route element={<Shell />}>
            <Route path="/feed" element={<p>feed</p>} />
            <Route path="/article/:ref" element={<Article />} />
            <Route path="/measure/*" element={<Bill />} />
            <Route path="/bill/:id" element={<LegacyBillRedirect />} />
            <Route path="/desk" element={<Desk />} />
            <Route path="/attestations" element={<p>identity checks</p>} />
            <Route path="/settings" element={<p>settings</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

const primary = () => screen.getByRole("navigation", { name: "Primary" });
const tabs = () => within(primary()).getAllByRole("link").map((a) => a.textContent);
const lit = () =>
  within(primary())
    .getAllByRole("link")
    .filter((a) => a.getAttribute("aria-current") === "page")
    .map((a) => a.textContent);

describe("Navigation (UX review 2026-10-31 §2)", () => {
  it("has four tabs plus Newsroom for a reporter, and lights Read on an article", async () => {
    renderAt(`/article/${FIXTURE_REFS.river}`);
    await screen.findAllByText("The river that disappeared from the maps");
    expect(tabs()).toEqual(["Read", "Check", "Civic", "Newsroom", "You"]);
    expect(lit()).toEqual(["Read"]);
    // The Newsroom sub-tabs only appear on newsroom pages.
    expect(screen.queryByRole("navigation", { name: "Newsroom" })).toBeNull();
  });

  it("shows a reader without an identity the four tabs and no Newsroom (ADR-0008)", async () => {
    renderAt("/feed", new FixtureBackend({ withIdentity: false }));
    await screen.findByText("feed");
    expect(tabs()).toEqual(["Read", "Check", "Civic", "You"]);
    expect(lit()).toEqual(["Read"]);
  });

  it("shows the Newsroom sub-tabs on the Desk and lights Newsroom", async () => {
    renderAt("/desk");
    const sub = await screen.findByRole("navigation", { name: "Newsroom" });
    expect(within(sub).getAllByRole("link").map((a) => a.textContent)).toEqual(["Desk", "Inbox", "Identity checks", "Outlet"]);
    expect(within(sub).getByRole("link", { name: "Desk" })).toHaveAttribute("aria-current", "page");
    expect(lit()).toEqual(["Newsroom"]);
  });

  it("keeps Newsroom lit on Identity checks", async () => {
    renderAt("/attestations");
    const sub = await screen.findByRole("navigation", { name: "Newsroom" });
    expect(within(sub).getByRole("link", { name: "Identity checks" })).toHaveAttribute("aria-current", "page");
    expect(lit()).toEqual(["Newsroom"]);
  });

  it("opens Civic on the list and keeps it lit on a bill", async () => {
    renderAt(measurePath(SAMPLE_MEASURE_ROUTE));
    await screen.findByText("One Big Beautiful Bill Act");
    expect(within(primary()).getByRole("link", { name: "Civic" })).toHaveAttribute("href", "/civic");
    expect(lit()).toEqual(["Civic"]);
  });

  it("sends an old /bill/ link to the same bill under /measure/", async () => {
    renderAt("/bill/119-hr-1");
    await screen.findByText("One Big Beautiful Bill Act");
    expect(lit()).toEqual(["Civic"]);
  });

  it("lights You on Settings", async () => {
    renderAt("/settings");
    await screen.findByText("settings");
    expect(lit()).toEqual(["You"]);
  });

  it("shows the name and no connection count while online", async () => {
    renderAt("/feed");
    await screen.findByText("feed");
    const status = document.querySelector(".masthead__status") as HTMLElement;
    expect(await within(status).findByText("Anika Sharma")).toBeInTheDocument();
    expect(status.textContent).not.toMatch(/connection|Online|Offline/);
  });

  it("says Offline when the network is down", async () => {
    class OfflineBackend extends FixtureBackend {
      override async whoami() {
        const w = await super.whoami();
        return { ...w, mesh: { ...w.mesh, connected: false, peers: 0 } };
      }
    }
    renderAt("/feed", new OfflineBackend());
    await screen.findByText("feed");
    const status = document.querySelector(".masthead__status") as HTMLElement;
    expect(await within(status).findByText("Offline")).toBeInTheDocument();
  });
});
