/// <reference types="vite/client" />

interface Window {
  /** Set by the Tauri shell; absent in a plain browser, where FixtureBackend runs. */
  __TAURI__?: unknown;
  __TAURI_INTERNALS__?: unknown;
}
