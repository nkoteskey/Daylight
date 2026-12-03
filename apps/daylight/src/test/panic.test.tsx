import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { BackendProvider, FixtureBackend } from "../backend";
import { PanicButton } from "../components/PanicButton";

describe("PANIC", () => {
  it("is one gesture confirmed once, then executes and reports", async () => {
    const backend = new FixtureBackend();
    const panic = vi.spyOn(backend, "panic");
    render(
      <BackendProvider backend={backend}>
        <PanicButton />
      </BackendProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Start panic" }));
    expect(panic).not.toHaveBeenCalled();
    const dialog = screen.getByRole("dialog", { name: "Confirm panic" });
    expect(dialog).toHaveTextContent("Confirm once; there is no second prompt.");
    fireEvent.click(screen.getByRole("button", { name: "Confirm panic" }));
    await waitFor(() => expect(panic).toHaveBeenCalledTimes(1));
    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("3 devices removed. 4 channels burned.");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    // After PANIC the identity is gone and channels are burned.
    const who = await backend.whoami();
    expect(who.identity).toBeUndefined();
    expect((await backend.listInbox()).every((c) => c.state === "burned")).toBe(true);
  });

  it("cancel leaves everything intact", async () => {
    const backend = new FixtureBackend();
    const panic = vi.spyOn(backend, "panic");
    render(
      <BackendProvider backend={backend}>
        <PanicButton />
      </BackendProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Start panic" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(panic).not.toHaveBeenCalled();
    expect((await backend.whoami()).identity).toBeDefined();
  });
});
