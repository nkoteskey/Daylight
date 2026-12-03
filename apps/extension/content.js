// Daylight Verify — labels images on the page.
//
// The engine's four verdicts, plus two plain facts shown when the
// verdict is "unknown":
//   Signed by a known camera or app    — a valid signature from a signer on a trust list
//   The file says AI made it           — the file says it was generated or AI-edited
//   Camera capture, then an AI edit    — a verified capture with a declared AI edit
//   Signed, but not by a known signer  — signature intact, signer not on a trust list
//   Its record does not match the file — provenance present but fails validation
//   No record of how it was made       — unknown; not a judgement (hidden by default)
// Wording: docs/PLAIN_WORDS.md (same labels as the reader's Check screen).
// Statistical guesses never produce a label.

(() => {
  const MIN_SIZE = 120;
  const LABELS = {
    verified_origin: "Signed by a known camera or app",
    declared_ai: "The file says AI made it",
    mixed: "Camera capture, then an AI edit",
    unverified: "Signed, but not by a known signer",
    broken: "Its record does not match the file",
    unknown: "No record of how it was made",
  };

  // Display state: the verdict, refined for "unknown".
  function state(report) {
    if (report.verdict !== "unknown") return report.verdict;
    const kinds = new Set((report.findings ?? []).map((f) => f.kind));
    if (kinds.has("invalid_provenance")) return "broken";
    if (kinds.has("declares_origin")) return "unverified";
    return "unknown";
  }
  let settings = { enabled: true, showUnknown: false, blurDeclaredAi: false };
  const seen = new WeakSet();

  function send(msg) {
    return chrome.runtime.sendMessage(msg).catch(() => ({ error: "unavailable" }));
  }

  function describe(report) {
    const lines = [LABELS[state(report)]];
    for (const f of report.findings ?? []) {
      if (f.kind === "verified_origin") lines.push(`${f.scheme}: ${f.detail}`);
      if (f.kind === "declares_ai") lines.push(`${f.scheme}: declares ${f.detail}`);
      if (f.kind === "declares_origin") lines.push(`${f.scheme}: ${f.detail}`);
      if (f.kind === "invalid_provenance") lines.push(`${f.scheme}: a record is there but does not match the file`);
    }
    return lines.join("\n");
  }

  function place(img, report) {
    const verdict = report.verdict;
    const shown = state(report);
    if (shown === "unknown" && !settings.showUnknown) return;
    const chip = document.createElement("span");
    chip.className = `daylight-chip daylight-${shown}`;
    chip.textContent = LABELS[shown];
    chip.title = describe(report);
    chip.setAttribute("role", "note");
    const parent = img.parentElement;
    if (!parent) return;
    if (getComputedStyle(parent).position === "static") parent.classList.add("daylight-anchor");
    parent.appendChild(chip);
    img.dataset.daylightVerdict = verdict;
    applyBlur(img);
  }

  function applyBlur(img) {
    const blur = settings.enabled && settings.blurDeclaredAi && img.dataset.daylightVerdict === "declared_ai";
    img.classList.toggle("daylight-filtered", blur);
  }

  async function check(img) {
    if (seen.has(img)) return;
    const w = img.naturalWidth || img.width;
    const h = img.naturalHeight || img.height;
    if (w < MIN_SIZE || h < MIN_SIZE) return;
    const url = img.currentSrc || img.src;
    if (!url || url.startsWith("chrome-extension:")) return;
    seen.add(img);
    const res = await send({ type: "inspect", url });
    if (res?.report) place(img, res.report);
  }

  function scan(root) {
    if (!settings.enabled) return;
    for (const img of root.querySelectorAll?.("img") ?? []) {
      if (img.complete) check(img);
      else img.addEventListener("load", () => check(img), { once: true });
    }
  }

  chrome.runtime.onMessage.addListener((msg) => {
    if (msg?.type !== "settings") return;
    settings = msg.settings;
    for (const img of document.querySelectorAll("img[data-daylight-verdict]")) applyBlur(img);
    scan(document);
  });

  new MutationObserver((muts) => {
    for (const m of muts) for (const n of m.addedNodes) if (n.nodeType === 1) scan(n.tagName === "IMG" ? n.parentElement ?? n : n);
  }).observe(document.documentElement, { childList: true, subtree: true });

  send({ type: "get-settings" }).then((r) => {
    if (r?.settings) settings = r.settings;
    scan(document);
  });
})();
