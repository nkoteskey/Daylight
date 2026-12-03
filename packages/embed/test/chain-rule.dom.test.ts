// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { renderChainRule, chainRuleLabel, litCount, CHAIN_RULE_CSS } from "../src/chain-rule.js";
import { mountEmbed, EMBED_CSS } from "../src/embed.js";
import { copy } from "../src/copy.js";
import { PILLARS, PILLAR_EXPLAIN } from "../src/score.js";
import { vectors, packagePath } from "./vectors.js";

const score = { capture: 20, storage: 20, identity: 8, edits: 20, citations: 13 }; // 81

function host(): HTMLElement {
  const el = document.createElement("div");
  document.body.appendChild(el);
  return el;
}

describe("the chain rule (DESIGN_CONTRACT_SCORE §The chain rule)", () => {
  it("renders five links in locked order, lit to t = pillar / 20", () => {
    const el = host();
    renderChainRule(el, score);
    const links = el.querySelectorAll(".dl-chain__links .dl-chain__link");
    expect(links.length).toBe(5);
    expect([...links].map((l) => (l as HTMLElement).dataset["pillar"])).toEqual(["capture", "storage", "identity", "edits", "citations"]);
    expect([...links].map((l) => (l as HTMLElement).style.getPropertyValue("--t"))).toEqual(["1.000", "1.000", "0.400", "1.000", "0.650"]);
    expect(el.querySelector(".dl-chain__links")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("is an accessible group with the score and lit-link count in its name", () => {
    const el = host();
    renderChainRule(el, score);
    expect(el.getAttribute("role")).toBe("group");
    expect(el.getAttribute("aria-label")).toBe("Daylight Score 81 of 100, 4 of 5 links lit");
    expect(chainRuleLabel(score)).toBe(copy.ariaLabel(81, 4));
    expect(litCount({ capture: 0, storage: 10, identity: 9, edits: 20, citations: 0 })).toBe(2);
  });

  it("shows the number as NN / 100 in mono, never a percent, never bold inline", () => {
    const el = host();
    renderChainRule(el, score);
    const num = el.querySelector(".dl-chain__num")!;
    expect(num.textContent).toBe("81 / 100");
    expect(num.textContent).not.toContain("%");
    expect(CHAIN_RULE_CSS).toMatch(/\.dl-chain__num b\{font-weight:500/);
    expect(CHAIN_RULE_CSS).toMatch(/--dl-ff-mono/);
  });

  it("pillar explanations match the app's legend word for word", () => {
    // packages/ui/src/types.ts PILLARS[].explain is the other copy; the
    // embed carries its own so outside sites need no React bundle.
    const ui = readFileSync(packagePath("..", "ui", "src", "types.ts"), "utf8");
    for (const p of PILLARS) {
      expect(ui).toContain(`explain: ${JSON.stringify(PILLAR_EXPLAIN[p])}`);
    }
  });

  it("labels are readable: no small caps, nothing under 14px", () => {
    for (const css of [CHAIN_RULE_CSS, EMBED_CSS]) {
      expect(css).not.toMatch(/text-transform:\s*uppercase/);
      expect(css).not.toMatch(/font-size:\s*1[0-3]px/);
    }
    // Faded text is hard to read; quiet text takes a colour, never opacity.
    expect(EMBED_CSS).not.toMatch(/opacity/);
  });

  it("labels row carries names and values; each link expands to its facts", () => {
    const el = host();
    const handle = renderChainRule(el, score, {
      pillarFacts: { capture: ["Capture chain verified: 4 of 5 media items."], identity: ["Identity stack: 2 attestations."] },
    });
    const labels = el.querySelectorAll("button.dl-chain__label");
    expect(labels.length).toBe(5);
    expect([...labels].map((b) => b.querySelector("span")?.textContent)).toEqual(["Capture", "Storage", "Identity", "Edits", "Citations"]);
    expect([...labels].map((b) => b.querySelector("b")?.textContent)).toEqual(["20", "20", "8", "20", "13"]);
    expect(labels[2]?.getAttribute("aria-label")).toBe("Identity Verification, 8 of 20");
    const facts = el.querySelector(".dl-chain__facts") as HTMLElement;
    expect(facts.hidden).toBe(true);
    (labels[0] as HTMLButtonElement).click();
    expect(labels[0]?.getAttribute("aria-expanded")).toBe("true");
    expect(labels[0]?.getAttribute("aria-controls")).toBe(facts.id);
    expect(facts.hidden).toBe(false);
    expect(facts.querySelector("h4")?.textContent).toBe("Capture Provenance · 20 of 20");
    expect(facts.querySelector("p")?.textContent).toBe(PILLAR_EXPLAIN.capture);
    expect(facts.querySelector("li")?.textContent).toBe("Capture chain verified: 4 of 5 media items.");
    (labels[3] as HTMLButtonElement).click();
    expect(facts.querySelector("li")?.textContent).toBe(copy.noFacts);
    handle.expand(null);
    expect(facts.hidden).toBe(true);
  });

  it("scales: card is number only with no labels; hero has small '/ 100'", () => {
    const card = host();
    renderChainRule(card, score, { scale: "card" });
    expect(card.classList.contains("dl-chain--card")).toBe(true);
    expect(card.querySelector(".dl-chain__labels")).toBeNull();
    expect(card.querySelector(".dl-chain__num")?.textContent).toBe("81");
    expect(CHAIN_RULE_CSS).toMatch(/\.dl-chain--card \.dl-chain__links\{height:2px\}/);
    const hero = host();
    renderChainRule(hero, score, { scale: "hero" });
    expect(hero.querySelector(".dl-chain__num small")?.textContent).toBe(" / 100");
    expect(CHAIN_RULE_CSS).toMatch(/\.dl-chain--hero \.dl-chain__links\{height:8px;gap:10px\}/);
    expect(CHAIN_RULE_CSS).toMatch(/\.dl-chain--hero \.dl-chain__num\{font-size:40px\}/);
  });

  it("inlines the tokens with a paper/night scheme and honours reduced motion", () => {
    const el = host();
    renderChainRule(el, score, { theme: "dark" });
    expect(el.getAttribute("data-dl-theme")).toBe("dark");
    const style = document.getElementById("dl-chain-style");
    expect(style).not.toBeNull();
    renderChainRule(host(), score);
    expect(document.querySelectorAll("#dl-chain-style").length).toBe(1);
    for (const token of ["#F4B860", "#C77A28", "#2A2118", "#EADFC6", "#0A0E1A", "#FAF7F0", "#E8E4D9", "#0F1623", "244,184,96"]) {
      expect(CHAIN_RULE_CSS).toContain(token);
    }
    expect(CHAIN_RULE_CSS).toMatch(/prefers-color-scheme:dark/);
    expect(CHAIN_RULE_CSS).toMatch(/prefers-reduced-motion:no-preference/);
    expect(CHAIN_RULE_CSS).toMatch(/400ms/);
    expect(CHAIN_RULE_CSS).not.toMatch(/(red|green|yellow)\b/i);
  });

  it("updates in place", () => {
    const el = host();
    const h = renderChainRule(el, score);
    h.update({ capture: 0, storage: 0, identity: 0, edits: 0, citations: 0 });
    expect(el.getAttribute("aria-label")).toBe("Daylight Score 0 of 100, 0 of 5 links lit");
    expect((el.querySelector(".dl-chain__link") as HTMLElement).style.getPropertyValue("--t")).toBe("0.000");
    h.destroy();
    expect(el.childElementCount).toBe(0);
    expect(el.getAttribute("role")).toBeNull();
  });
});

describe("mountEmbed", () => {
  it("verifies a bundle and renders the chain rule with a byline block", async () => {
    const el = host();
    const h = await mountEmbed(el, { bundleJson: JSON.stringify(vectors.bundle), formatDate: () => "5 September 2026" });
    expect(h.report.ok).toBe(true);
    expect(el.querySelector(".dl-embed__title")?.textContent).toBe("The river that disappeared from the maps");
    const byline = el.querySelector(".dl-embed__byline")!;
    expect(byline.querySelector(".dl-embed__name")?.textContent).toBe("Anika Sharma");
    expect(byline.querySelector(".dl-embed__fp")?.textContent).toBe(vectors.identities["anika"]!.fingerprint);
    expect((byline.querySelector(".dl-embed__fp") as HTMLElement).dataset["dlGap"]).toBe("four-word-address");
    expect(el.querySelector(".dl-chain")?.getAttribute("aria-label")).toBe(`Daylight Score ${vectors.bundle_expected.aggregate} of 100, 2 of 5 links lit`);
    expect(el.querySelector(".dl-embed__status")?.textContent).toContain(`Verified in this browser, offline: ${vectors.bundle.records.length} records, 2 blobs.`);
    expect(el.querySelector(".dl-embed__status")?.textContent).toContain("Version 2 of 2");
    expect(el.querySelectorAll(".dl-embed__history li").length).toBe(2);
    h.destroy();
  });

  it("fetches by URL and reports fetch failures without throwing", async () => {
    const el = host();
    const h = await mountEmbed(el, {
      bundleUrl: "/bundle.json",
      fetch: async () => ({ ok: true, status: 200, text: async () => JSON.stringify(vectors.bundle) }),
    });
    expect(h.report.ok).toBe(true);
    const bad = await mountEmbed(host(), { bundleUrl: "/nope", fetch: async () => ({ ok: false, status: 404, text: async () => "" }) });
    expect(bad.report.ok).toBe(false);
    expect(bad.el.textContent).toContain("Could not load");
    // Presenting the first version lists the later one in the history.
    const first = await mountEmbed(host(), { bundleJson: JSON.stringify({ ...vectors.bundle, root: vectors.bundle_expected.thread_root }), formatDate: () => "d" });
    expect(first.el.querySelector(".dl-embed__status")?.textContent).toContain("Version 1 of 2");
    expect(first.el.querySelectorAll(".dl-embed__history li").length).toBe(2);
    expect(first.el.querySelector(".dl-embed__history li[aria-current]")?.textContent).toContain("first publication");
  });
});

describe("copy guard (DESIGN_CONTRACT_SCORE §Copy guard)", () => {
  const srcDir = packagePath("src") + "/";
  const banned = /trustworth|untrustworth|credib|discredit|red flag|green light|\bwarning\b|good journalism|bad journalism/i;

  it("no source file passes a verdict", () => {
    for (const f of readdirSync(srcDir)) {
      const text = readFileSync(join(srcDir, f), "utf8");
      expect(text, f).not.toMatch(banned);
    }
  });

  it("no user-visible string says true or false", () => {
    const text = readFileSync(join(srcDir, "copy.ts"), "utf8");
    const strings = text.match(/"[^"\n]*"|`[^`]*`/g) ?? [];
    for (const s of strings) expect(s).not.toMatch(/\b(true|false)\b/i);
  });
});
