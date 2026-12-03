import { cleanup, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { FixtureBackend } from '../backend';
import { copy } from '../copy';
import { mount, reachCompose } from './helpers';

afterEach(cleanup);

const SECRET = 'The permits were backdated.';

describe('offline queue', () => {
  it('queues a sealed envelope when offline, shows only a count, and flushes when connected', async () => {
    const backend = new FixtureBackend({ online: false });
    const { user } = mount(backend);
    await reachCompose(user);

    expect(screen.getByText(copy.offline.line)).toBeInTheDocument();
    await user.type(screen.getByLabelText(copy.compose.messageLabel), SECRET);
    await user.click(screen.getByRole('button', { name: copy.compose.send('Anika') }));

    // Queued: one line, a count, "Send when connected". No plaintext anywhere.
    expect(await screen.findByRole('heading', { name: copy.sent.queuedLine })).toBeInTheDocument();
    expect(screen.getByText(copy.sent.queuedCount(1))).toBeInTheDocument();
    expect(document.body.textContent).not.toContain(SECRET);
    expect(document.body.textContent).not.toContain('backdated');
    const items = await backend.queueList();
    expect(items).toHaveLength(1);
    expect(Object.keys(items[0]!).sort()).toEqual(['bytes', 'id']);

    // Still offline: pressing the button changes nothing but the line.
    await user.click(screen.getByRole('button', { name: copy.sent.sendWhenConnected }));
    expect(await screen.findByText(copy.sent.stillOffline)).toBeInTheDocument();
    expect(screen.getByText(copy.sent.queuedCount(1))).toBeInTheDocument();

    // Connectivity returns; flush.
    backend.setOnline(true);
    await user.click(screen.getByRole('button', { name: copy.sent.sendWhenConnected }));
    expect(await screen.findByText(copy.sent.flushed(1))).toBeInTheDocument();
    expect(await backend.queueList()).toHaveLength(0);
    expect(screen.queryByText(copy.sent.queuedCount(1))).toBeNull();
    expect(screen.queryByRole('button', { name: copy.sent.sendWhenConnected })).toBeNull();
  });

  it('"Save for later (sealed)" queues without sending, even when online', async () => {
    const backend = new FixtureBackend({ online: true });
    const { user } = mount(backend);
    await reachCompose(user);
    await user.type(screen.getByLabelText(copy.compose.messageLabel), SECRET);
    await user.click(screen.getByRole('button', { name: copy.compose.saveForLater }));
    expect(await screen.findByRole('heading', { name: copy.sent.queuedLine })).toBeInTheDocument();
    expect(screen.getByText(copy.sent.queuedCount(1))).toBeInTheDocument();
    expect(document.body.textContent).not.toContain(SECRET);
    expect(await backend.queueList()).toHaveLength(1);
  });

  it('"Delete everything" is on the queued screen and empties the queue after one inline confirm', async () => {
    const backend = new FixtureBackend({ online: false });
    const { user } = mount(backend);
    await reachCompose(user);
    await user.type(screen.getByLabelText(copy.compose.messageLabel), SECRET);
    await user.click(screen.getByRole('button', { name: copy.compose.send('Anika') }));
    await screen.findByRole('heading', { name: copy.sent.queuedLine });

    await user.click(screen.getByRole('button', { name: copy.settings.deleteEverything }));
    expect(screen.getByText(copy.settings.deleteConfirm)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: copy.settings.deleteNow }));
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(await backend.queueList()).toHaveLength(0);
    expect((await backend.state()).understood).toBe(false);
  });
});
