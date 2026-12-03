import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";

/**
 * Copy guard (DESIGN_CONTRACT_SCORE §Copy guard; NORTH_STAR: no verdicts).
 * Greps the app and UI sources — and the built bundle when present — for
 * words that would turn a chain into a verdict. Absence is the signal.
 */
const FORBIDDEN = ["trust" + "worthy", "untrust" + "worthy", "fake " + "news", "true " + "story", "credible", "discredited", "red " + "flag", "green " + "light"];

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    const s = statSync(p);
    if (s.isDirectory()) {
      if (name === "node_modules" || name === "target") continue;
      walk(p, out);
    } else if (/\.(tsx?|css|html|js)$/.test(name) && !/\.test\.tsx?$/.test(name)) out.push(p);
  }
  return out;
}

const roots = [resolve(__dirname, ".."), resolve(__dirname, "../../../../packages/ui/src")];
const dist = resolve(__dirname, "../../dist");

describe("copy guard", () => {
  const files = roots.flatMap((r) => walk(r)).concat(existsSync(dist) ? walk(dist) : []);

  it("scans a meaningful set of files", () => {
    expect(files.length).toBeGreaterThan(20);
  });

  for (const word of FORBIDDEN) {
    it(`never uses "${word}"`, () => {
      const offenders = files.filter((f) => readFileSync(f, "utf8").toLowerCase().includes(word));
      expect(offenders).toEqual([]);
    });
  }
});
