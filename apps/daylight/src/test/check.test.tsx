import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Check } from "../screens/Check";

function file(text: string, name = "photo.jpg") {
  return new File([text], name, { type: "image/jpeg" });
}

function renderCheck() {
  render(
    <BackendProvider backend={new FixtureBackend()}>
      <MemoryRouter>
        <Check />
      </MemoryRouter>
    </BackendProvider>,
  );
}

describe("Check an image", () => {
  it("labels a file that declares itself AI-generated and says Daylight would refuse it", async () => {
    renderCheck();
    fireEvent.change(screen.getByLabelText("Choose an image"), {
      target: { files: [file("<x:xmpmeta>http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia</x:xmpmeta>")] },
    });
    expect(await screen.findByText("The file says AI made it")).toBeInTheDocument();
    expect(screen.getByText(/No: the file says AI made or edited it/)).toBeInTheDocument();
  });

  it("calls a file with no provenance unknown, not fake", async () => {
    renderCheck();
    fireEvent.change(screen.getByLabelText("Choose an image"), { target: { files: [file("plain bytes")] } });
    expect(await screen.findByText("No record of how it was made")).toBeInTheDocument();
    expect(screen.getByText(/unknown, not fake/)).toBeInTheDocument();
    expect(screen.getByText(/Yes, as evidence/)).toBeInTheDocument();
  });

  describe("the checked picture and Clear (ADR-0024 §5)", () => {
    const created: string[] = [];
    const revoked: string[] = [];
    beforeEach(() => {
      created.length = 0;
      revoked.length = 0;
      // jsdom has no object URLs.
      Object.assign(URL, {
        createObjectURL: vi.fn(() => {
          const url = `blob:test/${created.length}`;
          created.push(url);
          return url;
        }),
        revokeObjectURL: vi.fn((url: string) => {
          revoked.push(url);
        }),
      });
    });
    afterEach(() => {
      cleanup(); // unmount (which revokes) while the stubs still exist
      delete (URL as { createObjectURL?: unknown }).createObjectURL;
      delete (URL as { revokeObjectURL?: unknown }).revokeObjectURL;
    });

    it("shows a thumbnail of the checked image, and Clear returns the empty screen", async () => {
      renderCheck();
      const input = screen.getByLabelText<HTMLInputElement>("Choose an image");
      expect(screen.queryByRole("button", { name: "Clear" })).not.toBeInTheDocument();

      fireEvent.change(input, { target: { files: [file("plain bytes")] } });
      expect(await screen.findByText("No record of how it was made")).toBeInTheDocument();
      const thumb = screen.getByRole("img", { name: "The picture you checked" });
      expect(thumb).toHaveAttribute("src", created[0]);

      fireEvent.click(screen.getByRole("button", { name: "Clear" }));
      expect(screen.queryByRole("img", { name: "The picture you checked" })).not.toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Result" })).not.toBeInTheDocument();
      expect(screen.queryByText("No record of how it was made")).not.toBeInTheDocument();
      expect(screen.queryByText("photo.jpg")).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Clear" })).not.toBeInTheDocument();
      expect(revoked).toEqual([created[0]]);
      expect(input.value).toBe("");

      // The same file can be checked again.
      fireEvent.change(input, { target: { files: [file("plain bytes")] } });
      expect(await screen.findByText("No record of how it was made")).toBeInTheDocument();
      expect(screen.getByRole("img", { name: "The picture you checked" })).toBeInTheDocument();
    });

    it("shows the file name, not a thumbnail, for a file that is not an image", async () => {
      renderCheck();
      fireEvent.change(screen.getByLabelText("Choose an image"), {
        target: { files: [new File(["plain bytes"], "notes.pdf", { type: "application/pdf" })] },
      });
      expect(await screen.findByText("notes.pdf")).toBeInTheDocument();
      expect(screen.queryByRole("img", { name: "The picture you checked" })).not.toBeInTheDocument();
      expect(created).toEqual([]);
    });
  });
});
