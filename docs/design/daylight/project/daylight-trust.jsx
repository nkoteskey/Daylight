// daylight-trust.jsx — evidence inspection, transparency, network surfaces.

// ============================================================
// 1. EVIDENCE INSPECTOR (per-article deep panel)
// ============================================================
function EvidenceInspector({ mode = 'dark' }) {
  const c = strataColors(mode);
  const claims = [
    { num: '01', text: 'A tributary of the Brahmaputra moved 1.4 kilometers north over three years.', sources: ['Sentinel-2 imagery · ESA, 2023–2026', 'IIRS re-analysis · 2026-04-22'], score: 9 },
    { num: '02', text: 'The Border Roads Organisation has not updated official cartographic surveys since 2021.', sources: ['Public registry search · 2026-04-15', 'BRO reply to RTI 4422/2026'], score: 8 },
    { num: '03', text: 'Three flood seasons have passed since the last survey.', sources: ['CWC flood records 2022, 2023, 2024'], score: 9 },
    { num: '04', text: 'Local boatmen describe the channel-shift in interviews.', sources: ['7 interviews · capture-signed audio · 2026-02-08–2026-02-12'], score: 8 },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ARTICLE" />
      <div style={{ padding: '32px 48px', display: 'grid', gridTemplateColumns: '320px 1fr', gap: 40 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>EVIDENCE INSPECTOR</div>
          <div style={{ fontSize: 24, fontWeight: 400, lineHeight: 1.15, marginBottom: 20 }}>The river that disappeared from the maps</div>
          <div style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 14 }}>
            {STRATA_PILLARS.map((p, i) => (
              <div key={i} style={{ padding: '10px 0', borderBottom: `1px solid ${c.ruleFnt}` }}>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft }}>{p.layer} · {p.label}</span>
                  <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.amber }}>{[9,8,9,8,9][i]}/10</span>
                </div>
                <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic', marginTop: 4 }}>{p.long}</div>
              </div>
            ))}
          </div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>22 FACTUAL CLAIMS · 22 LINKED · 0 UNSUPPORTED</div>
          {claims.map((cl, i) => (
            <div key={i} style={{ padding: '18px 0', borderTop: `1px solid ${c.ruleFnt}` }}>
              <div style={{ display: 'grid', gridTemplateColumns: '40px 1fr 60px', gap: 14, alignItems: 'start' }}>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{cl.num}</span>
                <div>
                  <div style={{ fontSize: 15, color: c.ink, lineHeight: 1.5, marginBottom: 6 }}>"{cl.text}"</div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 3 }}>
                    {cl.sources.map((s, k) => (
                      <div key={k} style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft }}>→ {s}</div>
                    ))}
                  </div>
                </div>
                <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22, fontWeight: 200, color: c.amber, textAlign: 'right' }}>{cl.score}</span>
              </div>
            </div>
          ))}
          <div style={{ marginTop: 20, padding: '14px 18px', border: `1px solid ${c.ruleFnt}`, fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft, lineHeight: 1.6 }}>
            All 9 capture-signed media items pass signature verification. Storage: 6 archive nodes (IPFS + Filecoin). Article hash 0x9c·f12a stored on-chain at block 4,802,118.
          </div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 2. CITED-CLAIM HOVER INSPECTOR (compact popover)
// ============================================================
function CitedClaim({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '32px 40px', overflow: 'hidden' }}>
      <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>CITED-CLAIM HOVER · IN-ARTICLE</div>
      <div style={{ fontSize: 18, color: c.ink, lineHeight: 1.7, maxWidth: 720 }}>
        The Border Roads Organisation has not updated official cartographic surveys for this region since 2021,
        <span style={{ background: c.paper ? '#FBE7C2' : '#1A1B26', padding: '2px 4px', borderBottom: `1px dashed ${c.amber}`, color: c.amber, position: 'relative' }}> public records show.</span> Despite three flood seasons in the intervening years, no revisions have been filed.
      </div>
      <div style={{ marginTop: 20, marginLeft: 280, width: 360, padding: '16px 18px', background: c.paper ? '#FAF7F0' : '#0F1623', border: `1px solid ${c.amber}`, boxShadow: c.paper ? '0 8px 30px rgba(0,0,0,0.08)' : '0 8px 30px rgba(0,0,0,0.5)' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.amber, marginBottom: 6 }}>CLAIM 02 · CITATION INSPECTOR</div>
        <div style={{ fontSize: 13, color: c.ink, fontStyle: 'italic', lineHeight: 1.5, marginBottom: 12 }}>"Border Roads Organisation has not updated official cartographic surveys since 2021"</div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, paddingTop: 10, borderTop: `1px solid ${c.ruleFnt}` }}>
          <div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.amber }}>→ PRIMARY · BRO public registry search</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 2 }}>captured 2026-04-15 14:08 · hash 0x4f·2c91</div>
          </div>
          <div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.amber }}>→ PRIMARY · RTI response 4422/2026</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 2 }}>received 2026-04-08 · scanned · OCR'd</div>
          </div>
        </div>
        <div style={{ display: 'flex', justifyContent: 'space-between', marginTop: 12, paddingTop: 10, borderTop: `1px solid ${c.ruleFnt}` }}>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft }}>CLAIM CONFIDENCE</span>
          <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 18, fontWeight: 200, color: c.amber }}>8 / 10</span>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 3. READER ACCOUNT / FOLLOWING
// ============================================================
function ReaderAccount({ mode = 'dark' }) {
  const c = strataColors(mode);
  const follows = [
    { name: 'Anika Sharma',    role: 'reporter', beat: 'Environment, infrastructure', avg: 84 },
    { name: 'Lila Otieno',     role: 'reporter', beat: 'East Africa, public works',   avg: 71 },
    { name: 'M. Kowalski',     role: 'reporter', beat: 'Press freedom, registries',   avg: 79 },
    { name: 'East Review',     role: 'outlet',   beat: '14 reporters · India, SE Asia', avg: 76 },
    { name: 'court-transcript.org', role: 'outlet', beat: '6 reporters · U.S. courts', avg: 81 },
  ];
  const beats = ['ENVIRONMENT', 'INFRASTRUCTURE', 'PRESS FREEDOM', 'COURTS', 'LABOR', 'PUBLIC HEALTH'];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ACCOUNT" />
      <div style={{ padding: '36px 48px', maxWidth: 1100, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>YOUR FEED</div>
        <div style={{ fontSize: 36, fontWeight: 400, letterSpacing: '-0.012em', marginBottom: 6 }}>Source-controlled. No algorithm.</div>
        <div style={{ fontSize: 14, color: c.inkSoft, fontStyle: 'italic', marginBottom: 32 }}>Daylight does not rank, recommend, or sort by engagement. Your feed is whatever you ask for, in chronological order.</div>
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 280px', gap: 40 }}>
          <div>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.rule}`, paddingBottom: 10, marginBottom: 8 }}>
              <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft }}>FOLLOWING · 5</span>
              <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.amber }}>+ ADD</span>
            </div>
            {follows.map((f, i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '40px 1fr 80px 60px', gap: 14, alignItems: 'center', padding: '14px 0', borderBottom: `1px solid ${c.ruleFnt}` }}>
                <div style={{ width: 32, height: 32, borderRadius: '50%', background: c.bgElev, border: `1px solid ${c.rule}` }} />
                <div>
                  <div style={{ fontSize: 14, color: c.ink }}>{f.name} <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: c.inkFaint, marginLeft: 6 }}>{f.role.toUpperCase()}</span></div>
                  <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic', marginTop: 2 }}>{f.beat}</div>
                </div>
                <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.16em', color: c.inkFaint, textAlign: 'right' }}>AVG SCORE</div>
                <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22, fontWeight: 200, color: c.amber, textAlign: 'right' }}>{f.avg}</div>
              </div>
            ))}
          </div>
          <div>
            <div style={{ borderBottom: `1px solid ${c.rule}`, paddingBottom: 10, marginBottom: 12, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft }}>BEATS · 4 SELECTED</div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {beats.map((b, i) => (
                <div key={i} style={{ padding: '8px 12px', border: `1px solid ${i < 4 ? c.amber : c.ruleFnt}`, color: i < 4 ? c.amber : c.inkFaint, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em' }}>{b}</div>
              ))}
            </div>
            <div style={{ marginTop: 20, padding: '12px 14px', fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkSoft, border: `1px solid ${c.ruleFnt}`, lineHeight: 1.55 }}>
              minimum article score: 60<br/>show corrections: yes<br/>language: English, Hindi
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 4. EDITORIAL WORKFLOW
// ============================================================
function EditorialWorkflow({ mode = 'dark' }) {
  const c = strataColors(mode);
  const stages = [
    { stage: 'WRITER',       who: 'Anika Sharma',   status: 'COMPLETE', when: '2026-04-15', note: 'Draft v3 submitted for review.', dot: 'done' },
    { stage: 'EDITOR',       who: 'D. Reyes',       status: 'COMPLETE', when: '2026-04-17', note: 'Copy edited. Two clarifications requested. Returned to writer.', dot: 'done' },
    { stage: 'WRITER',       who: 'Anika Sharma',   status: 'COMPLETE', when: '2026-04-17', note: 'Clarifications addressed. Returned to editor.', dot: 'done' },
    { stage: 'FACT-CHECKER', who: 'P. Mehta',       status: 'CURRENT',  when: 'in review',   note: 'Verifying 22 factual claims against capture-signed sources. 18 of 22 confirmed.', dot: 'current' },
    { stage: 'LEGAL',        who: 'IFWJ counsel',   status: 'PENDING',  when: 'after check', note: 'Routine pre-publish review for India operations.', dot: 'pending' },
    { stage: 'PUBLISH',      who: 'editor releases', status: 'PENDING', when: 'after legal', note: 'On approval, article is signed, archived, and the score is finalized.', dot: 'pending' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="DESK" />
      <div style={{ padding: '36px 48px', maxWidth: 1080, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>EDITORIAL WORKFLOW</div>
        <div style={{ fontSize: 32, fontWeight: 400, lineHeight: 1.15, letterSpacing: '-0.01em', marginBottom: 6 }}>The river that disappeared from the maps</div>
        <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28 }}>6 stages · in fact-check since 2026-04-17 · expected publish 2026-04-22</div>
        <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr 200px', gap: 24 }}>
          {stages.map((s, i) => (
            <React.Fragment key={i}>
              <div style={{ paddingTop: 14, paddingBottom: 18, borderTop: `1px solid ${c.ruleFnt}`, display: 'flex', alignItems: 'flex-start', gap: 10 }}>
                <div style={{ width: 9, height: 9, borderRadius: '50%', marginTop: 5, flexShrink: 0,
                  background: s.dot === 'done' ? c.amber : s.dot === 'current' ? c.amberPale : 'transparent',
                  border: `1.5px solid ${s.dot === 'pending' ? c.ruleFnt : c.amber}`,
                }} />
                <div>
                  <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: s.dot === 'current' ? c.amber : c.inkSoft, whiteSpace: 'nowrap' }}>{s.stage}</div>
                  <div style={{ fontSize: 13, color: c.ink, marginTop: 4 }}>{s.who}</div>
                </div>
              </div>
              <div style={{ paddingTop: 14, paddingBottom: 18, borderTop: `1px solid ${c.ruleFnt}`, fontSize: 14, color: c.ink, lineHeight: 1.5, opacity: s.dot === 'pending' ? 0.55 : 1 }}>{s.note}</div>
              <div style={{ paddingTop: 14, paddingBottom: 18, borderTop: `1px solid ${c.ruleFnt}`, display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10 }}>
                <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: s.dot === 'done' ? c.amber : c.inkFaint, whiteSpace: 'nowrap' }}>{s.status}</span>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, whiteSpace: 'nowrap' }}>{s.when}</span>
              </div>
            </React.Fragment>
          ))}
        </div>
        <div style={{ marginTop: 32, padding: '16px 20px', border: `1px solid ${c.rule}`, background: c.paper ? '#F4EEDD' : '#161A26' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber, marginBottom: 8 }}>EVERY HANDOFF IS SIGNED</div>
          <div style={{ fontSize: 13, color: c.ink, lineHeight: 1.55 }}>Each stage transition produces a signed attestation in the article's chain of custody. Readers see the workflow on the article page; the cryptographic record is durable.</div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 5. OUTLET / NEWSROOM PROFILE
// ============================================================
function OutletProfile({ mode = 'dark' }) {
  const c = strataColors(mode);
  const stories = [
    { kicker: 'INFRASTRUCTURE', title: 'A bridge nobody could find the inspection report for', who: 'Lila Otieno', score: 78 },
    { kicker: 'COURTS',         title: 'The sealed-orders index, opened',                       who: 'D. Reyes',    score: 81 },
    { kicker: 'LABOR',          title: 'Shift schedules, before and after the merger',          who: 'P. Mehta',    score: 74 },
    { kicker: 'ENVIRONMENT',    title: 'Inland salinity, mapped',                               who: 'A. Sharma',   score: 86 },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="OUTLET" />
      <div style={{ padding: '40px 48px', maxWidth: 1100, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 12 }}>OUTLET</div>
        <div style={{ fontSize: 56, fontWeight: 400, letterSpacing: '-0.018em', lineHeight: 1.05, marginBottom: 6 }}>East Review</div>
        <div style={{ fontSize: 16, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28, lineHeight: 1.5, maxWidth: 640 }}>An independent investigative outlet covering India and Southeast Asia. Founded 2019 · 14 staff reporters · published exclusively on Daylight since 2025.</div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 20, paddingTop: 20, paddingBottom: 24, borderTop: `1px solid ${c.rule}`, borderBottom: `1px solid ${c.rule}`, marginBottom: 28 }}>
          {[
            { l: 'AVG SCORE', v: '76', s: 'across 184 articles' },
            { l: 'REPORTERS', v: '14', s: 'all attestation L4+' },
            { l: 'CORRECTIONS', v: '11', s: 'all transparent' },
            { l: 'ENDORSED BY', v: '4', s: 'press-freedom orgs' },
          ].map((m, i) => (
            <div key={i}>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>{m.l}</div>
              <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 56, fontWeight: 200, color: c.ink, lineHeight: 1, letterSpacing: '-0.02em' }}>{m.v}</div>
              <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic', marginTop: 6 }}>{m.s}</div>
            </div>
          ))}
        </div>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>RECENT INVESTIGATIONS</div>
        {stories.map((s, i) => (
          <div key={i} style={{ display: 'grid', gridTemplateColumns: '120px 1fr 120px 60px', gap: 20, alignItems: 'center', padding: '16px 0', borderTop: `1px solid ${c.ruleFnt}` }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>{s.kicker}</div>
            <div style={{ fontSize: 17, color: c.ink, lineHeight: 1.3 }}>{s.title}</div>
            <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic' }}>{s.who}</div>
            <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 28, fontWeight: 200, color: c.amber, textAlign: 'right' }}>{s.score}</div>
          </div>
        ))}
      </div>
    </div>
  );
}

// ============================================================
// 6. PUBLIC TRANSPARENCY LOG
// ============================================================
function TransparencyLog({ mode = 'dark' }) {
  const c = strataColors(mode);
  const entries = [
    { d: '2026-04-21', t: 'KEY ROTATION', who: 'reporter · A. Sharma', detail: 'Routine 12-month rotation. Old key archived; signatures remain valid.', sig: '0x4f9c·b21e' },
    { d: '2026-04-19', t: 'TAKEDOWN REQUEST', who: 'state authority · IN', detail: 'Court order received re: article 0x9c·f12a. Request denied; published with redactions noted.', sig: '0x71aa·02e0' },
    { d: '2026-04-14', t: 'INFRASTRUCTURE', who: 'foundation', detail: 'Added archive node #6 (Reykjavík). Total nodes: 6 across 5 jurisdictions.', sig: '0xb803·9920' },
    { d: '2026-04-10', t: 'GOVERNANCE', who: 'board', detail: 'Q1 2026 financials published. See receipts ledger.', sig: '0x0011·4f88' },
    { d: '2026-04-02', t: 'ATTESTATION REVOKED', who: 'reporter · withheld', detail: 'L3 press credential expired without renewal. Reporter notified; profile updated.', sig: '0xa201·7790' },
    { d: '2026-03-28', t: 'TAKEDOWN REQUEST', who: 'state authority · TR', detail: 'Court order received re: article 0x82d·c401. Request denied; legal response published.', sig: '0xcc11·0a48' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="TRANSPARENCY" />
      <div style={{ padding: '40px 48px', maxWidth: 1140, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>PUBLIC TRANSPARENCY LOG</div>
        <div style={{ fontSize: 40, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.014em', marginBottom: 6 }}>Every change Daylight makes is here.</div>
        <div style={{ fontSize: 14, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28, lineHeight: 1.55, maxWidth: 720 }}>Key rotations, takedown requests received and how we responded, infrastructure changes, governance actions, attestation revocations. Append-only. Cryptographically signed. Mirrored across all archive nodes.</div>
        <div style={{ display: 'grid', gridTemplateColumns: '120px 180px 1fr 140px', gap: 16, padding: '12px 0', borderBottom: `2px solid ${c.rule}`, fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>
          <span>DATE</span><span>TYPE</span><span>DETAIL</span><span style={{ textAlign: 'right' }}>SIGNATURE</span>
        </div>
        {entries.map((e, i) => (
          <div key={i} style={{ display: 'grid', gridTemplateColumns: '120px 180px 1fr 140px', gap: 16, padding: '16px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, alignItems: 'baseline' }}>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.inkSoft }}>{e.d}</span>
            <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.amber }}>{e.t}</span>
            <div>
              <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.45 }}>{e.detail}</div>
              <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic', marginTop: 4 }}>{e.who}</div>
            </div>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>{e.sig}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

// ============================================================
// 7. CORRECTIONS INBOX
// ============================================================
function CorrectionsInbox({ mode = 'dark' }) {
  const c = strataColors(mode);
  const items = [
    { id: '#0241', when: '2h',  art: 'The river that disappeared from the maps',  reader: 'reader · partial-anon',  what: 'Channel-shift figure of 1.2 km contradicted by recent Sentinel-2 re-analysis showing 1.4 km.', state: 'NEW',         action: 'review' },
    { id: '#0240', when: '8h',  art: 'A bridge nobody could find the inspection…', reader: 'reader · S. Iyer',        what: 'Bridge name spelled "Bhagalpur" in caption; should be "Bhagalpura".',                            state: 'IN REVIEW',  action: 'verify' },
    { id: '#0239', when: '1d',  art: 'Inland salinity, mapped',                    reader: 'reader · partial-anon',  what: 'Map legend uses ppt; methodology references mg/L. Inconsistent.',                              state: 'CORRECTED',  action: 'closed' },
    { id: '#0238', when: '3d',  art: 'The sealed-orders index, opened',            reader: 'reader · L. Kim',         what: 'Date format inconsistent in Table 3.',                                                          state: 'CORRECTED',  action: 'closed' },
    { id: '#0237', when: '5d',  art: 'Shift schedules, before and after',          reader: 'reader · partial-anon',  what: 'Disputed but unverifiable — declined with public note.',                                       state: 'DECLINED',   action: 'closed' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="DESK" />
      <div style={{ padding: '36px 48px', maxWidth: 1180, margin: '0 auto' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 20 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 8 }}>CORRECTIONS INBOX</div>
            <div style={{ fontSize: 36, fontWeight: 400, letterSpacing: '-0.012em' }}>5 reports · 1 new</div>
          </div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right', lineHeight: 1.6 }}>response SLA · 72 hours<br/>median this quarter · 41 hours</div>
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: '60px 1fr 200px 100px 80px', gap: 16, padding: '12px 0', borderBottom: `2px solid ${c.rule}`, fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>
          <span>ID</span><span>REPORT</span><span>ARTICLE</span><span>STATE</span><span style={{ textAlign: 'right' }}>WHEN</span>
        </div>
        {items.map((it, i) => (
          <div key={i} style={{ display: 'grid', gridTemplateColumns: '60px 1fr 200px 100px 80px', gap: 16, padding: '18px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, alignItems: 'baseline', opacity: it.state === 'CORRECTED' || it.state === 'DECLINED' ? 0.65 : 1 }}>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: it.state === 'NEW' ? c.amber : c.inkFaint }}>{it.id}</span>
            <div>
              <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.5, marginBottom: 4 }}>{it.what}</div>
              <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic' }}>{it.reader}</div>
            </div>
            <div style={{ fontSize: 12, color: c.inkSoft, lineHeight: 1.4 }}>{it.art}</div>
            <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: it.state === 'NEW' ? c.amber : c.inkFaint }}>{it.state}</span>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>{it.when}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

// ============================================================
// 8. SOURCE ONBOARDING / THREAT-MODEL
// ============================================================
function SourceOnboarding({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '24px 24px', overflow: 'hidden', display: 'flex', flexDirection: 'column' }}>
      <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 24 }}>STEP 2 OF 4 · BEFORE YOU SEND</div>
      <div style={{ fontSize: 26, fontWeight: 400, lineHeight: 1.2, letterSpacing: '-0.01em', marginBottom: 16 }}>What Daylight can and can't protect.</div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14, marginBottom: 20 }}>
        <div style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 14 }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber, marginBottom: 6 }}>WE CAN</div>
          <ul style={{ margin: 0, padding: 0, listStyle: 'none', fontSize: 14, color: c.ink, lineHeight: 1.55 }}>
            <li style={{ paddingLeft: 16, textIndent: -16, marginBottom: 4 }}>— end-to-end encrypt your messages with the reporter</li>
            <li style={{ paddingLeft: 16, textIndent: -16, marginBottom: 4 }}>— strip metadata from documents before they reach the reporter</li>
            <li style={{ paddingLeft: 16, textIndent: -16, marginBottom: 4 }}>— carry your traffic over the x0x network — Bluetooth-mesh and LoRa fall back automatically when the internet is unreachable</li>
            <li style={{ paddingLeft: 16, textIndent: -16 }}>— burn this channel completely on your command</li>
          </ul>
        </div>
        <div style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 14 }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 6 }}>WE CANNOT</div>
          <ul style={{ margin: 0, padding: 0, listStyle: 'none', fontSize: 14, color: c.ink, lineHeight: 1.55 }}>
            <li style={{ paddingLeft: 16, textIndent: -16, marginBottom: 4 }}>— protect you if your device is compromised</li>
            <li style={{ paddingLeft: 16, textIndent: -16, marginBottom: 4 }}>— hide that you visited this page from your network</li>
            <li style={{ paddingLeft: 16, textIndent: -16 }}>— prevent a court from compelling the reporter to testify</li>
          </ul>
        </div>
      </div>
      <div style={{ padding: '14px 16px', border: `1px solid ${c.amber}`, fontSize: 13, color: c.ink, lineHeight: 1.55, marginBottom: 16, background: c.paper ? '#FBE7C2' : '#1A1B26' }}>
        Consider using a device that does not belong to you. The x0x network will reach a relay even if your local internet is filtered or down.
      </div>
      <div style={{ marginTop: 'auto', display: 'flex', gap: 10 }}>
        <span style={{ flex: 1, padding: '14px', textAlign: 'center', border: `1px solid ${c.rule}`, color: c.ink, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em' }}>BACK</span>
        <span style={{ flex: 2, padding: '14px', textAlign: 'center', background: c.amber, color: c.bg, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em' }}>I UNDERSTAND · CONTINUE</span>
      </div>
    </div>
  );
}

// ============================================================
// 9. AGGREGATE NETWORK STATS
// ============================================================
function NetworkStats({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="NETWORK" />
      <div style={{ padding: '40px 48px', maxWidth: 1140, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>NETWORK · FACTS</div>
        <div style={{ fontSize: 44, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.014em', marginBottom: 24, maxWidth: 720 }}>How much light is on the network today.</div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 28, paddingTop: 24, paddingBottom: 32, borderTop: `1px solid ${c.rule}`, borderBottom: `1px solid ${c.rule}` }}>
          {[
            { l: 'ARTICLES', v: '1,847', s: 'across 17 outlets' },
            { l: 'REPORTERS', v: '184',  s: '63% at L4 attestation or above' },
            { l: 'AVG SCORE', v: '74',  s: 'weighted by readership' },
            { l: 'ARCHIVE NODES', v: '6', s: '5 jurisdictions · 99.99% uptime' },
          ].map((m, i) => (
            <div key={i}>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>{m.l}</div>
              <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 64, fontWeight: 200, color: c.ink, lineHeight: 1, letterSpacing: '-0.02em' }}>{m.v}</div>
              <div style={{ fontSize: 12, color: c.inkSoft, fontStyle: 'italic', marginTop: 8 }}>{m.s}</div>
            </div>
          ))}
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 32, marginTop: 28 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>SCORE DISTRIBUTION · ALL ARTICLES</div>
            <div style={{ display: 'flex', alignItems: 'flex-end', gap: 4, height: 120, borderBottom: `1px solid ${c.rule}` }}>
              {[3, 7, 12, 22, 38, 56, 88, 124, 168, 142].map((h, i) => (
                <div key={i} style={{ flex: 1, height: `${h * 0.7}%`, background: c.amber, opacity: 0.25 + (i / 10) * 0.65 }} />
              ))}
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 6 }}>
              <span>0</span><span>50</span><span>100</span>
            </div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>BY BEAT</div>
            {[
              ['Environment', 312, 79],
              ['Press freedom', 268, 81],
              ['Courts', 241, 76],
              ['Infrastructure', 198, 72],
              ['Labor', 174, 68],
            ].map(([beat, n, avg], i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '1fr 60px 60px', gap: 12, padding: '8px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, alignItems: 'baseline' }}>
                <span style={{ fontSize: 13, color: c.ink }}>{beat}</span>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft, textAlign: 'right' }}>{n}</span>
                <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 16, fontWeight: 200, color: c.amber, textAlign: 'right' }}>{avg}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 10. QUARTERLY RECEIPTS LEDGER
// ============================================================
function ReceiptsLedger({ mode = 'dark' }) {
  const c = strataColors(mode);
  const lines = [
    { d: '2026-Q1', cat: 'INCOME · DONATIONS',     line: 'Individual donors · 4,121 contributors',  amt: '+$284,402' },
    { d: '2026-Q1', cat: 'INCOME · GRANT',         line: 'Knight Foundation press-freedom grant',   amt: '+$120,000' },
    { d: '2026-Q1', cat: 'INCOME · TIPS',          line: 'Reporter tips routed (0% fee)',           amt: '+$48,217 (passthrough)' },
    { d: '2026-Q1', cat: 'EXPENSE · PAYROLL',      line: 'Reporters & editors · 11 active',         amt: '−$216,400' },
    { d: '2026-Q1', cat: 'EXPENSE · INFRA',        line: 'Archive nodes, relays, IPFS pinning',     amt: '−$74,180' },
    { d: '2026-Q1', cat: 'EXPENSE · LEGAL',        line: 'Counsel retainer + 2 takedown defenses',  amt: '−$38,640' },
    { d: '2026-Q1', cat: 'EXPENSE · OVERHEAD',     line: 'Foundation operations',                   amt: '−$10,120' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="TRANSPARENCY" />
      <div style={{ padding: '40px 48px', maxWidth: 1080, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>RECEIPTS LEDGER · 2026 Q1</div>
        <div style={{ fontSize: 36, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.012em', marginBottom: 6 }}>Every dollar in. Every dollar out.</div>
        <div style={{ fontSize: 14, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28 }}>Published 14 days after quarter close. Audited annually by an independent firm.</div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 20, paddingBottom: 24, borderBottom: `1px solid ${c.rule}`, marginBottom: 24 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>TOTAL IN</div>
            <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 36, fontWeight: 200, color: c.amber, letterSpacing: '-0.01em', marginTop: 4 }}>$404,402</div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>TOTAL OUT</div>
            <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 36, fontWeight: 200, color: c.ink, letterSpacing: '-0.01em', marginTop: 4 }}>$339,340</div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>RESERVE</div>
            <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 36, fontWeight: 200, color: c.ink, letterSpacing: '-0.01em', marginTop: 4 }}>$65,062</div>
          </div>
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: '100px 200px 1fr 180px', gap: 16, padding: '10px 0', borderBottom: `2px solid ${c.rule}`, fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>
          <span>PERIOD</span><span>CATEGORY</span><span>LINE</span><span style={{ textAlign: 'right' }}>AMOUNT</span>
        </div>
        {lines.map((l, i) => (
          <div key={i} style={{ display: 'grid', gridTemplateColumns: '100px 200px 1fr 180px', gap: 16, padding: '14px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, alignItems: 'baseline' }}>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkSoft }}>{l.d}</span>
            <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft }}>{l.cat}</span>
            <span style={{ fontSize: 13, color: c.ink }}>{l.line}</span>
            <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 13, color: l.amt.startsWith('+') ? c.amber : c.ink, textAlign: 'right' }}>{l.amt}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

// ============================================================
// 11. GOVERNANCE PAGE
// ============================================================
function GovernancePage({ mode = 'dark' }) {
  const c = strataColors(mode);
  const board = [
    { name: 'Pramila Iyer',     role: 'Chair',     bio: 'Former editor, The Caravan. Press-freedom litigator.', conflict: 'Spouse on board of Knight Foundation (recused on grant decisions).' },
    { name: 'Tomás Reyes',      role: 'Treasurer', bio: 'CFO, Open Press Foundation (fiscal sponsor).',          conflict: 'Fiscal sponsor relationship disclosed.' },
    { name: 'Aiyana Whitehorse', role: 'Director', bio: 'Investigative reporter. Deals with state secrets.',     conflict: 'None disclosed.' },
    { name: 'Devansh Patel',    role: 'Director', bio: 'Cryptographer. Designed the post-quantum protocol.',     conflict: 'None disclosed.' },
    { name: 'Hannah Köhler',    role: 'Director', bio: 'Internet Archive board member.',                          conflict: 'Cross-board with archival partner.' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="ABOUT" />
      <div style={{ padding: '40px 48px', maxWidth: 1080, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>GOVERNANCE</div>
        <div style={{ fontSize: 44, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.014em', marginBottom: 6 }}>Who decides, and what they decide.</div>
        <div style={{ fontSize: 14, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28, lineHeight: 1.55, maxWidth: 720 }}>Daylight is operated by the Daylight Foundation, a project of the Open Press Foundation (501(c)(3) fiscal sponsor). The Daylight board has narrow authority by design — operational decisions are made by editors and engineers; the board exists to set policy and resolve conflicts.</div>
        <div style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 14, marginBottom: 32 }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>BOARD · 5 SEATS</div>
          {board.map((b, i) => (
            <div key={i} style={{ display: 'grid', gridTemplateColumns: '180px 100px 1fr', gap: 20, padding: '16px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, alignItems: 'baseline' }}>
              <div style={{ fontSize: 16, color: c.ink }}>{b.name}</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.amber }}>{b.role.toUpperCase()}</div>
              <div>
                <div style={{ fontSize: 13, color: c.ink, lineHeight: 1.5 }}>{b.bio}</div>
                <div style={{ fontSize: 11, color: c.inkSoft, fontStyle: 'italic', marginTop: 4 }}>Conflict: {b.conflict}</div>
              </div>
            </div>
          ))}
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 32 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>WHAT THE BOARD DOES</div>
            <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13, color: c.ink, lineHeight: 1.6 }}>
              <li>Approves the annual budget</li>
              <li>Rules on takedown disputes when editors recuse</li>
              <li>Sets the methodology that drives the score</li>
              <li>Hires and fires the executive editor</li>
            </ul>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>WHAT THE BOARD DOES NOT DO</div>
            <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13, color: c.ink, lineHeight: 1.6 }}>
              <li>Edit articles or assign stories</li>
              <li>Score articles or override the methodology per-article</li>
              <li>Communicate with sources</li>
              <li>Hold operational keys</li>
            </ul>
          </div>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 12. PILLAR ICONS + WORDMARK SPEC + LOCKUPS
// ============================================================
function PillarIcons({ mode = 'dark' }) {
  const c = strataColors(mode);
  const icons = [
    { id: 'capture', label: 'CAPTURE', svg: <g><rect x="6" y="14" width="36" height="22" fill="none" stroke={c.amber} strokeWidth="1.5"/><circle cx="24" cy="25" r="6" fill="none" stroke={c.amber} strokeWidth="1.5"/><rect x="18" y="9" width="12" height="5" fill="none" stroke={c.amber} strokeWidth="1.5"/></g> },
    { id: 'storage', label: 'STORAGE', svg: <g><rect x="8" y="10" width="32" height="6" fill="none" stroke={c.amber} strokeWidth="1.5"/><rect x="8" y="20" width="32" height="6" fill="none" stroke={c.amber} strokeWidth="1.5"/><rect x="8" y="30" width="32" height="6" fill="none" stroke={c.amber} strokeWidth="1.5"/></g> },
    { id: 'identity', label: 'IDENTITY', svg: <g><circle cx="24" cy="20" r="6" fill="none" stroke={c.amber} strokeWidth="1.5"/><path d="M12 38 Q12 28 24 28 Q36 28 36 38" fill="none" stroke={c.amber} strokeWidth="1.5"/><path d="M9 24 L24 9 L39 24" fill="none" stroke={c.amber} strokeWidth="1.5" strokeDasharray="2 2"/></g> },
    { id: 'edits', label: 'EDITS', svg: <g><line x1="10" y1="14" x2="38" y2="14" stroke={c.amber} strokeWidth="1.5"/><line x1="10" y1="24" x2="30" y2="24" stroke={c.amber} strokeWidth="1.5"/><line x1="10" y1="34" x2="34" y2="34" stroke={c.amber} strokeWidth="1.5"/><circle cx="38" cy="14" r="2" fill={c.amber}/><circle cx="30" cy="24" r="2" fill={c.amber}/><circle cx="34" cy="34" r="2" fill={c.amber}/></g> },
    { id: 'citations', label: 'CITATIONS', svg: <g><path d="M14 12 L34 12 L34 30 L26 30 L24 36 L22 30 L14 30 Z" fill="none" stroke={c.amber} strokeWidth="1.5"/><line x1="18" y1="18" x2="30" y2="18" stroke={c.amber} strokeWidth="1.5"/><line x1="18" y1="22" x2="28" y2="22" stroke={c.amber} strokeWidth="1.5"/></g> },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '40px 48px', overflow: 'hidden' }}>
      <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>PILLAR ICONS</div>
      <div style={{ fontSize: 28, fontWeight: 400, marginBottom: 6 }}>Five marks. One geometry.</div>
      <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic', marginBottom: 28 }}>48px grid · 1.5px stroke · monoline. Used in attestation stack, methodology, and inline as small marks.</div>
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(5, 1fr)', gap: 20, paddingTop: 24, borderTop: `1px solid ${c.rule}` }}>
        {icons.map((ic, i) => (
          <div key={i} style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: 12 }}>
            <svg width={96} height={96} viewBox="0 0 48 48">{ic.svg}</svg>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>0{i + 1} · {ic.label}</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>{ic.id}.svg</div>
          </div>
        ))}
      </div>
      <div style={{ marginTop: 32, paddingTop: 18, borderTop: `1px solid ${c.rule}`, display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 24 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>AT 12PX</div>
          <div style={{ display: 'flex', gap: 8 }}>
            {icons.map((ic, i) => <svg key={i} width={12} height={12} viewBox="0 0 48 48">{ic.svg}</svg>)}
          </div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>AT 24PX</div>
          <div style={{ display: 'flex', gap: 12 }}>
            {icons.map((ic, i) => <svg key={i} width={24} height={24} viewBox="0 0 48 48">{ic.svg}</svg>)}
          </div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 10 }}>AT 48PX</div>
          <div style={{ display: 'flex', gap: 16 }}>
            {icons.map((ic, i) => <svg key={i} width={48} height={48} viewBox="0 0 48 48">{ic.svg}</svg>)}
          </div>
        </div>
      </div>
    </div>
  );
}

function WordmarkSpec({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '40px 48px', overflow: 'hidden' }}>
      <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 10 }}>WORDMARK SPEC</div>
      <div style={{ fontSize: 28, fontWeight: 400, marginBottom: 28 }}>Clearspace, sizing, do-not.</div>

      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 32, marginBottom: 32 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>CLEARSPACE · X = HEIGHT OF "d"</div>
          <div style={{ position: 'relative', padding: 60, border: `1px dashed ${c.ruleFnt}`, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
            <WordmarkB mode={mode} size={48} />
            <div style={{ position: 'absolute', top: 20, left: 20, fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>x</div>
            <div style={{ position: 'absolute', top: 20, right: 20, fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>x</div>
            <div style={{ position: 'absolute', bottom: 20, left: 20, fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>x</div>
            <div style={{ position: 'absolute', bottom: 20, right: 20, fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>x</div>
          </div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>MINIMUM SIZES</div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            {[{ s: 14, ctx: 'screen · footers' }, { s: 18, ctx: 'screen · navigation' }, { s: 24, ctx: 'screen · masthead' }, { s: 36, ctx: 'print · letterhead' }].map((m, i) => (
              <div key={i} style={{ display: 'flex', alignItems: 'baseline', gap: 16, paddingBottom: 8, borderBottom: `1px solid ${c.ruleFnt}` }}>
                <WordmarkB mode={mode} size={m.s} />
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{m.s}px · {m.ctx}</span>
              </div>
            ))}
          </div>
        </div>
      </div>

      <div style={{ paddingTop: 18, borderTop: `1px solid ${c.rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 14 }}>DO NOT</div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 16 }}>
          {[
            { what: 'recolor outside palette', sx: { color: '#1652F0' } },
            { what: 'add a drop shadow',       sx: { textShadow: '2px 2px 4px rgba(0,0,0,0.5)' } },
            { what: 'stretch or skew',         sx: { transform: 'scaleX(1.4)' } },
            { what: 'set in title case',        sx: { textTransform: 'capitalize' }, override: 'Daylight' },
          ].map((d, i) => (
            <div key={i} style={{ padding: '20px 16px', border: `1px solid ${c.ruleFnt}`, position: 'relative', textAlign: 'center' }}>
              <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 400, fontSize: 28, color: c.ink, ...d.sx }}>{d.override || 'daylight'}</div>
              <div style={{ position: 'absolute', top: 6, right: 8, fontFamily: "'Inter Tight', sans-serif", fontSize: 14, color: c.amber }}>×</div>
              <div style={{ marginTop: 12, fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>{d.what.toUpperCase()}</div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

window.EvidenceInspector = EvidenceInspector;
window.CitedClaim = CitedClaim;
window.ReaderAccount = ReaderAccount;
window.EditorialWorkflow = EditorialWorkflow;
window.OutletProfile = OutletProfile;
window.TransparencyLog = TransparencyLog;
window.CorrectionsInbox = CorrectionsInbox;
window.SourceOnboarding = SourceOnboarding;
window.NetworkStats = NetworkStats;
window.ReceiptsLedger = ReceiptsLedger;
window.GovernancePage = GovernancePage;
window.PillarIcons = PillarIcons;
window.WordmarkSpec = WordmarkSpec;
