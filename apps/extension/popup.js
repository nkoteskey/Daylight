const KEYS = ["enabled", "blurDeclaredAi", "showUnknown"];

const { settings } = await chrome.runtime.sendMessage({ type: "get-settings" });
for (const key of KEYS) {
  const box = document.getElementById(key);
  box.checked = Boolean(settings?.[key]);
  box.addEventListener("change", () =>
    chrome.runtime.sendMessage({ type: "set-settings", settings: { [key]: box.checked } }),
  );
}

const about = await chrome.runtime.sendMessage({ type: "about" });
if (about?.version) {
  document.getElementById("about").textContent =
    `engine ${about.version} · ${about.adapters.join(", ")}`;
}
