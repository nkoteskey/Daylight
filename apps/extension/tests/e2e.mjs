// End-to-end check: load the extension into Chromium and confirm each
// fixture image gets the right label.
//
//   ./scripts/build-verify-wasm.sh
//   node apps/extension/tests/e2e.mjs
//
// Needs Playwright with its Chromium build (not the headless shell,
// which can't load extensions).
import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const ext = resolve(here, "..");
const signed = readFileSync(resolve(here, "../../../crates/daylight-c2pa/tests/fixtures/c2pa-signed-sample.jpg"));

// Remove APP11 segments (where C2PA lives) to get a plain JPEG.
function stripC2pa(jpeg) {
  const out = [jpeg.subarray(0, 2)];
  let i = 2;
  while (i < jpeg.length) {
    const marker = jpeg[i + 1];
    if (marker === 0xda) { out.push(jpeg.subarray(i)); break; }
    const len = jpeg.readUInt16BE(i + 2);
    if (marker !== 0xeb) out.push(jpeg.subarray(i, i + 2 + len));
    i += 2 + len;
  }
  return Buffer.concat(out);
}

function withAiDeclaration(jpeg) {
  const xmp = Buffer.from(
    'http://ns.adobe.com/xap/1.0/\0<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">' +
      '<rdf:Description xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/" ' +
      'Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/></rdf:RDF></x:xmpmeta>',
    "binary",
  );
  const header = Buffer.from([0xff, 0xe1, 0, 0]);
  header.writeUInt16BE(xmp.length + 2, 2);
  return Buffer.concat([jpeg.subarray(0, 2), header, xmp, jpeg.subarray(2)]);
}

const plain = stripC2pa(signed);
const tampered = Buffer.from(signed);
tampered[tampered.length - 100] ^= 0xff;
const files = {
  "/signed.jpg": signed,
  "/plain.jpg": plain,
  "/generated.jpg": withAiDeclaration(plain),
  "/tampered.jpg": tampered,
};
const expected = {
  signed: "Signed, but not by a known signer",
  generated: "The file says AI made it",
  plain: "No record of how it was made",
  tampered: "Its record does not match the file",
};
const html = `<!doctype html><body>${Object.keys(expected)
  .map((id) => `<div><img id="${id}" src="/${id}.jpg" width="300"></div>`)
  .join("")}</body>`;

const server = createServer((req, res) => {
  const body = files[req.url];
  if (body) { res.writeHead(200, { "content-type": "image/jpeg" }); res.end(body); }
  else if (req.url === "/") { res.writeHead(200, { "content-type": "text/html" }); res.end(html); }
  else { res.writeHead(404); res.end(); }
}).listen(0);
const origin = `http://127.0.0.1:${server.address().port}`;

const ctx = await chromium.launchPersistentContext("", {
  headless: true,
  channel: "chromium",
  args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`],
});
try {
  const sw = ctx.serviceWorkers()[0] ?? (await ctx.waitForEvent("serviceworker"));
  const popup = await ctx.newPage();
  await popup.goto(`chrome-extension://${new URL(sw.url()).host}/popup.html`);
  await popup.check("#showUnknown");
  await popup.check("#blurDeclaredAi");
  await popup.close();

  const page = await ctx.newPage();
  await page.goto(origin);
  await page.waitForFunction((n) => document.querySelectorAll(".daylight-chip").length === n, Object.keys(expected).length, { timeout: 30000 });
  let failed = 0;
  for (const [id, label] of Object.entries(expected)) {
    const got = await page.$eval(`#${id}`, (img) => img.parentElement.querySelector(".daylight-chip")?.textContent);
    const ok = got === label;
    if (!ok) failed++;
    console.log(`${ok ? "ok  " : "FAIL"} ${id}: ${got}`);
  }
  const blurred = await page.$eval("#generated", (img) => img.classList.contains("daylight-filtered"));
  console.log(`${blurred ? "ok  " : "FAIL"} generated image blurred`);
  if (failed || !blurred) process.exitCode = 1;
} finally {
  await ctx.close();
  server.close();
}
