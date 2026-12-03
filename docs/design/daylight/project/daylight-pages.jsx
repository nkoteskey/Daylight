// daylight-pages.jsx — pages built around favorites: Wordmark B + Strata score.

function Masthead({ mode, current }) {
  if (typeof window !== 'undefined' && window.__suppressMasthead) return null;
  const c = strataColors(mode);
  return (
    <div style={{
      borderBottom: `1px solid ${c.rule}`,
      padding: '20px 56px',
      display: 'flex',
      justifyContent: 'space-between',
      alignItems: 'center',
      background: c.bg,
    }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
        <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22, color: c.ink }}>daylight</span>
        <span style={{ width: 6, height: 6, borderRadius: '50%', background: c.amber }} />
      </div>
      <div style={{ display: 'flex', gap: 28, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, fontWeight: 500, letterSpacing: '0.16em' }}>
        {['FEED', 'METHODOLOGY', 'SUBMIT', 'SUPPORT'].map(item => (
          <span key={item} style={{ color: item === current ? c.ink : c.inkSoft }}>{item}</span>
        ))}
      </div>
    </div>
  );
}

// ---------- Compact hero score card (fits inside homepage column) ----------
function StrataHeroCard({ values, mode = 'dark' }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif", padding: 28,
      display: 'flex', flexDirection: 'column', position: 'relative', overflow: 'hidden',
      border: `1px solid ${c.rule}`,
    }}>
      <div style={{
        position: 'absolute', left: 0, right: 0, bottom: 0, height: '50%',
        background: `linear-gradient(to top, ${c.haze}${c.paper ? '55' : '99'}, transparent)`,
        pointerEvents: 'none',
      }} />
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.ruleFnt}`, paddingBottom: 12, marginBottom: 20 }}>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>DAYLIGHT SCORE</span>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>HOW MUCH LIGHT</span>
      </div>
      <div style={{ position: 'relative', zIndex: 1, flex: 1, display: 'flex', flexDirection: 'column', justifyContent: 'space-between' }}>
        <div style={{ display: 'flex', alignItems: 'flex-end', gap: 20 }}>
          <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 200, fontSize: 112, lineHeight: 0.95, letterSpacing: '-0.04em', color: c.ink }}>{aggregate}</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, paddingBottom: 12 }}>OF 100<br/>POSSIBLE</div>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 16 }}>
          {STRATA_PILLARS.map((p, i) => {
            const v = values[i] / 10;
            return (
              <div key={p.id} style={{ display: 'grid', gridTemplateColumns: '90px 1fr 28px', gap: 12, alignItems: 'center' }}>
                <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, fontWeight: 500, letterSpacing: '0.14em', color: c.inkSoft }}>{p.label}</span>
                <div style={{ height: 3, background: c.ruleFnt }}>
                  <div style={{ height: 3, width: `${Math.max(2, v * 100)}%`, background: c.amber, opacity: 0.35 + 0.65 * v }} />
                </div>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.ink, textAlign: 'right' }}>{(values[i] * 2).toString().padStart(2, '0')}</span>
              </div>
            );
          })}
        </div>
        <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 13, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.5, paddingTop: 16, marginTop: 16, borderTop: `1px solid ${c.ruleFnt}` }}>
          "Sunlight is said to be the best of disinfectants."
        </div>
      </div>
    </div>
  );
}

// ---------- Homepage hero ----------
function Homepage({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="FEED" />

      {/* Hero */}
      <div style={{ padding: '56px 56px 48px', display: 'grid', gridTemplateColumns: '1.05fr 1fr', gap: 48, maxWidth: 1280, margin: '0 auto' }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 20 }}>VERIFIABLE JOURNALISM · PHASE 1</div>
          <h1 style={{ fontSize: 64, fontWeight: 300, lineHeight: 1.02, letterSpacing: '-0.022em', margin: '0 0 24px', color: c.ink }}>
            How much light<br/>does this story<br/>carry?
          </h1>
          <p style={{ fontSize: 18, lineHeight: 1.5, color: c.inkSoft, fontStyle: 'italic', maxWidth: 460, margin: 0 }}>
            Every article on Daylight carries a cryptographic chain of custody — from the moment a photograph is captured, through every edit, to every cited source.
          </p>
          <div style={{ display: 'flex', gap: 12, marginTop: 32, fontFamily: "'Inter Tight', sans-serif", fontSize: 12, fontWeight: 500, letterSpacing: '0.14em' }}>
            <span style={{ padding: '14px 22px', background: c.amber, color: c.bg }}>READ THE FEED</span>
            <span style={{ padding: '14px 22px', border: `1px solid ${c.rule}`, color: c.ink }}>HOW IT WORKS</span>
          </div>
        </div>
        {/* Score card */}
        <div>
          <StrataHeroCard values={[9, 8, 9, 8, 9]} mode={mode} />
        </div>
      </div>

      {/* Recent articles strip */}
      <div style={{ padding: '40px 56px 56px', borderTop: `1px solid ${c.rule}`, maxWidth: 1320, margin: '0 auto' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 28 }}>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>RECENT INVESTIGATIONS</span>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.04em', color: c.amber }}>view all 41 →</span>
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 32 }}>
          {[
            { kicker: 'ENVIRONMENT', headline: 'The river that disappeared from the maps', byline: 'Anika Sharma · Guwahati', vals: [9,8,9,8,9] },
            { kicker: 'INFRASTRUCTURE', headline: 'A bridge nobody could find the inspection report for', byline: 'Lila Otieno · Nairobi', vals: [6,7,5,6,7] },
            { kicker: 'PRESS FREEDOM', headline: 'When a registry deletes its own filings', byline: 'M. Kowalski · Warsaw', vals: [3,4,2,3,4] },
          ].map((a, i) => (
            <div key={i} style={{ borderTop: `1px solid ${c.rule}`, paddingTop: 16 }}>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 12 }}>{a.kicker}</div>
              <div style={{ fontSize: 22, fontWeight: 400, lineHeight: 1.2, letterSpacing: '-0.005em', marginBottom: 16, color: c.ink }}>{a.headline}</div>
              <div style={{ fontSize: 12, color: c.inkFaint, fontFamily: "'Inter Tight', sans-serif", marginBottom: 16 }}>{a.byline}</div>
              <div style={{ height: 64, border: `1px solid ${c.ruleFnt}` }}>
                <StrataCompact values={a.vals} mode={mode} />
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

// ---------- Source intake screen (mobile) ----------
function SourceIntake({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{
      background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif",
      width: '100%', height: '100%', overflow: 'hidden', position: 'relative',
    }}>
      {/* horizon haze at bottom — calm */}
      <div style={{
        position: 'absolute', left: 0, right: 0, bottom: 0, height: '40%',
        background: `linear-gradient(to top, ${c.haze}${c.paper ? '55' : '88'}, transparent)`,
        pointerEvents: 'none',
      }} />

      <div style={{ padding: '20px 24px', display: 'flex', justifyContent: 'space-between', alignItems: 'center', borderBottom: `1px solid ${c.rule}` }}>
        <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 18, color: c.ink }}>daylight</span>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.amber }}>● ENCRYPTED</span>
      </div>

      <div style={{ padding: '40px 28px', position: 'relative', zIndex: 1 }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 16 }}>SUBMIT TO A REPORTER</div>
        <h2 style={{ fontSize: 36, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.015em', margin: '0 0 16px' }}>
          Take your time.<br/>This channel is yours.
        </h2>
        <p style={{ fontSize: 15, color: c.inkSoft, lineHeight: 1.55, fontStyle: 'italic', margin: '0 0 32px' }}>
          Nothing leaves your device until you press send. The reporter sees only what you choose to share. You can stop or delete at any point.
        </p>

        {/* Recipient */}
        <div style={{ borderTop: `1px solid ${c.rule}`, padding: '20px 0' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 8 }}>RECIPIENT</div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <div style={{ width: 36, height: 36, borderRadius: '50%', background: c.bgElev, border: `1px solid ${c.rule}` }} />
            <div style={{ flex: 1 }}>
              <div style={{ fontSize: 16 }}>Anika Sharma</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, color: c.inkFaint }}>5/5 attestation layers verified</div>
            </div>
            <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, color: c.amber }}>change →</span>
          </div>
        </div>

        {/* Channel detail */}
        <div style={{ borderTop: `1px solid ${c.rule}`, padding: '20px 0' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 12 }}>CHANNEL</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.ink, lineHeight: 1.7 }}>
            <div>encryption · ML-KEM-1024 + X25519</div>
            <div>routing    · 3 hops, no exit logging</div>
            <div>retention  · sender-controlled (default 30d)</div>
          </div>
        </div>

        {/* Attach */}
        <div style={{ borderTop: `1px solid ${c.rule}`, padding: '20px 0' }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkSoft, marginBottom: 12 }}>EVIDENCE</div>
          <div style={{ border: `1px dashed ${c.rule}`, padding: '24px 16px', textAlign: 'center' }}>
            <div style={{ fontSize: 14, color: c.ink, marginBottom: 4 }}>Drop documents, photos, or audio</div>
            <div style={{ fontSize: 12, color: c.inkFaint, fontStyle: 'italic' }}>metadata stripped on your device before send</div>
          </div>
        </div>

        {/* Send */}
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 24 }}>
          <span style={{
            padding: '16px',
            background: c.amber, color: c.bg,
            fontFamily: "'Inter Tight', sans-serif", fontSize: 12, fontWeight: 500, letterSpacing: '0.14em', textAlign: 'center',
          }}>SEND TO ANIKA</span>
          <span style={{ fontSize: 11, color: c.inkFaint, textAlign: 'center', fontStyle: 'italic' }}>
            no account · no email · no phone
          </span>
        </div>
      </div>
    </div>
  );
}

// ---------- OG / social share card ----------
function ShareCard({ mode = 'dark', vals = [9,8,9,8,9] }) {
  const c = strataColors(mode);
  const aggregate = Math.round(vals.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif",
      padding: '40px 56px', display: 'flex', flexDirection: 'column',
      position: 'relative', overflow: 'hidden',
    }}>
      <div style={{
        position: 'absolute', left: 0, right: 0, bottom: 0, height: '50%',
        background: `linear-gradient(to top, ${c.haze}${c.paper ? '55' : '99'}, transparent)`,
      }} />

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', borderBottom: `1px solid ${c.rule}`, paddingBottom: 12 }}>
        <span style={{ fontSize: 22 }}>daylight</span>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.inkSoft }}>INVESTIGATION</span>
      </div>

      <div style={{ flex: 1, display: 'grid', gridTemplateColumns: '1fr 280px', gap: 40, paddingTop: 32, position: 'relative', zIndex: 1, alignItems: 'end' }}>
        <div>
          <div style={{ fontSize: 44, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.015em', color: c.ink, marginBottom: 16 }}>
            The river that disappeared from the maps
          </div>
          <div style={{ fontSize: 14, color: c.inkSoft, fontFamily: "'Inter Tight', sans-serif" }}>Anika Sharma · daylight.press</div>
        </div>
        <div style={{ borderLeft: `1px solid ${c.rule}`, paddingLeft: 24 }}>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 4 }}>DAYLIGHT SCORE</div>
          <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 200, fontSize: 96, lineHeight: 1, letterSpacing: '-0.04em', color: c.ink }}>{aggregate}</div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4, marginTop: 16 }}>
            {STRATA_PILLARS.map((p, i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '64px 1fr', gap: 8, alignItems: 'center' }}>
                <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.14em', color: c.inkSoft }}>{p.label}</span>
                <div style={{ height: 2, background: c.ruleFnt }}>
                  <div style={{ height: 2, width: `${(vals[i] / 10) * 100}%`, background: c.amber, opacity: 0.4 + 0.6 * (vals[i] / 10) }} />
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

// ---------- Article page (Strata variant) ----------
function ArticlePageStrata({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="FEED" />

      <div style={{ padding: '48px 56px', maxWidth: 1240, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 16 }}>INVESTIGATION · ENVIRONMENT</div>
        <h1 style={{ fontSize: 60, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.015em', margin: '0 0 24px', maxWidth: 820, color: c.ink }}>
          The river that disappeared from the maps
        </h1>
        <p style={{ fontSize: 21, lineHeight: 1.45, color: c.inkSoft, fontStyle: 'italic', maxWidth: 720, margin: '0 0 36px' }}>
          For three years, a tributary of the Brahmaputra moved 1.4 kilometers north. Government surveys did not record the change. We found the photographs that did.
        </p>

        <div style={{ display: 'flex', gap: 16, alignItems: 'center', paddingTop: 20, borderTop: `1px solid ${c.rule}`, paddingBottom: 24 }}>
          <div style={{ width: 44, height: 44, borderRadius: '50%', background: c.bgElev, border: `1px solid ${c.rule}` }} />
          <div style={{ flex: 1 }}>
            <div style={{ fontSize: 15, fontWeight: 500, color: c.ink }}>Anika Sharma</div>
            <div style={{ fontSize: 12, color: c.inkFaint, fontFamily: "'Inter Tight', sans-serif", letterSpacing: '0.04em' }}>Reporter · 5/5 attestation layers ▪ Last edit 2026-04-22</div>
          </div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, textAlign: 'right' }}>
            <div>2026-04-22 · 18 min read</div>
            <div>3 corrections · all visible</div>
          </div>
        </div>

        {/* Strata article card */}
        <div style={{ height: 240, marginBottom: 40 }}>
          <StrataArticle values={[9, 8, 9, 8, 9]} mode={mode} animate={false} />
        </div>

        <div style={{ fontSize: 18, lineHeight: 1.65, maxWidth: 720, color: c.ink }}>
          <p style={{ margin: '0 0 18px' }}>The first photograph arrived on a Tuesday in November. It was taken from the deck of a fishing boat by a woman named Bhadra, who had been making the same crossing for twenty-six years and could no longer find the channel. The image was unremarkable: a stretch of brown water, a low bank, a sky going to dusk. What made it useful was the timestamp baked into its capture signature, and the GPS coordinates that placed it nine hundred meters from where her grandfather had marked the bank with a stone in 1971.</p>
          <p style={{ margin: '0 0 18px' }}>Over the next eight months, <a href="#" style={{ color: c.amber, textDecoration: 'underline', textDecorationColor: c.amber, textUnderlineOffset: 3 }}>forty-one boatmen</a> sent us images from the same stretch of river…</p>
        </div>
      </div>
    </div>
  );
}

window.Masthead = Masthead;
window.Homepage = Homepage;
window.SourceIntake = SourceIntake;
window.ShareCard = ShareCard;
window.ArticlePageStrata = ArticlePageStrata;
window.StrataHeroCard = StrataHeroCard;
