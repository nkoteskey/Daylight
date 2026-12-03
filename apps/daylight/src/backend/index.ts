import { isTauri } from "../lib/platform";
import type { Backend } from "./Backend";
import { FixtureBackend } from "./FixtureBackend";
import { TauriBackend } from "./TauriBackend";

export type { Backend } from "./Backend";
export { BackendProvider, useBackend } from "./BackendContext";
export { FixtureBackend, FIXTURE_SHARED_ID } from "./FixtureBackend";
export { TauriBackend } from "./TauriBackend";

/** Tauri when the shell is present; otherwise the fixture so `pnpm dev` shows everything. */
export function selectBackend(): Backend {
  return isTauri() ? new TauriBackend() : new FixtureBackend();
}
