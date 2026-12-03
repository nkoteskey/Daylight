// daylight-tooling.jsx — surfaces beyond reader-facing pages.
// Edit history, encrypted messenger, identity attestation flow, publishing, settings.

// ============================================================
// 1. EDIT HISTORY / VERSION WALK
// ============================================================
// Light revealing what was hidden — applied to an article's own past.
// Timeline of revisions, diff view, corrections vs. silent edits visible.

function EditHistory({ mode = 'dark' }) {
  const c = strataColors(mode);
  const revisions = [
    { v: 'v7', when: '2026-04-22 · 14:22', who: 'Anika Sharma', kind: 'CORRECTION', note: 'Updated channel-shift figure: 1.4 km, was previously 1.2 km. Source: Sentinel-2 imagery re-analysis.', delta: '+12 / −4' },
    { v: 'v6', when: '2026-04-19 · 09:08', who: 'Anika Sharma', kind: 'CLARIFICATION', note: 'Added attribution for satellite source.', delta: '+18 / −0' },
    { v: 'v5', when: '2026-04-17 · 17:44', who: 'D. Reyes (editor)', kind: 'COPY EDIT', note: 'Sentence-level copy editing, no factual change.', delta: '+0 / −0' },
    { v: 'v4', when: '2026-04-17 · 11:30', who: 'Anika Sharma', kind: 'PUBLISH', note: 'First public version. Capture-signed media: 7 photographs, 2 video clips.', delta: 'initial' },
    { v: 'v3', when: '2026-04-16 · 22:11', who: 'Anika Sharma', kind: 'DRAFT', note: 'Pre-publish draft. Editor review. Not public.', delta: '+482 / −207' },
    { v: 'v2', when: '2026-04-15 · 16:00', who: 'Anika Sharma', kind: 'DRAFT', note: 'Second draft. Not public.', delta: '+1204 / −96' },
    { v: 'v1', when: '2026-04-12 · 08:00', who: 'Anika Sharma', kind: 'DRAFT', note: 'Initial draft. Not public.', delta: 'initial' },
  ];
  const diff = [
    { tag: '−', text: 'A tributary of the Brahmaputra appears to have moved approximately 1.2 kilometers north over a three-year period, according to early satellite analysis.' },
    { tag: '+', text: 'A tributary of the Brahmaputra moved 1.4 kilometers north over three years, according to Sentinel-2 imagery re-analyzed by the Indian Institute of Remote Sensing.' },
    { tag: '·', text: 'The Border Roads Organisation has not updated official cartographic surveys since 2021, public records show.' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ARTICLE" />
      <div style={{ padding: '32px 48px', display: 'grid', gridTemplateColumns: '380px 1fr', gap: 40, alignItems: 'start' }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 12 }}>EDIT HISTORY</div>
          <div style={{ fontSize: 28, fontWeight: 400, lineHeight: 1.15, letterSpacing: '-0.012em', marginBottom: 6 }}>The river that disappeared from the maps</div>
          <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic', marginBottom: 20 }}>7 versions · 2 corrections, 1 clarification, 4 drafts. All revisions are public and tamper-evident.</div>
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            {revisions.map((r, i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '40px 1fr', gap: 16, padding: '14px 0', borderTop: `1px solid ${c.ruleFnt}`, position: 'relative' }}>
                <div>
                  <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 13, color: i === 0 ? c.amber : c.inkSoft }}>{r.v}</div>
                  <div style={{ width: 7, height: 7, borderRadius: '50%', background: i === 0 ? c.amber : c.inkFaint, marginTop: 6 }} />
                </div>
                <div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: c.amber, marginBottom: 4 }}>
                    <span>{r.kind}</span>
                    <span style={{ color: c.inkFaint }}>{r.delta}</span>
                  </div>
                  <div style={{ fontSize: 13, color: c.ink, lineHeight: 1.45, marginBottom: 4 }}>{r.note}</div>
                  <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>{r.when} · {r.who}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
        <div>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.rule}`, paddingBottom: 10, marginBottom: 16 }}>
            <div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>DIFF · v7 ↔ v6</div>
              <div style={{ fontSize: 18, marginTop: 4 }}>Correction · channel-shift figure</div>
            </div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, textAlign: 'right' }}>
              hash 0x9c…f12a<br/>signed 2026-04-22 14:22:09 UTC
            </div>
          </div>
          {diff.map((d, i) => (
            <div key={i} style={{
              display: 'grid', gridTemplateColumns: '24px 1fr', gap: 12, padding: '10px 14px',
              borderLeft: `2px solid ${d.tag === '+' ? c.amber : d.tag === '−' ? c.inkFaint : 'transparent'}`,
              background: d.tag === '+' ? (c.paper ? '#FBF1DC' : '#1A1B26') : d.tag === '−' ? (c.paper ? '#F4EEDD' : '#15161E') : 'transparent',
              opacity: d.tag === '−' ? 0.65 : 1,
              textDecoration: d.tag === '−' ? 'line-through' : 'none',
              marginBottom: 4,
            }}>
              <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.inkFaint }}>{d.tag}</span>
              <div style={{ fontSize: 14, lineHeight: 1.55, color: c.ink, fontStyle: d.tag === '·' ? 'italic' : 'normal' }}>{d.text}</div>
            </div>
          ))}
          <div style={{ marginTop: 28, padding: '20px 24px', border: `1px solid ${c.rule}`, background: c.paper ? '#F4EEDD' : '#161A26' }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber, marginBottom: 8 }}>EDIT INTEGRITY · PILLAR 04</div>
            <div style={{ fontSize: 14, lineHeight: 1.55, color: c.ink }}>
              Transparent corrections strengthen the score. Silent edits weaken it. This article has 0 silent edits and 1 corrected fact, marked publicly.
            </div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 12 }}>contribution: 9 / 10</div>
          </div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 2. ENCRYPTED MESSENGER — SOURCE CONVERSATION
// ============================================================
// What the source sees after submitting documents and being assigned a reporter.

function SourceConversation({ mode = 'dark' }) {
  const c = strataColors(mode);
  const messages = [
    { from: 'reporter', when: 'Wed 14:08', text: 'I received your documents. Thank you. I am Anika Sharma, the assigned reporter. This channel runs over the x0x network; only your device and mine can read it.' },
    { from: 'reporter', when: 'Wed 14:09', text: 'I will not ask for your name unless you offer it. I will ask follow-up questions that may help me corroborate. You can decline any of them.' },
    { from: 'source',   when: 'Wed 14:31', text: 'Understood. The survey log I sent — it has a column called "rev_pending". Look at the rows where that column is non-empty.' },
    { from: 'reporter', when: 'Wed 14:42', text: 'I see them. 184 rows. Were these revised, or were the revisions never filed?' },
    { from: 'source',   when: 'Wed 15:02', text: 'Never filed. I tried to escalate internally in February. The escalation email is in the second archive.' },
    { from: 'system',   when: 'Wed 15:02', text: '— archive_02.tar.gz · 14.2 MB · capture-signed' },
    { from: 'reporter', when: 'Wed 15:18', text: 'Received. I will read carefully and respond by Friday. If you need to step away from this channel, the burn command is in the menu. It will erase locally and on the relay.' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
      <div style={{ borderBottom: `1px solid ${c.rule}`, padding: '14px 18px', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>← INBOX</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <span style={{ width: 6, height: 6, borderRadius: '50%', background: c.amber }} />
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber }}>END-TO-END · POST-QUANTUM</span>
        </div>
      </div>
      <div style={{ padding: '14px 20px', borderBottom: `1px solid ${c.ruleFnt}` }}>
        <div style={{ fontSize: 16, color: c.ink }}>Anika Sharma · daylight.press</div>
        <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 2 }}>fingerprint 4f9c · b21e · 8a30 · ee04</div>
      </div>
      <div style={{ flex: 1, overflow: 'auto', padding: '20px', display: 'flex', flexDirection: 'column', gap: 14 }}>
        {messages.map((m, i) => {
          if (m.from === 'system') {
            return (
              <div key={i} style={{ alignSelf: 'center', fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, padding: '6px 12px', border: `1px dashed ${c.ruleFnt}` }}>
                {m.text}
              </div>
            );
          }
          const me = m.from === 'source';
          return (
            <div key={i} style={{ display: 'flex', flexDirection: 'column', alignItems: me ? 'flex-end' : 'flex-start', maxWidth: '78%', alignSelf: me ? 'flex-end' : 'flex-start' }}>
              <div style={{
                padding: '10px 14px',
                background: me ? c.amber : (c.paper ? '#F4EEDD' : '#161A26'),
                color: me ? c.bg : c.ink,
                fontSize: 13.5, lineHeight: 1.5,
              }}>{m.text}</div>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 9, color: c.inkFaint, marginTop: 4 }}>{m.when}</div>
            </div>
          );
        })}
      </div>
      <div style={{ borderTop: `1px solid ${c.rule}`, padding: '12px 16px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, color: c.inkFaint }}>+</span>
          <div style={{ flex: 1, fontSize: 13, color: c.inkFaint, fontStyle: 'italic' }}>type a message · or attach</div>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber }}>SEND</span>
        </div>
      </div>
      <div style={{ padding: '8px 18px', borderTop: `1px solid ${c.ruleFnt}`, fontFamily: "'JetBrains Mono', monospace", fontSize: 9, color: c.inkFaint, display: 'flex', justifyContent: 'space-between' }}>
        <span>burn this channel · settings · panic</span>
        <span>messages auto-delete after 30 days</span>
      </div>
    </div>
  );
}

// ============================================================
// 3. ENCRYPTED MESSENGER — REPORTER INBOX
// ============================================================

function ReporterInbox({ mode = 'dark' }) {
  const c = strataColors(mode);
  const channels = [
    { handle: 'silver-dawn-91',   tag: 'ASSAM SURVEY',    when: '14m',  preview: 'Never filed. I tried to escalate internally in February. The escalation email…', state: 'NEW',     bold: true },
    { handle: 'tide-marker-44',   tag: 'PORT AUDIT',      when: '2h',   preview: 'I can send the original PDF if it would help. It has the metadata you asked about.', state: 'OPEN',    bold: true },
    { handle: 'fold-sparrow-12',  tag: 'COURT FILING',    when: '6h',   preview: 'Yes, that matches what was sealed. The hearing date in the docket is wrong.',      state: 'OPEN',    bold: false },
    { handle: 'bright-stone-77',  tag: 'NEW · UNCLAIMED', when: '1d',   preview: 'I have observation logs from a contractor on the Maharashtra project. Can we talk?', state: 'NEW',     bold: true },
    { handle: 'maple-river-08',   tag: 'INSPECTION REPORT', when: '3d', preview: 'Closing the channel — story published. Thank you for your care.',                  state: 'CLOSED',  bold: false },
    { handle: 'amber-cast-30',    tag: 'WITHDRAWN',       when: '12d',  preview: 'Source withdrew. Channel auto-burned 2026-04-18 at source request.',              state: 'BURNED',  bold: false },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="DESK" />
      <div style={{ padding: '32px 48px' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.rule}`, paddingBottom: 12, marginBottom: 24 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 8 }}>SOURCE INBOX</div>
            <div style={{ fontSize: 36, fontWeight: 400, letterSpacing: '-0.012em' }}>Anika Sharma · 6 channels</div>
          </div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>
            x0x network · last sync 14:42 UTC<br/>device fingerprint 4f9c·b21e
          </div>
        </div>
        <div style={{ display: 'flex', gap: 0, marginBottom: 16 }}>
          {['ALL', 'NEW · 2', 'OPEN · 2', 'CLOSED', 'BURNED'].map((tab, i) => (
            <div key={i} style={{
              padding: '8px 16px',
              fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em',
              color: i === 0 ? c.bg : c.inkSoft,
              background: i === 0 ? c.amber : 'transparent',
              border: `1px solid ${i === 0 ? c.amber : c.ruleFnt}`,
              marginRight: -1,
            }}>{tab}</div>
          ))}
        </div>
        <div>
          {channels.map((ch, i) => (
            <div key={i} style={{
              display: 'grid', gridTemplateColumns: '160px 140px 1fr 80px 80px',
              gap: 20, alignItems: 'center', padding: '18px 0',
              borderTop: `1px solid ${c.ruleFnt}`,
              opacity: ch.state === 'BURNED' || ch.state === 'CLOSED' ? 0.55 : 1,
            }}>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: ch.bold ? c.ink : c.inkSoft }}>{ch.handle}</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: ch.state === 'NEW' ? c.amber : c.inkFaint }}>{ch.tag}</div>
              <div style={{ fontSize: 14, color: ch.bold ? c.ink : c.inkSoft, fontStyle: ch.bold ? 'normal' : 'italic', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{ch.preview}</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.14em', color: ch.state === 'NEW' ? c.amber : c.inkFaint, textAlign: 'right' }}>{ch.state}</div>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>{ch.when}</div>
            </div>
          ))}
        </div>
        <div style={{ marginTop: 28, padding: '16px 20px', border: `1px solid ${c.ruleFnt}`, fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft, lineHeight: 1.6 }}>
          Channel handles are random word-pairs assigned by the x0x network. Sources may rotate handles at any time. Daylight does not log source identities; closing or burning a channel removes content from x0x within 60 seconds. The network itself does not go down — when the internet is unreachable, x0x falls back to Bluetooth-mesh and LoRa.
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 4. IDENTITY ATTESTATION FLOW (the layered stack as a journey)
// ============================================================

function AttestationFlow({ mode = 'dark' }) {
  const c = strataColors(mode);
  const steps = [
    { n: '01', layer: 'DOMAIN VERIFIED',     status: 'COMPLETE', when: '2026-02-04', what: 'You proved control of anikasharma.press by publishing a signing key at /.well-known/daylight.', detail: 'fingerprint 4f9c · b21e · 8a30 · ee04', muted: false },
    { n: '02', layer: 'CROSS-PLATFORM LINK', status: 'COMPLETE', when: '2026-02-09', what: 'Three external profiles signed a counter-attestation: Mastodon, ORCID, and a bylined GitHub.',     detail: '3 / 3 platforms · last verified 14d ago',             muted: false },
    { n: '03', layer: 'PRESS CREDENTIAL',    status: 'COMPLETE', when: '2026-02-14', what: 'Indian Federation of Working Journalists countersigned your IFJ press card.',                   detail: 'IFWJ countersignature · valid through 2027-12-31',     muted: false },
    { n: '04', layer: 'OUTLET ENDORSEMENT',  status: 'CURRENT',  when: 'awaiting',   what: 'East Review can endorse you as a contributor. They have received the request and will respond.', detail: 'request sent 2026-04-22 · response expected within 5 business days', muted: false, current: true },
    { n: '05', layer: 'PEER ENDORSEMENTS',   status: 'PENDING',  when: 'after 04',   what: 'Three Daylight reporters with active credentials can co-endorse you. The system suggests peers based on overlapping beats.', detail: 'available after outlet endorsement clears', muted: true },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ACCOUNT" />
      <div style={{ padding: '40px 48px', maxWidth: 1080, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 12 }}>VERIFY YOUR REPORTING IDENTITY</div>
        <div style={{ fontSize: 44, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.014em', marginBottom: 14 }}>Five layers. Each one is real evidence about who you are.</div>
        <div style={{ fontSize: 16, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.55, marginBottom: 28, maxWidth: 720 }}>
          Daylight does not issue identity. We aggregate attestations from sources you and your readers already trust. You can stop at any layer; readers see how far you've gone.
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: '60px 1fr', gap: 0 }}>
          {steps.map((s, i) => (
            <React.Fragment key={i}>
              <div style={{ position: 'relative', borderRight: `1px solid ${c.ruleFnt}`, paddingRight: 16, paddingTop: 24, paddingBottom: 32 }}>
                <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{s.n}</div>
                <div style={{ width: 11, height: 11, borderRadius: '50%',
                  background: s.status === 'COMPLETE' ? c.amber : s.current ? c.amberPale : 'transparent',
                  border: `1.5px solid ${s.status === 'COMPLETE' ? c.amber : s.current ? c.amber : c.ruleFnt}`,
                  marginTop: 8,
                  position: 'absolute', right: -6, top: 24,
                }} />
              </div>
              <div style={{ paddingLeft: 22, paddingTop: 20, paddingBottom: 32, opacity: s.muted ? 0.5 : 1 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 6, gap: 16 }}>
                  <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: s.current ? c.amber : c.inkSoft, whiteSpace: 'nowrap' }}>{s.layer}</div>
                  <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: s.status === 'COMPLETE' ? c.amber : c.inkFaint, whiteSpace: 'nowrap' }}>{s.status} · {s.when}</div>
                </div>
                <div style={{ fontSize: 17, color: c.ink, lineHeight: 1.45, marginBottom: 8 }}>{s.what}</div>
                <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{s.detail}</div>
                {s.current && (
                  <div style={{ marginTop: 14, display: 'flex', gap: 10 }}>
                    <span style={{ padding: '10px 18px', background: c.amber, color: c.bg, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', whiteSpace: 'nowrap', flexShrink: 0 }}>RESEND REQUEST</span>
                    <span style={{ padding: '10px 18px', border: `1px solid ${c.rule}`, color: c.ink, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', whiteSpace: 'nowrap', flexShrink: 0 }}>SKIP THIS LAYER</span>
                  </div>
                )}
              </div>
            </React.Fragment>
          ))}
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 5. PUBLISHING / DRAFTING SURFACE
// ============================================================

function PublishingDesk({ mode = 'dark' }) {
  const c = strataColors(mode);
  const checks = [
    { n: '01', label: 'CAPTURE', status: 'PASSING', value: '7 of 9 media items capture-signed', note: '2 stock images flagged — replace or annotate as illustrative' },
    { n: '02', label: 'STORAGE', status: 'PASSING', value: 'pinned to 6 archive nodes', note: 'minimum is 3' },
    { n: '03', label: 'IDENTITY', status: 'PASSING', value: 'reporter L4 · outlet endorsed', note: '' },
    { n: '04', label: 'EDITS',  status: 'NOT YET',  value: 'no public revisions yet',  note: 'will populate after first publish' },
    { n: '05', label: 'CITATIONS', status: 'NEEDS WORK', value: '14 of 22 claims linked', note: '8 claims still need primary sources or attribution' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <div style={{ borderBottom: `1px solid ${c.rule}`, padding: '14px 32px', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 24 }}>
          <span style={{ fontSize: 18 }}>daylight</span>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>DRAFTING DESK</span>
        </div>
        <div style={{ display: 'flex', gap: 14, alignItems: 'center', fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em' }}>
          <span style={{ color: c.inkFaint }}>SAVED 14:08 · v3 · DRAFT</span>
          <span style={{ padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink }}>PREVIEW</span>
          <span style={{ padding: '8px 14px', background: c.amber, color: c.bg }}>PUBLISH →</span>
        </div>
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 360px', height: 'calc(100% - 60px)' }}>
        <div style={{ padding: '36px 48px', overflow: 'auto', borderRight: `1px solid ${c.rule}` }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>TITLE</div>
          <div style={{ fontSize: 40, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.014em', marginBottom: 24, paddingBottom: 12, borderBottom: `1px dashed ${c.ruleFnt}` }}>The river that disappeared from the maps</div>
          <div style={{ fontSize: 18, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.55, marginBottom: 32, paddingBottom: 16, borderBottom: `1px dashed ${c.ruleFnt}` }}>A tributary of the Brahmaputra moved 1.4 kilometers north over three years. The Border Roads Organisation has not updated official maps since 2021.</div>
          <div style={{ fontSize: 16, color: c.ink, lineHeight: 1.7, marginBottom: 18 }}>
            On a humid morning in February, a boatman named Bipul Das pointed at where the river used to be and said: <span style={{ background: c.paper ? '#FBE7C2' : '#2D2419', padding: '0 2px' }}>this was all water, two years ago</span>. He had been fishing this stretch of the Brahmaputra for thirty-one years.
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr', gap: 6, padding: '14px 18px', border: `1px dashed ${c.amber}`, marginBottom: 18, background: c.paper ? '#FBE7C2' : '#1A1B26' }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber }}>CITATION NEEDED · CLAIM</div>
            <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.55 }}>"Border Roads Organisation has not updated official maps since 2021"</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkSoft, marginTop: 4 }}>+ link to primary source · or mark as reporter's observation</div>
          </div>
          <div style={{ fontSize: 16, color: c.ink, lineHeight: 1.7, marginBottom: 18 }}>
            The state's last published cartographic survey for this region is dated 2021-09-14. A search of the public registry returns no subsequent revisions, despite three flood seasons since.
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr', gap: 8, padding: '14px 18px', border: `1px solid ${c.amber}`, marginBottom: 18, background: c.paper ? '#F4EEDD' : '#161A26' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em' }}>
              <span style={{ color: c.amber }}>CAPTURE-SIGNED · IMAGE</span>
              <span style={{ color: c.inkFaint }}>2026-02-11 06:42 IST · GPS verified</span>
            </div>
            <div style={{ height: 120, background: c.paper ? '#E8E0CB' : '#1C2030', display: 'flex', alignItems: 'center', justifyContent: 'center', fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>[brahmaputra channel · sentinel-2 overlay]</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>hash 0x9c·f12a · signed at capture · device cert ASH-04</div>
          </div>
        </div>
        <div style={{ padding: '24px 28px', overflow: 'auto', background: c.paper ? '#F4EEDD' : '#0E1220' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber, marginBottom: 6 }}>PRE-PUBLISH SCORE PREVIEW</div>
          <div style={{ fontSize: 14, color: c.inkSoft, fontStyle: 'italic', marginBottom: 16, lineHeight: 1.5 }}>If you publish now, this article will carry:</div>
          <div style={{ fontSize: 96, fontWeight: 200, letterSpacing: '-0.03em', color: c.ink, lineHeight: 1, marginBottom: 4 }}>74</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, marginBottom: 24 }}>est. range 70–78 · finalized at publish</div>
          {checks.map((ch, i) => (
            <div key={i} style={{ padding: '12px 0', borderTop: `1px solid ${c.ruleFnt}` }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', marginBottom: 4 }}>
                <span style={{ color: c.inkSoft }}>{ch.n} · {ch.label}</span>
                <span style={{ color: ch.status === 'NEEDS WORK' ? c.amber : ch.status === 'NOT YET' ? c.inkFaint : c.amberPale }}>{ch.status}</span>
              </div>
              <div style={{ fontSize: 12.5, color: c.ink, marginBottom: ch.note ? 4 : 0, lineHeight: 1.4 }}>{ch.value}</div>
              {ch.note && <div style={{ fontSize: 11.5, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.4 }}>{ch.note}</div>}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 6. SETTINGS / KEY MANAGEMENT
// ============================================================

function SettingsKeys({ mode = 'dark' }) {
  const c = strataColors(mode);
  const devices = [
    { name: 'MacBook Pro · Anika',     fp: '4f9c · b21e · 8a30 · ee04', last: 'now',    primary: true,  trusted: true },
    { name: 'iPhone 15 · Anika',       fp: 'a201 · 7790 · cc11 · 0a48', last: '6m ago', primary: false, trusted: true },
    { name: 'Air-gapped recovery key', fp: '0011 · 4f88 · ddee · 7c20', last: '3 weeks ago', primary: false, trusted: true, recovery: true },
    { name: 'Linux laptop · field',    fp: 'b803 · 1f6a · 9920 · 4400', last: '2 days ago', primary: false, trusted: true },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ACCOUNT" />
      <div style={{ padding: '40px 48px', maxWidth: 1100, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>SECURITY & KEYS</div>
        <div style={{ fontSize: 40, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.014em', marginBottom: 28 }}>Your keys, your devices.</div>

        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 32 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>SIGNING KEY</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 13, color: c.ink, padding: '14px 16px', border: `1px solid ${c.rule}`, lineHeight: 1.7 }}>
              4f9c · b21e · 8a30 · ee04<br/>
              <span style={{ color: c.inkFaint, fontSize: 11 }}>Ed25519 + ML-DSA-65 (post-quantum hybrid)</span>
            </div>
            <div style={{ display: 'flex', gap: 10, marginTop: 12, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em' }}>
              <span style={{ padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink, whiteSpace: 'nowrap', flexShrink: 0 }}>ROTATE KEY</span>
              <span style={{ padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink, whiteSpace: 'nowrap', flexShrink: 0 }}>EXPORT BACKUP</span>
            </div>
            <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic', marginTop: 12, lineHeight: 1.55 }}>
              Rotating keeps your old signatures valid; new articles will be signed with the new key. Old keys are kept in your transparency log.
            </div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>RECOVERY</div>
            <div style={{ padding: '14px 16px', border: `1px solid ${c.rule}`, fontSize: 14, color: c.ink, lineHeight: 1.55 }}>
              Recovery requires <strong>3 of 5</strong> trusted contacts to countersign. Your contacts: <span style={{ color: c.inkSoft, fontStyle: 'italic' }}>D. Reyes, M. Kowalski, P. Mehta, L. Otieno, +1 placeholder</span>.
            </div>
            <div style={{ display: 'flex', gap: 10, marginTop: 12, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em' }}>
              <span style={{ padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink, whiteSpace: 'nowrap', flexShrink: 0 }}>EDIT CONTACTS</span>
              <span style={{ padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink, whiteSpace: 'nowrap', flexShrink: 0 }}>TEST RECOVERY</span>
            </div>
          </div>
        </div>

        <div style={{ marginTop: 40, paddingTop: 18, borderTop: `1px solid ${c.rule}` }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 14 }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft }}>TRUSTED DEVICES · 4</div>
            <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', padding: '8px 14px', border: `1px solid ${c.rule}`, color: c.ink, whiteSpace: 'nowrap', flexShrink: 0 }}>ADD DEVICE</span>
          </div>
          {devices.map((d, i) => (
            <div key={i} style={{ display: 'grid', gridTemplateColumns: '1fr 280px 100px 100px', gap: 16, alignItems: 'center', padding: '16px 0', borderTop: `1px solid ${c.ruleFnt}` }}>
              <div>
                <div style={{ fontSize: 14, color: c.ink }}>{d.name} {d.primary && <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: c.amber, marginLeft: 8 }}>PRIMARY</span>}{d.recovery && <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: c.inkFaint, marginLeft: 8 }}>OFFLINE</span>}</div>
              </div>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft }}>{d.fp}</div>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{d.last}</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkFaint, textAlign: 'right' }}>REVOKE</div>
            </div>
          ))}
        </div>

        <div style={{ marginTop: 32, padding: '20px 24px', border: `1px solid ${c.rule}`, background: c.paper ? '#F4EEDD' : '#161A26' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber, marginBottom: 8 }}>PANIC</div>
          <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.55, marginBottom: 10 }}>
            Revokes all device keys, burns active source channels, and posts a signed dormancy notice on your profile. Reversible within 72 hours by recovery countersignature; permanent after.
          </div>
          <span style={{ display: 'inline-block', padding: '10px 18px', border: `1px solid ${c.amber}`, color: c.amber, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em' }}>INITIATE PANIC →</span>
        </div>
      </div>
    </div>
  );
}

window.EditHistory = EditHistory;
window.SourceConversation = SourceConversation;
window.ReporterInbox = ReporterInbox;
window.AttestationFlow = AttestationFlow;
window.PublishingDesk = PublishingDesk;
window.SettingsKeys = SettingsKeys;
