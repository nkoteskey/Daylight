/**
 * Every user-facing sentence in the source app lives here.
 *
 * This surface is calm-by-mandate (`docs/DESIGN_CONTRACT_SOURCE_INTAKE.md`).
 * Changing any string in this file is a copy change to a Do-Not-Touch surface:
 * it needs the calm-pass review and owner sign-off before it ships.
 *
 * Two kinds of strings live here:
 *  - LOCKED: quoted verbatim from the design contract ("Locked copy" and
 *    "What the network does and does not hide (ADR-0009)"). Do not edit.
 *  - CHOSEN: written for this app where the contract is silent. Each is
 *    marked and listed in the app's handoff notes for review.
 *
 * `src/copy.test.ts` asserts the locked sentences are present and that no
 * reassurance the code cannot enforce appears anywhere in this module.
 */

export const copy = {
  wordmark: 'daylight',

  open: {
    // CHOSEN. One sentence of what this is. No account, no permission ask.
    lead: 'A quiet way to send something to a reporter.',
    // CHOSEN (owner sign-off 2026-11-07, W1). Says what an invite is before
    // the source is asked for one.
    need: 'You need an invite from the reporter. It is a block of text or a code.',
    scan: 'Scan an invite',
    paste: 'Paste an invite',
    // CHOSEN (pending owner sign-off + calm-pass, preview release). Shown
    // while the source-side seams that could expose a real source are open:
    // S-16 (metadata stripped from JPEG/PNG only), S-18 (interim duress and
    // delete), S-28 (sends stay on this phone). Remove when they close (F-4).
    preview: 'This is an early test version. Please do not use it to send anything real yet.',
  },

  paste: {
    // CHOSEN.
    heading: 'Paste the invite',
    help: 'The reporter gave you a block of text or a code. Paste it here.',
    placeholder: 'Invite',
    continue: 'Continue',
    invalid: 'That does not look like an invite. Check it and try again.',
    demo: 'Use the demo invite', // fixture builds only
  },

  scan: {
    // CHOSEN.
    heading: 'Point the camera at the invite',
    help: 'The camera is used only to read the code. Nothing is saved.',
    cancel: 'Back',
    failed: 'The camera could not read a code. You can paste the invite instead.',
  },

  hiding: {
    // Heading: CHOSEN.
    heading: 'What is hidden, and what is not',
    hiddenLabel: 'Hidden',
    notHiddenLabel: 'Not hidden',
    // The first fact is the contract's (`DESIGN_CONTRACT_SOURCE_INTAKE.md`
    // §"What the network does and does not hide (ADR-0009)": sealed to the
    // reporter's identity key on the device; no daemon, relay or store sees
    // plaintext). Plain wording CHOSEN, owner sign-off 2026-11-07 (contract
    // "Locked copy" note; docs/PLAIN_WORDS.md).
    hidden: [
      "Your message and files are sealed before they leave this phone, so only the reporter's key can open them. No computer they pass through can read them.",
      // ADR-0009 option (c) / PRODUCT_PLAN §2.6 — the dead-drop posture this
      // app ships. CHOSEN wording (plainer, owner sign-off 2026-11-07, W2);
      // the facts are the ADR's: a pre-provisioned storage slot, no contact
      // with the reporter's agent, no wallet.
      "It goes into storage the reporter set up in advance. Your phone never talks to the reporter's own app, and you do not need a wallet.",
      'Nothing about you is kept on this phone after sending.',
    ],
    notHidden: [
      // ADR-0009: "leaving only the source's IP as seen by Autonomi storage
      // nodes". CHOSEN wording; the fact is the ADR's.
      // Plain words, owner ask 2026-11-07 (docs/PLAIN_WORDS.md): "storage
      // computers", "internet address (IP)".
      'The storage computers that receive it can see your internet address (IP) and when you sent it.',
      // LOCKED spirit: "The copy must say this plainly until a transport that
      // hides it is wired." CHOSEN wording.
      'This app does not hide that yet.',
    ],
    understand: 'I understand',
    // CHOSEN (owner sign-off 2026-11-07, W4). The algorithm names moved here
    // from the compose screen's channel rows; shown on "About what is hidden"
    // only, for readers who want the names.
    algorithmsLabel: 'Technical details',
    algorithms: 'encryption · ML-KEM-768 + ML-DSA-65',
  },

  compose: {
    // LOCKED — contract "Locked copy". The three row labels and the evidence
    // note: plain wording, owner sign-off 2026-11-07 (contract updated in the
    // same change). The old note ("metadata stripped on your device before send")
    // claimed every file; stripping covers EXIF/XMP in photos only today.
    heading: 'Take your time. This channel is yours.',
    subtext:
      'Nothing leaves your device until you press send. The reporter sees only what you choose to share. You can stop or delete at any point.',
    recipientLabel: 'Sending to',
    channelLabel: 'How it is sent',
    evidenceLabel: 'Files',
    evidencePrompt: 'Drop documents, photos, or audio',
    evidenceNote: 'Hidden details in photos (metadata) are removed on this phone before sending.',
    footer: 'no account · no email · no phone',

    // CHOSEN. Fingerprint row, for out-of-band confirmation with the reporter.
    // Plain words 2026-11-07: the bare "fingerprint" label read as random
    // characters; the label now says what it checks and the help what to do.
    fingerprintLabel: "Reporter's key check",
    fingerprintHelp:
      'If you can, ask the reporter for these characters another way, like in person or on a call. If they match, your message goes to the right reporter.',
    // CHOSEN. Channel rows. The prototype's routing row is withdrawn (ADR-0009).
    // Plain words, owner sign-off 2026-11-07 (W4); the algorithm names are on
    // the About screen (`hiding.algorithms`).
    // Full sentences, 2026-11-07 (plain words).
    channelEncryption: "Sealed on this phone. Only the reporter's key can open it.",
    channelDelivery: "Goes straight into storage the reporter set up, not to the reporter's own app.",

    // CHOSEN. Honest about what stripping covers today.
    // Plain words 2026-11-07; the scope is unchanged (photos only).
    stripping: 'We remove hidden file details (metadata) before sending.',
    strippingScope:
      'Today that means the EXIF and XMP details in photos, which can include where and when a photo was taken. Other files are sent as they are.',

    messageLabel: 'Your message',
    messagePlaceholder: 'Write here.',
    attach: 'Attach files',
    remove: 'Remove',
    attached: (n: number) => (n === 1 ? '1 file attached' : `${n} files attached`),
    send: (name: string) => `Send to ${name}`,
    saveForLater: 'Save for later (sealed)',
    sending: 'Sending…', // shown only if sending takes longer than a second
    sealing: 'Sealing…',
    discard: 'Close without sending',
    empty: 'Write something or attach a file first.',
  },

  sent: {
    // CHOSEN. One line each. Sent line: owner sign-off 2026-11-07 (W3).
    sentLine: 'Sent. You can close this app now.',
    queuedLine: 'Saved and sealed. It will be sent when this phone is back online.',
    queuedCount: (n: number) => (n === 1 ? '1 sealed item waiting' : `${n} sealed items waiting`),
    sendWhenConnected: 'Send when connected',
    stillOffline: 'Still not connected. It will keep waiting.',
    flushed: (n: number) => (n === 1 ? 'Sent 1 item.' : `Sent ${n} items.`),
    another: 'Send something else',
  },

  settings: {
    // CHOSEN.
    heading: 'Settings',
    entry: 'Settings',
    // CHOSEN (owner sign-off 2026-11-07, S1a). The header exit on the flow
    // screens (scan, paste, what is hidden, compose): same as "Close without
    // sending" — drops the draft and goes back to the start.
    close: 'Close',
    back: 'Back',
    deleteEverything: 'Delete everything',
    protect: 'Protect this app',
    about: 'About what is hidden',
    // Inline confirm for Delete everything (rule 1: one decision, same screen).
    deleteConfirm: 'This removes anything waiting to be sent, and any passcodes. Nothing else is kept.',
    deleteNow: 'Delete now',
    keep: 'Keep',
    deleted: 'Deleted.',
  },

  protect: {
    // CHOSEN. Plain, no drama.
    heading: 'Protect this app',
    intro:
      'You can ask this app for a passcode when it opens. Both settings are optional.',
    passcodeLabel: 'Passcode',
    passcodeHelp: 'Needed to open the app.',
    duressLabel: 'Second passcode',
    duressHelp:
      'If someone makes you open the app, enter this one instead. The app empties itself and opens as if it were new. It does not say that it did.',
    duressNeedsPasscode: 'Set a passcode first.',
    mismatch: 'The two passcodes must be different.',
    tooShort: 'Use at least 4 characters.',
    save: 'Save',
    clear: 'Remove passcodes',
    saved: 'Saved.',
    cleared: 'Removed.',
  },

  lock: {
    // CHOSEN. The lock gate is the "Protect this app" setting in effect.
    label: 'Passcode',
    open: 'Open',
    wrong: 'That is not it.',
  },

  offline: {
    // CHOSEN. Shown as a still line, never a banner that moves.
    line: 'Not connected. Anything you send is sealed and kept until you are.',
  },
} as const;

/**
 * Reassurances the code cannot enforce. None of these may appear anywhere in
 * the app's copy (`copy.test.ts`). Kept here so the list is reviewable next to
 * the copy it guards.
 */
export const forbiddenReassurances = [
  'anonymous',
  'anonymity',
  'untraceable',
  'untrackable',
  '3 hops',
  'three hops',
  'no logs',
  'no exit logging',
  'cannot be traced',
  'no one can see',
  'nobody can see',
  'completely private',
  'fully private',
  'totally private',
  '100%',
];

/** Every string in `copy`, flattened, for the copy test and the fixture. */
export function allCopyStrings(node: unknown = copy): string[] {
  if (typeof node === 'string') return [node];
  if (typeof node === 'function') {
    // Sample the templated strings with representative arguments.
    const f = node as (...args: unknown[]) => string;
    return [f(1), f(2), f('Anika Sharma')].filter((s) => typeof s === 'string');
  }
  if (Array.isArray(node)) return node.flatMap((n) => allCopyStrings(n));
  if (node && typeof node === 'object') return Object.values(node).flatMap((n) => allCopyStrings(n));
  return [];
}
