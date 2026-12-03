import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { BackendProvider, FixtureBackend } from "../backend";
import { Desk, sentences } from "../screens/Desk";

describe("Desk live score", () => {
  it("shows one note per unlit link that says how to prove more", async () => {
    const backend = new FixtureBackend();
    render(
      <BackendProvider backend={backend}>
        <MemoryRouter>
          <Desk />
        </MemoryRouter>
      </BackendProvider>,
    );
    fireEvent.change(screen.getByLabelText("Story text (Markdown works)"), { target: { value: "The bridge was inspected in 2020. The report was never filed with the district." } });
    const notes = await screen.findByLabelText("How to light more of the chain");
    await waitFor(() => expect(notes).toHaveTextContent("No evidentiary media attached"));
    expect(notes).toHaveTextContent("Your stack is at L4; the next layer is peer endorsements.");
    expect(notes).toHaveTextContent("No citations yet. Mark the factual claims in the body");
    // Mark a claim, and the note names the claim that needs a source.
    fireEvent.click(screen.getByLabelText(/Mark as a statement of fact: The report was never filed/));
    await waitFor(() => expect(notes).toHaveTextContent("1 of 1 claims has no citation — attach a primary source for claim 1"));
  });

  it("preflight notes never tell the reporter what to say", async () => {
    const backend = new FixtureBackend();
    const p = await backend.preflight({ title: "", body: "One sentence of text here.", language: "en", claims: [], media: [], citations: [], sources: [] });
    for (const n of p.notes) {
      expect(n.note).not.toMatch(/should say|rewrite|change the claim|remove the claim/i);
    }
    expect(p.notes.map((n) => n.pillar)).toEqual(expect.arrayContaining(["capture", "identity", "citations"]));
  });

  it("splits a body into claim candidates", () => {
    expect(sentences("First sentence goes here. Second sentence follows it. Tiny.")).toEqual(["First sentence goes here.", "Second sentence follows it."]);
  });

  it("publishes only after the no-generated-content declaration is ticked", async () => {
    const backend = new FixtureBackend();
    render(
      <BackendProvider backend={backend}>
        <MemoryRouter>
          <Desk />
        </MemoryRouter>
      </BackendProvider>,
    );
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "The bridge report" } });
    fireEvent.change(screen.getByLabelText("Story text (Markdown works)"), { target: { value: "The bridge was inspected in 2020." } });
    fireEvent.click(screen.getByRole("button", { name: "Publish" }));
    const skip = screen.queryByRole("button", { name: "Skip for now" });
    if (skip) fireEvent.click(skip);
    const sign = await screen.findByRole("button", { name: "Sign and publish" });
    expect(sign).toBeDisabled();
    fireEvent.click(screen.getByLabelText(/Nothing in this article was produced by a generative AI model/));
    expect(sign).toBeEnabled();
    fireEvent.click(sign);
    expect(await screen.findByText("Published")).toBeInTheDocument();
  });

  it("the fixture backend enforces the same declaration rule as the core", async () => {
    const backend = new FixtureBackend();
    const draft = { title: "T", body: "Body.", language: "en", claims: [], media: [], citations: [], sources: [] };
    await expect(backend.publish(draft)).rejects.toThrow(/no-generated-content/);
    await expect(backend.publish({ ...draft, noGeneratedContent: true })).resolves.toHaveProperty("ref");
  });
});
