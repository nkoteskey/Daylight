import { act, render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { BackendProvider, FIXTURE_SHARED_ID, FixtureBackend } from "../backend";
import { ShareIntake } from "../components/ShareIntake";
import { decodeSharedFrame, isShareId } from "../lib/share";
import { Check } from "../screens/Check";

const ID = "3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5b";

function renderAt(backend: FixtureBackend, path: string) {
  render(
    <BackendProvider backend={backend}>
      <MemoryRouter initialEntries={[path]}>
        <ShareIntake />
        <Routes>
          <Route path="/feed" element={<div>Feed</div>} />
          <Route path="/check" element={<Check />} />
        </Routes>
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Check this (share action)", () => {
  it("checks a shared image automatically when opened with its id, and takes it only once", async () => {
    const backend = new FixtureBackend();
    renderAt(backend, `/check?shared=${FIXTURE_SHARED_ID}`);
    expect(await screen.findByText("The file says AI made it")).toBeInTheDocument();
    expect(screen.getByText("shared-example.jpg")).toBeInTheDocument();
    expect(backend.sharedInbox.has(FIXTURE_SHARED_ID)).toBe(false);
    await expect(backend.takeSharedMedia(FIXTURE_SHARED_ID)).rejects.toThrow(/no longer here/);
  });

  it("says so when the shared image is gone", async () => {
    renderAt(new FixtureBackend(), `/check?shared=${ID}`);
    expect(await screen.findByText(/Could not check this file: that shared image is no longer here/)).toBeInTheDocument();
  });

  it("ignores a shared id that is not a UUID", async () => {
    const backend = new FixtureBackend();
    const take = vi.spyOn(backend, "takeSharedMedia");
    renderAt(backend, "/check?shared=..%2F..%2Fsecret");
    expect(await screen.findByText("Where did this come from?")).toBeInTheDocument();
    expect(take).not.toHaveBeenCalled();
  });

  it("routes a share that is waiting at start to the Check screen", async () => {
    const backend = new FixtureBackend();
    backend.sharedInbox.set(ID, { mime: "image/jpeg", name: "IMG_0042.JPG", bytes: new TextEncoder().encode("plain bytes") });
    vi.spyOn(backend, "pendingSharedMedia").mockResolvedValue(ID);
    renderAt(backend, "/feed");
    expect(await screen.findByText("No record of how it was made")).toBeInTheDocument();
    expect(screen.getByText("IMG_0042.JPG")).toBeInTheDocument();
  });

  it("routes a share that arrives while the app runs", async () => {
    const backend = new FixtureBackend();
    backend.sharedInbox.set(ID, { mime: "image/jpeg", name: "later.jpg", bytes: new TextEncoder().encode("plain bytes") });
    let deliver: ((id: string) => void) | undefined;
    vi.spyOn(backend, "onSharedMedia").mockImplementation((h) => {
      deliver = h;
      return () => undefined;
    });
    renderAt(backend, "/feed");
    expect(await screen.findByText("Feed")).toBeInTheDocument();
    act(() => deliver!(ID));
    expect(await screen.findByText("No record of how it was made")).toBeInTheDocument();
    expect(screen.getByText("later.jpg")).toBeInTheDocument();
  });
});

describe("share helpers", () => {
  it("accepts canonical UUIDs only", () => {
    expect(isShareId(ID)).toBe(true);
    expect(isShareId(ID.toUpperCase())).toBe(true);
    for (const bad of ["", "../x", `${ID}0`, ID.replace(/-/g, "/"), null, undefined]) expect(isShareId(bad)).toBe(false);
  });

  it("decodes the take_shared_media frame without touching the bytes", () => {
    const meta = new TextEncoder().encode(JSON.stringify({ mime: "image/heic", name: "IMG_0001.HEIC", ext: "heic" }));
    const bytes = new Uint8Array([0, 0, 0, 0x18, 0x66, 0x74, 0x79, 0x70]);
    const frame = new Uint8Array(4 + meta.length + bytes.length);
    new DataView(frame.buffer).setUint32(0, meta.length, false);
    frame.set(meta, 4);
    frame.set(bytes, 4 + meta.length);
    const out = decodeSharedFrame(frame.buffer);
    expect(out.mime).toBe("image/heic");
    expect(out.name).toBe("IMG_0001.HEIC");
    expect(Array.from(out.bytes)).toEqual(Array.from(bytes));
    expect(() => decodeSharedFrame(new Uint8Array([0, 0, 1, 0]))).toThrow(/incomplete/);
  });
});
