import type { Backend } from './Backend';
import { FixtureBackend } from './FixtureBackend';
import { hasTauri, TauriBackend } from './TauriBackend';

export type { Backend } from './Backend';
export { FixtureBackend, DEMO_INVITE_PAYLOAD } from './FixtureBackend';
export { TauriBackend, TAURI_COMMANDS } from './TauriBackend';

declare global {
  interface Window {
    /** Browser-dev handle on the fixture: `__daylightFixture.setOnline(false)`. */
    __daylightFixture?: FixtureBackend;
  }
}

/** Picks the Tauri backend inside the shell, the fixture everywhere else. */
export function createBackend(): { backend: Backend; fixture: FixtureBackend | null } {
  if (hasTauri()) return { backend: new TauriBackend(), fixture: null };
  const fixture = new FixtureBackend({ latencyMs: 400 });
  if (typeof window !== 'undefined') window.__daylightFixture = fixture;
  return { backend: fixture, fixture };
}
