import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { DEMO_INVITE_PAYLOAD, FixtureBackend } from '../backend';
import { copy } from '../copy';

export function mount(backend: FixtureBackend) {
  const user = userEvent.setup();
  const view = render(<App backend={backend} demoPayload={DEMO_INVITE_PAYLOAD} />);
  return { user, view };
}

/** Open → paste (the demo invite) → (hiding) → compose, returning once the
 *  compose heading shows. Scan is hidden on the open screen while S-27 is
 *  a stub (owner decision, 2026-09-13), so every test that
 *  needs to reach compose goes in through paste instead. */
export async function reachCompose(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: copy.open.paste }));
  await user.click(await screen.findByRole('button', { name: copy.paste.demo }));
  const understand = await screen.findByRole('button', { name: copy.hiding.understand }, { timeout: 2000 }).catch(() => null);
  if (understand) await user.click(understand);
  await screen.findByRole('heading', { name: copy.compose.heading });
}
