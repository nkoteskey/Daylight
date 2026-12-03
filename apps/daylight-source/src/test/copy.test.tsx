import { cleanup, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { FixtureBackend } from '../backend';
import { allCopyStrings, copy, forbiddenReassurances } from '../copy';
import { mount, reachCompose } from './helpers';

afterEach(cleanup);

/**
 * Sentences the app must say, verbatim. The first states the guarantee in
 * `docs/DESIGN_CONTRACT_SOURCE_INTAKE.md` §"What the network does and does
 * not hide (ADR-0009)" in plain words (owner sign-off 2026-11-07); the rest
 * state the dead-drop posture of ADR-0009 option (c) / PRODUCT_PLAN §2.6 and the residue the code cannot hide.
 */
const REQUIRED_TRANSPORT_SENTENCES = [
  "Your message and files are sealed before they leave this phone, so only the reporter's key can open them. No computer they pass through can read them.",
  "It goes into storage the reporter set up in advance. Your phone never talks to the reporter's own app, and you do not need a wallet.",
  'Nothing about you is kept on this phone after sending.',
  'The storage computers that receive it can see your internet address (IP) and when you sent it.',
  'This app does not hide that yet.',
];

/** Locked copy from the contract's "Locked copy" section. */
const LOCKED_COMPOSE_COPY = [
  'Take your time. This channel is yours.',
  'Nothing leaves your device until you press send. The reporter sees only what you choose to share. You can stop or delete at any point.',
  'Sending to',
  'How it is sent',
  'Files',
  'Drop documents, photos, or audio',
  'Hidden details in photos (metadata) are removed on this phone before sending.',
  'no account · no email · no phone',
];

describe('copy', () => {
  it('carries every required transport sentence, verbatim, in the copy module', () => {
    const all = allCopyStrings();
    for (const s of REQUIRED_TRANSPORT_SENTENCES) expect(all).toContain(s);
    for (const s of LOCKED_COMPOSE_COPY) expect(all).toContain(s);
  });

  it('never contains a reassurance the code cannot enforce', () => {
    const all = allCopyStrings().map((s) => s.toLowerCase());
    for (const bad of forbiddenReassurances) {
      const hits = all.filter((s) => s.includes(bad.toLowerCase()));
      expect(hits, `forbidden phrase "${bad}"`).toEqual([]);
    }
    // The prototype's withdrawn routing claim and the stale hybrid label.
    expect(all.some((s) => /hops/.test(s))).toBe(false);
    expect(all.some((s) => /x25519|ml-kem-1024/i.test(s))).toBe(false);
    expect(all.some((s) => /exit logging/i.test(s))).toBe(false);
  });

  it('says "we remove hidden file details (metadata) before sending" and which metadata', () => {
    expect(copy.compose.stripping).toBe('We remove hidden file details (metadata) before sending.');
    expect(copy.compose.strippingScope).toMatch(/EXIF and XMP/);
  });

  it('says on the first screen that this is a test version', async () => {
    mount(new FixtureBackend({ online: false }));
    await screen.findByRole('button', { name: copy.open.paste });
    expect(screen.getByText(copy.open.preview)).toBeInTheDocument();
  });

  it('renders the transport sentences on the hiding screen and nothing forbidden on any screen', async () => {
    const backend = new FixtureBackend({ online: false });
    const { user } = mount(backend);

    const seen: string[] = [];
    const snapshot = () => seen.push(document.body.textContent ?? '');

    snapshot(); // Open
    await user.click(await screen.findByRole('button', { name: copy.open.paste }));
    await user.click(await screen.findByRole('button', { name: copy.paste.demo }));
    await screen.findByRole('heading', { name: copy.hiding.heading });
    for (const s of REQUIRED_TRANSPORT_SENTENCES) expect(screen.getByText(s)).toBeInTheDocument();
    snapshot(); // Hiding
    await user.click(screen.getByRole('button', { name: copy.hiding.understand }));
    await screen.findByRole('heading', { name: copy.compose.heading });
    for (const s of LOCKED_COMPOSE_COPY) expect(screen.getByText(s)).toBeInTheDocument();
    snapshot(); // Compose
    await user.type(screen.getByLabelText(copy.compose.messageLabel), 'x');
    await user.click(screen.getByRole('button', { name: copy.compose.send('Anika') }));
    await screen.findByRole('heading', { name: copy.sent.queuedLine });
    snapshot(); // Queued
    await user.click(screen.getByRole('button', { name: copy.settings.entry }));
    await screen.findByRole('heading', { name: copy.settings.heading });
    snapshot(); // Settings
    await user.click(screen.getByRole('button', { name: copy.settings.protect }));
    await screen.findByRole('heading', { name: copy.protect.heading });
    snapshot(); // Protect
    await user.click(screen.getByRole('button', { name: copy.settings.back }));
    await user.click(await screen.findByRole('button', { name: copy.settings.about }));
    await screen.findByRole('heading', { name: copy.hiding.heading });
    snapshot(); // About

    expect(seen).toHaveLength(7);
    for (const text of seen) {
      const lower = text.toLowerCase();
      for (const bad of forbiddenReassurances) expect(lower, `screen text contains "${bad}"`).not.toContain(bad.toLowerCase());
      expect(lower).not.toMatch(/hops|exit logging|x25519/);
    }
  });

  it('no screen carries a progress bar, a timer, or a spinner', async () => {
    const backend = new FixtureBackend();
    const { user } = mount(backend);
    await reachCompose(user);
    expect(document.querySelector('progress, [role="progressbar"], [role="timer"], .spinner')).toBeNull();
    expect(document.body.textContent).not.toMatch(/expires in|\d+:\d\d remaining|step \d of \d/i);
  });
});
