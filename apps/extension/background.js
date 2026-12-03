// Daylight Verify — background worker.
//
// Fetches image bytes the page already loaded, runs the verification
// engine (WebAssembly, on this device), and returns a report. Nothing
// is sent anywhere: no Daylight server exists to send it to.
//
// Settings live in chrome.storage.session: in memory for this browser
// session only, never written to disk (Daylight keeps no browser
// persistence outside its Autonomi adapter).

import init, { inspect, adapters, version } from "./engine/daylight_verify_wasm.js";

const DEFAULTS = { enabled: true, showUnknown: false, blurDeclaredAi: false };
const MAX_BYTES = 25 * 1024 * 1024;

let ready = null;
function engine() {
  ready ??= init({ module_or_path: chrome.runtime.getURL("engine/daylight_verify_wasm_bg.wasm") });
  return ready;
}

// Per-session cache of reports by URL, bounded.
const cache = new Map();
function remember(url, report) {
  cache.set(url, report);
  if (cache.size > 500) cache.delete(cache.keys().next().value);
}

async function settings() {
  const stored = await chrome.storage.session.get("settings");
  return { ...DEFAULTS, ...(stored.settings ?? {}) };
}

async function inspectUrl(url) {
  if (cache.has(url)) return cache.get(url);
  await engine();
  const resp = await fetch(url, { credentials: "omit", cache: "force-cache" });
  if (!resp.ok) throw new Error(`fetch ${resp.status}`);
  const len = Number(resp.headers.get("content-length") ?? 0);
  if (len > MAX_BYTES) throw new Error("too large");
  const bytes = new Uint8Array(await resp.arrayBuffer());
  if (bytes.length > MAX_BYTES) throw new Error("too large");
  const mime = (resp.headers.get("content-type") ?? "").split(";")[0] || undefined;
  const report = JSON.parse(inspect(bytes, mime));
  remember(url, report);
  return report;
}

chrome.runtime.onMessage.addListener((msg, _sender, reply) => {
  (async () => {
    switch (msg?.type) {
      case "inspect":
        return { report: await inspectUrl(msg.url) };
      case "get-settings":
        return { settings: await settings() };
      case "set-settings": {
        const next = { ...(await settings()), ...msg.settings };
        await chrome.storage.session.set({ settings: next });
        const tabs = await chrome.tabs.query({});
        for (const t of tabs) {
          chrome.tabs.sendMessage(t.id, { type: "settings", settings: next }).catch(() => {});
        }
        return { settings: next };
      }
      case "about":
        await engine();
        return { version: version(), adapters: JSON.parse(adapters()) };
      default:
        return { error: "unknown message" };
    }
  })()
    .then(reply)
    .catch((e) => reply({ error: String(e?.message ?? e) }));
  return true; // async reply
});
