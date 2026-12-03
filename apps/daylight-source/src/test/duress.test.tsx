import { cleanup, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { FixtureBackend } from '../backend';
import { copy } from '../copy';
import { mount, reachCompose } from './helpers';

afterEach(cleanup);

async function protect(user: ReturnType<typeof mount>['user'], passcode: string, duress: string) {
  await user.click(await screen.findByRole('button', { name: copy.settings.entry }));
  await user.click(await screen.findByRole('button', { name: copy.settings.protect }));
  await user.type(screen.getByLabelText(copy.protect.passcodeLabel), passcode);
  await user.type(screen.getByLabelText(copy.protect.duressLabel), duress);
  await user.click(screen.getByRole('button', { name: copy.protect.save }));
  expect(await screen.findByText(copy.protect.saved)).toBeInTheDocument();
}

describe('Protect this app', () => {
  it('the second passcode empties the app and opens it as new, saying nothing', async () => {
    const backend = new FixtureBackend({ online: false });
    const { user, view } = mount(backend);

    await protect(user, 'tulip-1', 'ember-2');
    expect((await backend.state()).locked).toBe(true);
    expect((await backend.state()).duressSet).toBe(true);

    // Something is waiting in the queue and the hiding screen was acknowledged.
    await user.click(screen.getByRole('button', { name: copy.settings.back }));
    await user.click(await screen.findByRole('button', { name: copy.settings.back }));
    await reachCompose(user);
    await user.type(screen.getByLabelText(copy.compose.messageLabel), 'kept on the phone');
    await user.click(screen.getByRole('button', { name: copy.compose.saveForLater }));
    await screen.findByRole('heading', { name: copy.sent.queuedLine });
    expect(await backend.queueList()).toHaveLength(1);

    // Relaunch: the lock gate.
    view.unmount();
    cleanup();
    const again = mount(backend);
    const field = await screen.findByLabelText(copy.lock.label);
    expect(document.body.textContent).not.toMatch(/second|duress|empt/i);

    // Wrong passcode: one still line.
    await again.user.type(field, 'nope');
    await again.user.click(screen.getByRole('button', { name: copy.lock.open }));
    expect(await screen.findByText(copy.lock.wrong)).toBeInTheDocument();

    // Duress passcode: the app is empty and opens as if new. No message.
    await again.user.type(screen.getByLabelText(copy.lock.label), 'ember-2');
    await again.user.click(screen.getByRole('button', { name: copy.lock.open }));
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/wiped|emptied|deleted/i);
    const s = await backend.state();
    expect(s).toMatchObject({ locked: false, duressSet: false, queued: 0, understood: false });
    expect(await backend.queueList()).toHaveLength(0);

    // No passcode any more: a further relaunch opens straight to Open.
    again.view.unmount();
    cleanup();
    mount(backend);
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
  });

  it('the first passcode opens the app with everything intact', async () => {
    const backend = new FixtureBackend({ online: false });
    const { user, view } = mount(backend);
    await protect(user, 'tulip-1', 'ember-2');
    await backend.seal(await backend.scanInvite(), { text: 'still here', attachments: [] });

    view.unmount();
    cleanup();
    const again = mount(backend);
    await again.user.type(await screen.findByLabelText(copy.lock.label), 'tulip-1');
    await again.user.click(screen.getByRole('button', { name: copy.lock.open }));
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(await backend.queueList()).toHaveLength(1);
    expect((await backend.state()).locked).toBe(true);
  });

  it('refuses a second passcode without a first, and identical passcodes', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await user.click(await screen.findByRole('button', { name: copy.settings.entry }));
    await user.click(await screen.findByRole('button', { name: copy.settings.protect }));

    await user.type(screen.getByLabelText(copy.protect.duressLabel), 'ember-2');
    await user.click(screen.getByRole('button', { name: copy.protect.save }));
    expect(await screen.findByText(copy.protect.duressNeedsPasscode)).toBeInTheDocument();

    await user.type(screen.getByLabelText(copy.protect.passcodeLabel), 'ember-2');
    await user.click(screen.getByRole('button', { name: copy.protect.save }));
    expect(await screen.findByText(copy.protect.mismatch)).toBeInTheDocument();
    expect((await backend.state()).locked).toBe(false);
  });
});
