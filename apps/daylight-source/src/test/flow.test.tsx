import { cleanup, screen } from '@testing-library/react';
import type userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { FixtureBackend } from '../backend';
import { copy } from '../copy';
import { mount } from './helpers';

afterEach(cleanup);

/** Open → paste (the demo invite) → (hiding) → compose. Scan is hidden on
 *  the open screen while S-27 is a stub
 *  (owner decision, 2026-09-13); paste is how every test
 *  below reaches compose. */
async function pasteDemo(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: copy.open.paste }));
  await user.click(await screen.findByRole('button', { name: copy.paste.demo }));
}

describe('open screen: paste-only until scan ships', () => {
  it('has no Scan button', async () => {
    const backend = new FixtureBackend();
    mount(backend);
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: copy.open.scan })).toBeNull();
    expect(screen.getByRole('button', { name: copy.open.paste })).toBeInTheDocument();
  });

  it('the paste path still completes end to end', async () => {
    const backend = new FixtureBackend({ online: true });
    const { user } = mount(backend);
    await pasteDemo(user);
    const understand = await screen.findByRole('button', { name: copy.hiding.understand }, { timeout: 2000 }).catch(() => null);
    if (understand) await user.click(understand);
    await screen.findByRole('heading', { name: copy.compose.heading });
    await user.type(screen.getByLabelText(copy.compose.messageLabel), 'The permits were backdated.');
    await user.click(screen.getByRole('button', { name: copy.compose.send('Anika') }));
    expect(await screen.findByRole('heading', { name: copy.sent.sentLine })).toBeInTheDocument();
    expect(await backend.queueList()).toHaveLength(0);
  });
});

describe('paste → understand → compose → send', () => {
  it('walks the whole flow and shows the hiding screen exactly once', async () => {
    const backend = new FixtureBackend({ online: true });
    const { user } = mount(backend);

    // 1. Open: one sentence, one button (paste; scan is hidden — S-27), no account prompt.
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(screen.queryByText(/account/i)).toBeNull();
    await pasteDemo(user);

    // 2. Hiding: shown before the first submission; a single "I understand".
    expect(await screen.findByRole('heading', { name: copy.hiding.heading })).toBeInTheDocument();
    for (const s of [...copy.hiding.hidden, ...copy.hiding.notHidden]) {
      expect(screen.getByText(s)).toBeInTheDocument();
    }
    expect(screen.getAllByRole('button').filter((b) => b.textContent === copy.hiding.understand)).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: copy.hiding.understand }));

    // 3. Compose: locked copy, fingerprint from the invite, send.
    expect(await screen.findByRole('heading', { name: copy.compose.heading })).toBeInTheDocument();
    expect(screen.getByText(copy.compose.subtext)).toBeInTheDocument();
    expect(screen.getByText(copy.compose.footer)).toBeInTheDocument();
    expect(screen.getByText('Anika Sharma')).toBeInTheDocument();
    const invite = await backend.parseInvite(await backend.scanInvite());
    expect(screen.getByText(new RegExp(invite.fingerprint.replace(/·/g, '·')))).toBeInTheDocument();
    // The four groups sit in one unbreakable run, under their label.
    expect(screen.getByText(invite.fingerprint)).toHaveClass('fingerprint-groups');
    expect(invite.fingerprint).toMatch(/^[0-9a-f]{4} · [0-9a-f]{4} · [0-9a-f]{4} · [0-9a-f]{4}$/);

    await user.type(screen.getByLabelText(copy.compose.messageLabel), 'The permits were backdated.');
    await user.click(screen.getByRole('button', { name: copy.compose.send('Anika') }));

    // 4. Sent: one line. Nothing left in the queue.
    expect(await screen.findByRole('heading', { name: copy.sent.sentLine })).toBeInTheDocument();
    expect(await backend.queueList()).toHaveLength(0);
    expect(screen.queryByText(/backdated/)).toBeNull();
    expect(screen.getByRole('button', { name: copy.settings.deleteEverything })).toBeInTheDocument();

    // The hiding screen is not shown again on the next submission.
    await user.click(screen.getByRole('button', { name: copy.sent.another }));
    await pasteDemo(user);
    expect(await screen.findByRole('heading', { name: copy.compose.heading })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: copy.hiding.understand })).toBeNull();
  });

  it('refuses to send an empty submission and says so without moving on', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await pasteDemo(user);
    await user.click(await screen.findByRole('button', { name: copy.hiding.understand }));
    await user.click(await screen.findByRole('button', { name: copy.compose.send('Anika') }));
    expect(screen.getByText(copy.compose.empty)).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: copy.compose.heading })).toBeInTheDocument();
    // The note goes as soon as there is something to send.
    await user.type(screen.getByLabelText(copy.compose.messageLabel), 'x');
    expect(screen.queryByText(copy.compose.empty)).toBeNull();
  });

  it('pasting an invalid invite stays on the paste screen with one plain line', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await user.click(await screen.findByRole('button', { name: copy.open.paste }));
    await user.type(screen.getByRole('textbox'), 'not an invite');
    await user.click(screen.getByRole('button', { name: copy.paste.continue }));
    expect(await screen.findByText(copy.paste.invalid)).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: copy.paste.heading })).toBeInTheDocument();
  });

  it('attaches a file, reports what stripping covers, and seals it', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await pasteDemo(user);
    await user.click(await screen.findByRole('button', { name: copy.hiding.understand }));
    await screen.findByRole('heading', { name: copy.compose.heading });

    const photo = new File([new Uint8Array([0xff, 0xd8, 0xff, 0xe1])], 'site.jpg', { type: 'image/jpeg' });
    await user.upload(screen.getByLabelText(copy.compose.attach), photo);
    expect(await screen.findByText('site.jpg')).toBeInTheDocument();
    expect(screen.getByText(copy.compose.attached(1))).toBeInTheDocument();
    expect(screen.getByText(copy.compose.stripping, { exact: false })).toBeInTheDocument();

    const sealed = await backend.seal(await backend.scanInvite(), {
      text: '',
      attachments: [{ name: 'site.jpg', mime: 'image/jpeg', bytes: new Uint8Array(4) }],
    });
    expect(sealed.stripped).toEqual([{ name: 'site.jpg', removed: ['exif', 'xmp'] }]);
  });
});

describe('the header exit on flow screens', () => {
  it('Close sits in the header on paste, what is hidden and compose; Settings on the others', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    const header = () => screen.getByRole('banner');
    const inHeader = (name: string) =>
      screen.queryAllByRole('button', { name }).filter((b) => header().contains(b)).length;

    await screen.findByRole('heading', { name: copy.open.lead });
    expect(screen.getByText(copy.open.need)).toBeInTheDocument();
    expect(inHeader(copy.settings.entry)).toBe(1);
    expect(inHeader(copy.settings.close)).toBe(0);

    await user.click(screen.getByRole('button', { name: copy.open.paste }));
    await screen.findByRole('heading', { name: copy.paste.heading });
    expect(inHeader(copy.settings.close)).toBe(1);
    expect(inHeader(copy.settings.entry)).toBe(0);

    await user.click(screen.getByRole('button', { name: copy.paste.demo }));
    await screen.findByRole('button', { name: copy.hiding.understand });
    expect(inHeader(copy.settings.close)).toBe(1);

    await user.click(screen.getByRole('button', { name: copy.hiding.understand }));
    await screen.findByRole('heading', { name: copy.compose.heading });
    expect(inHeader(copy.settings.close)).toBe(1);
    expect(inHeader(copy.settings.entry)).toBe(0);
  });

  it('Close on compose drops the draft and goes back to the start, like Close without sending', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await pasteDemo(user);
    await user.click(await screen.findByRole('button', { name: copy.hiding.understand }));
    await user.type(await screen.findByLabelText(copy.compose.messageLabel), 'The permits were backdated.');
    await user.click(screen.getByRole('button', { name: copy.settings.close }));

    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    expect(screen.queryByText(/backdated/)).toBeNull();
    expect(await backend.queueList()).toHaveLength(0);

    await pasteDemo(user);
    expect(await screen.findByLabelText(copy.compose.messageLabel)).toHaveValue('');
  });

  it('Close on the first what-is-hidden screen goes back without acknowledging it', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await pasteDemo(user);
    await screen.findByRole('button', { name: copy.hiding.understand });
    await user.click(screen.getByRole('button', { name: copy.settings.close }));
    expect(await screen.findByRole('heading', { name: copy.open.lead })).toBeInTheDocument();
    await pasteDemo(user);
    expect(await screen.findByRole('button', { name: copy.hiding.understand })).toBeInTheDocument();
  });
});

describe('channel rows and the algorithm names', () => {
  it('compose says what sealing means; the algorithm names are on About', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await pasteDemo(user);
    await user.click(await screen.findByRole('button', { name: copy.hiding.understand }));
    await screen.findByRole('heading', { name: copy.compose.heading });
    expect(screen.getByText(copy.compose.channelEncryption)).toBeInTheDocument();
    expect(document.querySelector('main')?.textContent).not.toMatch(/ML-KEM|ML-DSA/);

    await user.click(screen.getByRole('button', { name: copy.settings.close }));
    await user.click(await screen.findByRole('button', { name: copy.settings.entry }));
    await user.click(await screen.findByRole('button', { name: copy.settings.about }));
    await screen.findByRole('heading', { name: copy.hiding.heading });
    expect(screen.getByText(copy.hiding.algorithms)).toBeInTheDocument();
    expect(copy.hiding.algorithms).toMatch(/ML-KEM-768/);
  });
});
