// daylight-final.jsx — remaining surfaces from the brief.

// ---------- Reader feed (mobile) ----------
function ReaderFeed({ mode = 'light' }) {
  const c = strataColors(mode);
  const items = [
    { kicker: 'ENVIRONMENT', headline: 'The river that disappeared from the maps', byline: 'Anika Sharma', outlet: 'daylight.press', vals: [9,8,9,8,9], time: '2h' },
    { kicker: 'INFRASTRUCTURE', headline: 'A bridge nobody could find the inspection report for', byline: 'Lila Otieno', outlet: 'east.review', vals: [6,7,5,6,7], time: '5h' },
    { kicker: 'PRESS FREEDOM', headline: 'When a registry deletes its own filings', byline: 'M. Kowalski', outlet: 'daylight.press', vals: [3,4,2,3,4], time: '11h' },
    { kicker: 'COURTS', headline: 'Three years of sealed orders, in one place', byline: 'D. Reyes', outlet: 'court-transcript.org', vals: [8,7,8,7,8], time: '1d' },
    { kicker: 'LABOR', headline: 'The shift schedule that vanished from the cloud', byline: 'P. Mehta', outlet: 'daylight.press', vals: [5,6,4,5,6], time: '2d' },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <div style={{ borderBottom: `1px solid ${c.rule}`, padding: '20px 24px', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span style={{ fontSize: 20 }}>daylight</span>
          <span style={{ width: 5, height: 5, borderRadius: '50%', background: c.amber }} />
        </div>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft }}>FEED</span>
      </div>
      <div style={{ padding: '20px 24px 8px' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 4 }}>SOURCE-CONTROLLED · CHRONOLOGICAL</div>
        <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic' }}>17 outlets · 41 reporters · no algorithm</div>
      </div>
      <div style={{ padding: '0 24px' }}>
        {items.map((a, i) => (
          <div key={i} style={{ borderTop: `1px solid ${c.rule}`, padding: '20px 0' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>
              <span>{a.kicker}</span>
              <span>{a.outlet} · {a.time}</span>
            </div>
            <div style={{ fontSize: 19, fontWeight: 400, lineHeight: 1.2, letterSpacing: '-0.005em', color: c.ink, marginBottom: 8 }}>{a.headline}</div>
            <div style={{ fontSize: 12, color: c.inkFaint, fontFamily: "'Inter Tight', sans-serif", marginBottom: 10 }}>{a.byline}</div>
            <div style={{ height: 40, border: `1px solid ${c.ruleFnt}` }}>
              <StrataCompact values={a.vals} mode={mode} />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

// ---------- "How others covered this" panel ----------
function OthersCovered({ mode = 'light' }) {
  const c = strataColors(mode);
  const outlets = [
    { name: 'Daylight',           url: 'daylight.press',       claim: 'A tributary of the Brahmaputra moved 1.4 km north over three years; government surveys did not record the change.', vals: [9,8,9,8,9] },
    { name: 'The Hindu',          url: 'thehindu.com',         claim: 'Riverbank erosion in Assam has accelerated, residents say. State authorities dispute the scale.', vals: [4,3,7,5,5] },
    { name: 'Reuters',            url: 'reuters.com',          claim: 'New satellite analysis shows shifts in Brahmaputra channel of "approximately one kilometer."',                  vals: [3,4,7,4,6] },
    { name: 'East Review',        url: 'east.review',          claim: 'Boatmen photographs and capture-signed evidence corroborate channel movement north of Dhubri.',                vals: [7,6,6,6,7] },
    { name: 'Assam Public Daily', url: 'assampublicdaily.in',  claim: 'Officials reject reports of significant channel movement; matter remains under review.',                       vals: [2,2,3,2,3] },
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '32px 40px', overflow: 'hidden' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.rule}`, paddingBottom: 12, marginBottom: 20 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>HOW OTHERS COVERED THIS</div>
          <div style={{ fontSize: 22, fontWeight: 400, marginTop: 4 }}>The river that disappeared from the maps</div>
        </div>
        <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>5 outlets · same factual story<br/>updated 2026-04-22</div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column' }}>
        {outlets.map((o, i) => {
          const aggregate = Math.round(o.vals.reduce((a, b) => a + b, 0) * 2);
          return (
            <div key={i} style={{
              display: 'grid', gridTemplateColumns: '180px 1fr 200px 64px',
              gap: 24, alignItems: 'center',
              borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`,
              background: o.name === 'Daylight' ? (c.paper ? '#F4EEDD' : '#161A26') : 'transparent',
              padding: o.name === 'Daylight' ? '18px 16px' : '18px 0',
              margin: o.name === 'Daylight' ? '0 -16px' : 0,
            }}>
              <div>
                <div style={{ fontSize: 16, fontWeight: 500, color: c.ink }}>{o.name}</div>
                <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 2 }}>{o.url}</div>
              </div>
              <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.5, fontStyle: 'italic' }}>"{o.claim}"</div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 3 }}>
                {STRATA_PILLARS.map((p, k) => {
                  const v = o.vals[k] / 10;
                  return (
                    <div key={k} style={{ display: 'grid', gridTemplateColumns: '60px 1fr', gap: 8, alignItems: 'center' }}>
                      <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 8, letterSpacing: '0.14em', color: c.inkSoft }}>{p.label}</span>
                      <div style={{ height: 2, background: c.ruleFnt }}>
                        <div style={{ height: 2, width: `${Math.max(2, v * 100)}%`, background: c.amber, opacity: 0.3 + 0.7 * v }} />
                      </div>
                    </div>
                  );
                })}
              </div>
              <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 200, fontSize: 38, lineHeight: 1, letterSpacing: '-0.03em', color: c.ink, textAlign: 'right' }}>{aggregate}</div>
            </div>
          );
        })}
      </div>
      <div style={{ marginTop: 20, paddingTop: 14, borderTop: `1px solid ${c.rule}`, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, color: c.inkFaint, fontStyle: 'italic' }}>
        Score reflects evidence verifiability, not factual correctness. A higher score does not mean an outlet is right.
      </div>
    </div>
  );
}

// ---------- Donation page ----------
function DonationPage({ mode = 'light' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="SUPPORT" />
      <div style={{ padding: '56px 56px', maxWidth: 980, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 16 }}>SUPPORT THE FOUNDATION</div>
        <h1 style={{ fontSize: 56, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.018em', margin: '0 0 20px', maxWidth: 720 }}>
          Daylight is donation-funded.<br/>It will stay that way.
        </h1>
        <p style={{ fontSize: 17, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.55, maxWidth: 640, margin: '0 0 40px' }}>
          No advertising. No paywall. No data resale. Donations are received by Daylight's fiscal sponsor, the Open Press Foundation. We publish a quarterly receipts ledger; every line is public.
        </p>

        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 16, paddingTop: 24, borderTop: `1px solid ${c.rule}` }}>
          {[
            { amt: '$25',  note: 'a single investigation' },
            { amt: '$120', note: 'a month of one reporter' },
            { amt: '$500', note: 'a quarter of archive nodes' },
          ].map((t, i) => (
            <div key={i} style={{ border: `1px solid ${c.rule}`, padding: '20px 20px', background: i === 1 ? (c.paper ? '#F4EEDD' : '#161A26') : 'transparent' }}>
              <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 36, fontWeight: 300, color: c.ink, letterSpacing: '-0.01em' }}>{t.amt}</div>
              <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic', marginTop: 6 }}>{t.note}</div>
            </div>
          ))}
        </div>

        <div style={{ display: 'flex', gap: 12, marginTop: 24, fontFamily: "'Inter Tight', sans-serif", fontSize: 12, fontWeight: 500, letterSpacing: '0.14em' }}>
          <span style={{ padding: '14px 22px', background: c.amber, color: c.bg }}>GIVE ONCE</span>
          <span style={{ padding: '14px 22px', border: `1px solid ${c.rule}`, color: c.ink }}>GIVE MONTHLY</span>
          <span style={{ padding: '14px 22px', border: `1px solid ${c.rule}`, color: c.ink }}>USDC / BTC / ACH</span>
        </div>

        <div style={{ marginTop: 48, paddingTop: 24, borderTop: `1px solid ${c.rule}`, display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 32 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>WHERE IT GOES</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.ink, lineHeight: 1.8 }}>
              reporters & editors · 64%<br/>
              archive infrastructure · 22%<br/>
              security & legal · 11%<br/>
              foundation overhead · 3%
            </div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>FISCAL SPONSOR</div>
            <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.55 }}>Open Press Foundation · 501(c)(3) · EIN 87-2241804. Donations are tax-deductible in the U.S. View the public ledger →</div>
          </div>
        </div>
      </div>
    </div>
  );
}

// ---------- Tipping flow ----------
function TippingFlow({ mode = 'light' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '20px 24px', overflow: 'hidden' }}>
      <div style={{ borderBottom: `1px solid ${c.rule}`, paddingBottom: 12, marginBottom: 24, display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft }}>← BACK</span>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.amber }}>● 0% FEE</span>
      </div>
      <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>TIP A REPORTER</div>
      <div style={{ fontSize: 28, fontWeight: 400, lineHeight: 1.15, letterSpacing: '-0.012em', marginBottom: 24 }}>To Anika Sharma, directly. Daylight takes nothing.</div>
      <div style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '16px 0', borderTop: `1px solid ${c.rule}` }}>
        <div style={{ width: 40, height: 40, borderRadius: '50%', background: c.bgElev, border: `1px solid ${c.rule}` }} />
        <div style={{ flex: 1 }}>
          <div style={{ fontSize: 15 }}>Anika Sharma</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>0x7c81…c41e</div>
        </div>
      </div>
      <div style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 20, marginTop: 4 }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 12 }}>AMOUNT · USDC</div>
        <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
          {['$5', '$15', '$50'].map((a, i) => (
            <div key={i} style={{
              flex: 1, padding: '14px 0', textAlign: 'center',
              background: i === 1 ? c.amber : 'transparent',
              color: i === 1 ? c.bg : c.ink,
              border: `1px solid ${i === 1 ? c.amber : c.rule}`,
              fontFamily: "'Source Serif 4', serif", fontSize: 18,
            }}>{a}</div>
          ))}
        </div>
        <div style={{ border: `1px solid ${c.rule}`, padding: '14px 16px', fontFamily: "'JetBrains Mono', monospace", fontSize: 14, color: c.inkSoft }}>
          custom · ___
        </div>
      </div>
      <div style={{ marginTop: 20, fontSize: 12, color: c.inkFaint, lineHeight: 1.55, fontStyle: 'italic' }}>
        Settles on Base in roughly 2 seconds. Daylight charges 0%. The reporter receives the full amount minus network gas (~$0.02).
      </div>
      <div style={{ marginTop: 24, padding: '16px', background: c.amber, color: c.bg, fontFamily: "'Inter Tight', sans-serif", fontSize: 12, fontWeight: 500, letterSpacing: '0.14em', textAlign: 'center' }}>
        SEND $15 TO ANIKA
      </div>
    </div>
  );
}

// ---------- Animation spec ----------
function AnimationSpec({ mode = 'light' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '40px 48px', overflow: 'hidden' }}>
      <div style={{ display: 'grid', gridTemplateColumns: '180px 1fr', gap: 24, paddingBottom: 14, borderBottom: `1px solid ${c.rule}`, marginBottom: 28 }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>ANIMATION SPEC</div>
        <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic' }}>Bloom on initial display. Hold static after. Replay on hover for interactive contexts only.</div>
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 40 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 10 }}>TIMELINE · 1100ms TOTAL</div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            {[
              ['000ms', 'haze fades in', 'opacity 0 → 1, 240ms ease-out'],
              ['120ms', 'pillar 01 — capture beam rises', 'scaleY 0 → 1, 800ms cubic-bezier(.2,.7,.2,1)'],
              ['200ms', 'pillar 02 — storage', 'staggered +80ms each'],
              ['280ms', 'pillar 03 — identity', ''],
              ['360ms', 'pillar 04 — edits', ''],
              ['440ms', 'pillar 05 — citations', ''],
              ['600ms', 'aggregate number fades in', 'translateY 8 → 0, opacity 0 → 1, 600ms'],
              ['1100ms', 'static state · animation complete', 'no further motion until interaction'],
            ].map(([t, what, how], i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '64px 1fr', gap: 10, padding: '8px 0', borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}` }}>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{t}</span>
                <div>
                  <div style={{ fontSize: 13, color: c.ink }}>{what}</div>
                  {how && <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkSoft, marginTop: 2 }}>{how}</div>}
                </div>
              </div>
            ))}
          </div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 10 }}>PRINCIPLES</div>
          <div style={{ fontSize: 14, lineHeight: 1.6, color: c.ink }}>
            Light arrives. It does not flicker. It does not pulse. Once present, it holds.
            <br/><br/>
            Easing is always asymmetric — fast in, slow settle — to suggest the moment of dawn rather than mechanical motion.
            <br/><br/>
            <em style={{ color: c.inkSoft }}>Reduced motion: skip the bloom; render the final state immediately. The score is information first, motion second.</em>
          </div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginTop: 28, marginBottom: 10 }}>NEVER</div>
          <div style={{ fontSize: 13, color: c.inkSoft, lineHeight: 1.6 }}>
            · loop the animation<br/>
            · use easing functions that overshoot<br/>
            · animate the score number counting up<br/>
            · play sound
          </div>
        </div>
      </div>
    </div>
  );
}

window.ReaderFeed = ReaderFeed;
window.OthersCovered = OthersCovered;
window.DonationPage = DonationPage;
window.TippingFlow = TippingFlow;
window.AnimationSpec = AnimationSpec;
