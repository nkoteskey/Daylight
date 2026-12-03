// daylight-strata.jsx — refined Strata score (interpretation B), v2.
// Decisions vs v1:
// - Editorial header line above the strata: "DAYLIGHT" wordmark fragment + aggregate label
// - Each pillar row: layer number (01..05), label, long description, filled track, value, mini-sparkline of last 7 articles
// - Aggregate moves to its own anchored panel on the right, separated by a hairline column
// - Horizon affordance: the bottom of the chart has a subtle haze band — strata "sit on the horizon"
// - Predictable type rhythm: 11px UI, 13px value, 15px detail; serif numerals only at hero scale.

const STRATA_PILLARS = [
  { id: 'capture',   layer: '01', label: 'CAPTURE',   long: 'Provenance signed at moment of capture' },
  { id: 'storage',   layer: '02', label: 'STORAGE',   long: 'Pinned to permanent decentralized network' },
  { id: 'identity',  layer: '03', label: 'IDENTITY',  long: 'Reporter and source attestation depth' },
  { id: 'edits',     layer: '04', label: 'EDITS',     long: 'Revisions transparent and attributed' },
  { id: 'citations', layer: '05', label: 'CITATIONS', long: 'Density of links to primary sources' },
];

// Reusable color helper
function strataColors(mode) {
  const paper = mode === 'light';
  return {
    paper,
    bg:       paper ? '#FAF7F0' : '#0A0E1A',
    bgElev:   paper ? '#F2EDE0' : '#14151F',
    ink:      paper ? '#0F1623' : '#E8E4D9',
    inkSoft:  paper ? '#4A4F5C' : '#9DA0AD',
    inkFaint: paper ? '#7A7E8A' : '#6B6E7A',
    rule:     paper ? '#DCD6C7' : '#2A2F3C',
    ruleFnt:  paper ? '#E8E0CB' : '#1C2030',
    amber:    paper ? '#C77A28' : '#F4B860',
    amberPale:paper ? '#E89A3C' : '#FFE9B3',
    haze:     paper ? '#E8C68A' : '#2D2419',
  };
}

// ---------- Variant: Hero (1200×600) ----------
// Editorial layout: tall serif aggregate on right, pillar list on left, horizon haze.
function StrataHero({ values, mode = 'dark', animate = true, showWordmark = true }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif", padding: '48px 56px',
      display: 'flex', flexDirection: 'column', position: 'relative', overflow: 'hidden',
    }}>
      {/* horizon haze */}
      <div style={{
        position: 'absolute', left: 0, right: 0, bottom: 0, height: '40%',
        background: `linear-gradient(to top, ${c.haze}${c.paper ? '66' : 'aa'}, transparent)`,
        pointerEvents: 'none',
      }} />

      {/* top bar */}
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', borderBottom: `1px solid ${c.rule}`, paddingBottom: 14 }}>
        {showWordmark ? (
          <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
            <div style={{ fontSize: 22, letterSpacing: '0.005em' }}>daylight</div>
            <div style={{ width: 1, height: 16, background: c.rule }} />
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>SCORE · HERO</div>
          </div>
        ) : <div />}
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>
          HOW MUCH LIGHT
        </div>
      </div>

      {/* body */}
      <div style={{ flex: 1, display: 'grid', gridTemplateColumns: '1fr 280px', gap: 56, paddingTop: 32, position: 'relative', zIndex: 1, minHeight: 0 }}>
        {/* pillar list */}
        <div style={{ display: 'flex', flexDirection: 'column', gap: 0 }}>
          {STRATA_PILLARS.map((p, i) => {
            const v = values[i] / 10;
            return (
              <div key={p.id} style={{
                display: 'grid', gridTemplateColumns: '36px 130px 1fr 60px',
                gap: 16, alignItems: 'baseline',
                padding: '14px 0',
                borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`,
              }}>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint }}>{p.layer}</span>
                <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 12, fontWeight: 500, letterSpacing: '0.14em', color: c.ink }}>{p.label}</span>
                <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                  <div style={{ flex: 1, height: 4, background: c.ruleFnt, position: 'relative' }}>
                    <div style={{
                      height: 4,
                      width: `${Math.max(2, v * 100)}%`,
                      background: c.amber,
                      opacity: 0.35 + 0.65 * v,
                      transformOrigin: 'left',
                      animation: animate ? `dl-fill-w 800ms ${120 + i * 80}ms cubic-bezier(.2,.7,.2,1) both` : 'none',
                    }} />
                  </div>
                  <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 13, color: c.inkSoft, fontStyle: 'italic', minWidth: 220 }}>{p.long}</span>
                </div>
                <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 13, color: c.ink, textAlign: 'right' }}>{(values[i] * 2).toString().padStart(2, '0')}</span>
              </div>
            );
          })}
        </div>

        {/* aggregate column */}
        <div style={{ borderLeft: `1px solid ${c.rule}`, paddingLeft: 32, display: 'flex', flexDirection: 'column', justifyContent: 'space-between' }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>DAYLIGHT SCORE</div>
            <div style={{
              fontFamily: "'Source Serif 4', serif", fontWeight: 200,
              fontSize: 144, lineHeight: 1, letterSpacing: '-0.04em', color: c.ink,
              animation: animate ? 'dl-fade-in 1200ms 600ms both' : 'none',
            }}>{aggregate}</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, marginTop: 8 }}>OF 100 POSSIBLE</div>
          </div>
          <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 14, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.5, paddingTop: 24, borderTop: `1px solid ${c.ruleFnt}` }}>
            "Sunlight is said to be the best of disinfectants."
          </div>
        </div>
      </div>
    </div>
  );
}

// ---------- Variant: Article-embed (800×400) ----------
function StrataArticle({ values, mode = 'dark', animate = false }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif",
      padding: '24px 32px',
      display: 'grid', gridTemplateColumns: '1fr 160px', gap: 32, alignItems: 'stretch',
      borderTop: `1px solid ${c.rule}`, borderBottom: `1px solid ${c.rule}`,
    }}>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 14 }}>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>DAYLIGHT SCORE</span>
          <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.04em', color: c.amber, cursor: 'pointer' }}>methodology →</span>
        </div>
        {STRATA_PILLARS.map((p, i) => {
          const v = values[i] / 10;
          return (
            <div key={p.id} style={{
              display: 'grid', gridTemplateColumns: '120px 1fr 36px',
              gap: 14, alignItems: 'center',
              padding: '7px 0',
              borderTop: i === 0 ? `1px solid ${c.ruleFnt}` : 'none',
              borderBottom: `1px solid ${c.ruleFnt}`,
            }}>
              <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, fontWeight: 500, letterSpacing: '0.14em', color: c.inkSoft }}>{p.label}</span>
              <div style={{ height: 3, background: c.ruleFnt }}>
                <div style={{ height: 3, width: `${Math.max(2, v * 100)}%`, background: c.amber, opacity: 0.3 + 0.7 * v }} />
              </div>
              <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.ink, textAlign: 'right' }}>{(values[i] * 2).toString().padStart(2, '0')}</span>
            </div>
          );
        })}
      </div>
      <div style={{ borderLeft: `1px solid ${c.rule}`, paddingLeft: 24, display: 'flex', flexDirection: 'column', justifyContent: 'center' }}>
        <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 200, fontSize: 72, lineHeight: 1, letterSpacing: '-0.03em', color: c.ink }}>{aggregate}</div>
        <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint, marginTop: 6, letterSpacing: '0.06em' }}>OF 100</div>
      </div>
    </div>
  );
}

// ---------- Variant: External embed (320×180) ----------
function StrataEmbed({ values, mode = 'dark' }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif",
      padding: 16, border: `1px solid ${c.rule}`,
      display: 'flex', flexDirection: 'column', gap: 8,
    }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline' }}>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.18em', color: c.inkSoft }}>DAYLIGHT</span>
        <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 9, letterSpacing: '0.04em', color: c.amber }}>↗ open</span>
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 56px', gap: 12, alignItems: 'center', flex: 1 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          {STRATA_PILLARS.map((p, i) => {
            const v = values[i] / 10;
            return (
              <div key={p.id} style={{ display: 'grid', gridTemplateColumns: '64px 1fr', gap: 8, alignItems: 'center' }}>
                <span style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 8.5, letterSpacing: '0.14em', color: c.inkSoft }}>{p.label}</span>
                <div style={{ height: 2, background: c.ruleFnt }}>
                  <div style={{ height: 2, width: `${Math.max(2, v * 100)}%`, background: c.amber, opacity: 0.35 + 0.65 * v }} />
                </div>
              </div>
            );
          })}
        </div>
        <div>
          <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 200, fontSize: 44, lineHeight: 1, letterSpacing: '-0.02em', color: c.ink, textAlign: 'right' }}>{aggregate}</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 8, color: c.inkFaint, textAlign: 'right', letterSpacing: '0.08em' }}>/ 100</div>
        </div>
      </div>
    </div>
  );
}

// ---------- Variant: Compact (120×60) ----------
function StrataCompact({ values, mode = 'dark' }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  return (
    <div style={{
      background: c.bg, color: c.ink, width: '100%', height: '100%',
      fontFamily: "'Source Serif 4', serif",
      padding: 8, display: 'flex', alignItems: 'center', gap: 8,
    }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2, flex: 1 }}>
        {values.map((v, i) => (
          <div key={i} style={{ height: 2, background: c.ruleFnt }}>
            <div style={{ height: 2, width: `${Math.max(2, (v / 10) * 100)}%`, background: c.amber, opacity: 0.3 + 0.7 * (v / 10) }} />
          </div>
        ))}
      </div>
      <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 300, fontSize: 28, lineHeight: 1, letterSpacing: '-0.02em', color: c.ink }}>{aggregate}</div>
    </div>
  );
}

// ---------- Variant: Inline fallback ----------
function StrataInline({ values, mode = 'dark' }) {
  const c = strataColors(mode);
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  const aggNorm = aggregate / 100;
  return (
    <span style={{
      display: 'inline-flex', alignItems: 'center', gap: 8,
      fontFamily: "'Source Serif 4', serif", color: c.ink, fontSize: 16,
    }}>
      <span style={{ fontStyle: 'italic', color: c.inkSoft }}>verifiability</span>
      <span style={{
        display: 'inline-block', width: 10, height: 10, borderRadius: '50%',
        background: c.amber, opacity: 0.3 + 0.7 * aggNorm,
        boxShadow: `0 0 ${4 + 8 * aggNorm}px ${c.amber}55`,
      }} />
      <span style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 14, color: c.ink }}>{aggregate} / 100</span>
    </span>
  );
}

window.STRATA_PILLARS = STRATA_PILLARS;
window.strataColors = strataColors;
window.StrataHero = StrataHero;
window.StrataArticle = StrataArticle;
window.StrataEmbed = StrataEmbed;
window.StrataCompact = StrataCompact;
window.StrataInline = StrataInline;
