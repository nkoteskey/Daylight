// Builds dist/index.js (ESM, dependencies bundled) and dist/embed.js
// (IIFE, global `Daylight`) with esbuild. Declarations come from tsc
// (see package.json "build").
import { build } from "esbuild";
import { rm, mkdir } from "node:fs/promises";

await rm("dist", { recursive: true, force: true });
await mkdir("dist", { recursive: true });

const common = {
  entryPoints: ["src/index.ts"],
  bundle: true,
  sourcemap: true,
  target: ["es2022", "chrome110", "firefox115", "safari16.4"],
  legalComments: "linked",
  logLevel: "info",
};

await build({ ...common, format: "esm", outfile: "dist/index.js" });
await build({ ...common, format: "iife", globalName: "Daylight", minify: true, outfile: "dist/embed.js" });
