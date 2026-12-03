import { fireEvent, render, screen } from "@testing-library/react";
import { ChainRule } from "./ChainRule";
import { PILLARS } from "./types";

const score = { capture: 16, storage: 20, identity: 0, edits: 20, citations: 13 };

describe("ChainRule", () => {
  it("renders five links in locked order and counts the lit ones", () => {
    const { container } = render(<ChainRule score={score} />);
    const links = container.querySelectorAll(".dl-chain__link");
    expect(links).toHaveLength(5);
    expect(Array.from(links).map((l) => l.getAttribute("data-pillar"))).toEqual(["capture", "storage", "identity", "edits", "citations"]);
    const lit = container.querySelectorAll('.dl-chain__link[data-lit="true"]');
    expect(lit).toHaveLength(4);
    // A link at 0 is still present as haze.
    expect(container.querySelector('.dl-chain__link[data-pillar="identity"]')).toHaveAttribute("data-lit", "false");
  });

  it("exposes the aggregate and each pillar in the accessible name", () => {
    render(<ChainRule score={score} />);
    const group = screen.getByRole("group");
    expect(group).toHaveAttribute(
      "aria-label",
      "Daylight Score 69 of 100. Capture Provenance 16 of 20, Storage Integrity 20 of 20, Identity Verification 0 of 20, Edit Integrity 20 of 20, Citation Density 13 of 20.",
    );
    expect(screen.getByLabelText("Identity Verification: 0 of 20")).toBeInTheDocument();
  });

  it("never renders a percentage sign and shows the number with / 100 inline", () => {
    const { container } = render(<ChainRule score={score} />);
    expect(container.textContent).not.toContain("%");
    expect(container.querySelector(".dl-chain__num")?.textContent).toBe("69 / 100");
  });

  it("feed scale shows the number only and no labels", () => {
    const { container } = render(<ChainRule score={score} scale="feed" />);
    expect(container.querySelector(".dl-chain__num")?.textContent).toBe("69");
    expect(container.querySelector(".dl-chain__labels")).toBeNull();
  });

  it("expands a pillar to its fact from the legend, and from the drawn link", () => {
    const { container } = render(<ChainRule score={score} facts={{ capture: "Capture: 4 of 5 media items verified" }} />);
    const entry = screen.getByRole("button", { name: /^Capture Provenance 16 of 20/ });
    expect(entry).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(entry);
    expect(entry).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Capture: 4 of 5 media items verified")).toBeInTheDocument();
    fireEvent.click(entry);
    expect(screen.queryByText("Capture: 4 of 5 media items verified")).toBeNull();
    // The drawn link is a pointer shortcut, out of the tab order.
    const link = container.querySelector('.dl-chain__link[data-pillar="capture"]') as HTMLElement;
    expect(link).toHaveAttribute("tabindex", "-1");
    fireEvent.click(link);
    expect(screen.getByText("Capture: 4 of 5 media items verified")).toBeInTheDocument();
  });

  it("the full legend names every pillar in readable words with what it checks", () => {
    render(<ChainRule score={score} />);
    const items = screen.getAllByRole("listitem");
    expect(items.map((li) => li.querySelector(".dl-chain__name")?.textContent)).toEqual([
      "Capture Provenance",
      "Storage Integrity",
      "Identity Verification",
      "Edit Integrity",
      "Citation Density",
    ]);
    expect(items[0]?.querySelector(".dl-chain__value")?.textContent).toBe("16 of 20");
    for (const p of PILLARS) expect(screen.getByText(p.explain)).toBeInTheDocument();
    // Plain words never pass judgment.
    for (const p of PILLARS) expect(p.explain).not.toMatch(/\b(true|real|genuine|trust|trustworthy|reliable|accurate|fake)\b/i);
  });

  it("the compact legend shows short names and values on one line, no sentences", () => {
    const { container } = render(<ChainRule score={score} legend="compact" />);
    expect(container.querySelector(".dl-chain__labels--compact")).not.toBeNull();
    expect(Array.from(container.querySelectorAll(".dl-chain__name")).map((n) => n.textContent)).toEqual(["Capture", "Storage", "Identity", "Edits", "Citations"]);
    expect(container.querySelector(".dl-chain__explain")).toBeNull();
  });

  it("sets --t per link to pillar / 20", () => {
    const { container } = render(<ChainRule score={score} />);
    const storage = container.querySelector('.dl-chain__link[data-pillar="storage"]') as HTMLElement;
    const citations = container.querySelector('.dl-chain__link[data-pillar="citations"]') as HTMLElement;
    expect(storage.style.getPropertyValue("--t")).toBe("1");
    expect(citations.style.getPropertyValue("--t")).toBe("0.65");
  });
});
