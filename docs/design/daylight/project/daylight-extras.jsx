// daylight-extras.jsx — methodology, app icons, brand book one-pager.

function MethodologyPage({ mode = 'light' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      <Masthead mode={mode} current="METHODOLOGY" />
      <div style={{ padding: '56px 56px 48px', maxWidth: 1100, margin: '0 auto' }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: c.amber, marginBottom: 16 }}>METHODOLOGY · v1.0 · 2026-04-22</div>
        <h1 style={{ fontSize: 56, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.018em', margin: '0 0 24px', maxWidth: 760 }}>
          How the Daylight Score is computed
        </h1>
        <p style={{ fontSize: 19, lineHeight: 1.5, color: c.inkSoft, fontStyle: 'italic', maxWidth: 720, margin: '0 0 36px' }}>
          The score is the sum of five values, each measured against an article's evidence chain. It is reproducible, inspectable, and intentionally simple.
        </p>

        <div style={{ display: 'grid', gridTemplateColumns: '180px 1fr', gap: 32, paddingTop: 24, borderTop: `1px solid ${c.rule}` }}>
          {[
            { layer: '01', label: 'CAPTURE', long: 'Provenance signed at moment of capture',
              detail: 'Fraction of article media that carries a C2PA-style capture signature. We compute it as signed bytes / total bytes, rounded to the nearest integer of 20. Photographs from sources without capture-signing tools are not penalized — they simply do not contribute.' },
            { layer: '02', label: 'STORAGE', long: 'Pinned to a permanent decentralized network',
              detail: 'Whether the article and its source bundle are pinned to a content-addressed network with redundancy ≥ 3 nodes. A binary 20 / 0 today; weighted variants are under consideration.' },
            { layer: '03', label: 'IDENTITY', long: 'Reporter and source attestation depth',
              detail: 'Aggregate of the reporter\'s five-layer attestation stack (domain, cross-platform, press credential, outlet, peer) plus the strongest layer available for each named source. Anonymous sources are valid evidence and do not penalize the score.' },
            { layer: '04', label: 'EDITS', long: 'Revisions transparent and attributed',
              detail: 'Computed from the public revision history. Visible corrections strengthen; silent edits weaken; rollbacks are neutral. The math is a logistic of (transparent edits − silent edits), bounded 0–20.' },
            { layer: '05', label: 'CITATIONS', long: 'Density of links to primary sources',
              detail: 'Citations per factual claim, with a discount for self-citation and a small bonus for cross-checked claims (multiple independent primaries). The metric is asymptotic: density above 1.5/claim does not meaningfully raise the score.' },
          ].map((p, i) => (
            <React.Fragment key={p.layer}>
              <div style={{ paddingTop: 16, borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}` }}>
                <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: c.inkFaint, marginBottom: 6 }}>{p.layer} · max 20</div>
                <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 13, fontWeight: 500, letterSpacing: '0.14em', color: c.ink }}>{p.label}</div>
                <div style={{ fontSize: 13, color: c.inkSoft, marginTop: 4, fontStyle: 'italic' }}>{p.long}</div>
              </div>
              <div style={{ paddingTop: 16, borderTop: i === 0 ? 'none' : `1px solid ${c.ruleFnt}`, fontSize: 16, lineHeight: 1.6, color: c.ink, paddingBottom: 24 }}>
                {p.detail}
              </div>
            </React.Fragment>
          ))}
        </div>

        <div style={{ borderTop: `1px solid ${c.rule}`, marginTop: 16, padding: '32px 0 0', display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 48 }}>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 10 }}>WHAT THE SCORE IS NOT</div>
            <div style={{ fontSize: 15, color: c.inkSoft, lineHeight: 1.6 }}>
              Not a measure of truth. Not a measure of importance. Not a comparison between outlets. A high score does not mean an article is correct; a low score does not mean an article is wrong. The score measures only whether the evidence trail can be inspected.
            </div>
          </div>
          <div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 10 }}>REPRODUCING THIS</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.ink, lineHeight: 1.7 }}>
              $ daylight verify ./article.dly<br/>
              $ daylight score &nbsp;./article.dly<br/>
              <span style={{ color: c.inkFaint }}>→ 86 / 100 · capture 18, storage 18, ident 18, edits 16, cite 16</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

// ---------- App icon ----------
// Wordmark B's mark glyph (rising half-disc on horizon) — adapted for icon scale.
function AppIcon({ size = 256, mode = 'dark', shape = 'square' }) {
  const c = strataColors(mode);
  const r = size * 0.22;
  const horizonY = size * 0.62;
  const radius = shape === 'circle' ? size / 2 : size * 0.18;
  return (
    <svg viewBox={`0 0 ${size} ${size}`} width={size} height={size} style={{ display: 'block', borderRadius: shape === 'square' ? radius : '50%' }}>
      <defs>
        <clipPath id={`ic-${size}-${mode}`}>
          {shape === 'circle'
            ? <circle cx={size/2} cy={size/2} r={size/2} />
            : <rect x="0" y="0" width={size} height={size} rx={radius} />}
        </clipPath>
        <radialGradient id={`ic-glow-${size}-${mode}`} cx="50%" cy={`${(horizonY/size) * 100}%`} r="40%">
          <stop offset="0%" stopColor={c.amber} stopOpacity="0.45" />
          <stop offset="100%" stopColor={c.amber} stopOpacity="0" />
        </radialGradient>
        <clipPath id={`ic-sky-${size}-${mode}`}>
          <rect x="0" y="0" width={size} height={horizonY} />
        </clipPath>
      </defs>
      <g clipPath={`url(#ic-${size}-${mode})`}>
        <rect x="0" y="0" width={size} height={size} fill={c.bg} />
        <rect x="0" y="0" width={size} height={size} fill={`url(#ic-glow-${size}-${mode})`} />
        <circle cx={size/2} cy={horizonY} r={r} fill={c.amber} clipPath={`url(#ic-sky-${size}-${mode})`} />
        <line x1={size * 0.12} y1={horizonY} x2={size * 0.88} y2={horizonY} stroke={c.ink} strokeWidth={Math.max(1, size / 96)} opacity="0.85" />
      </g>
    </svg>
  );
}

function AppIcons({ mode = 'dark' }) {
  const c = strataColors(mode);
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: 40, display: 'flex', flexDirection: 'column', gap: 32 }}>
      <div style={{ display: 'grid', gridTemplateColumns: '180px 1fr', gap: 24, paddingBottom: 12, borderBottom: `1px solid ${c.rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft }}>APP ICON · FAVICON</div>
        <div style={{ fontSize: 13, color: c.inkSoft, fontStyle: 'italic' }}>Half-disc rising over horizon. Same construction at every scale; only the line weight scales.</div>
      </div>
      <div style={{ display: 'flex', alignItems: 'flex-end', gap: 32, flexWrap: 'wrap' }}>
        {[256, 128, 64, 32, 16].map(s => (
          <div key={s} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8 }}>
            <AppIcon size={s} mode={mode} shape="square" />
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>{s}px</div>
          </div>
        ))}
      </div>
      <div style={{ display: 'flex', alignItems: 'flex-end', gap: 32, flexWrap: 'wrap', paddingTop: 24, borderTop: `1px solid ${c.ruleFnt}` }}>
        {[128, 64, 32].map(s => (
          <div key={s} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8 }}>
            <AppIcon size={s} mode={mode} shape="circle" />
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: c.inkFaint }}>{s}px · circle</div>
          </div>
        ))}
        <div style={{ flex: 1, minWidth: 200, fontSize: 13, color: c.inkSoft, fontStyle: 'italic', lineHeight: 1.5 }}>
          The square corner radius scales linearly with size (≈18%). At 16px, the line weight is 1px to remain crisp; at 256px, ~2.5px.
        </div>
      </div>
    </div>
  );
}

// ---------- Brand book one-pager ----------
function BrandOnePager({ mode = 'light' }) {
  const c = strataColors(mode);
  const swatches = [
    ['amber-bright', '#F4B860'],
    ['amber',        '#E89A3C'],
    ['amber-deep',   '#C77A28'],
    ['bg-deep',      '#0A0E1A'],
    ['paper',        '#FAF7F0'],
    ['ink-deep',     '#0F1623'],
  ];
  return (
    <div style={{ background: c.bg, color: c.ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', padding: '56px 56px', overflow: 'hidden' }}>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', borderBottom: `1px solid ${c.rule}`, paddingBottom: 14, marginBottom: 28 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <span style={{ fontSize: 22 }}>daylight</span>
          <span style={{ width: 6, height: 6, borderRadius: '50%', background: c.amber }} />
        </div>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: c.inkSoft, textAlign: 'right' }}>BRAND BOOK · ONE-PAGER · v1.0</div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '1.2fr 1fr', gap: 48 }}>
        <div>
          <h1 style={{ fontSize: 40, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.012em', margin: '0 0 16px' }}>
            Verifiable journalism. The trust infrastructure for stories.
          </h1>
          <p style={{ fontSize: 14, color: c.inkSoft, lineHeight: 1.6, fontStyle: 'italic', maxWidth: 480 }}>
            Daylight is luminous, exact, and enduring. The metaphor is sunrise — light revealing what was hidden, never glare. Closer in tone to The Atlantic, Reuters, or the Internet Archive than to any tech product.
          </p>

          <div style={{ marginTop: 28, paddingTop: 16, borderTop: `1px solid ${c.rule}` }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>VOICE</div>
            <div style={{ fontSize: 14, color: c.ink, lineHeight: 1.6 }}>
              Direct. Lowercase by default. Plain language preferred over jargon, even when describing technical things. Quotes from journalism's tradition (Brandeis, Murrow, Bly), not from tech founders.
            </div>
          </div>

          <div style={{ marginTop: 24, paddingTop: 16, borderTop: `1px solid ${c.rule}` }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 12 }}>DO NOT</div>
            <div style={{ fontSize: 13, color: c.inkSoft, lineHeight: 1.7 }}>
              · red, yellow, or green as signal — ever<br/>
              · shield / lock / checkmark / eye iconography<br/>
              · stock imagery or illustrated people<br/>
              · gradient meshes, glassmorphism, neumorphism<br/>
              · Inter, Roboto, Helvetica, Playfair, Space Grotesk
            </div>
          </div>
        </div>

        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 12 }}>SCORE · CANONICAL</div>
          <StrataArticle values={[9, 8, 9, 8, 9]} mode={mode} animate={false} />

          <div style={{ marginTop: 24, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>PALETTE</div>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 8 }}>
            {swatches.map(([n, hex]) => (
              <div key={n}>
                <div style={{ height: 44, background: hex, border: c.paper && hex.toLowerCase() === '#faf7f0' ? `1px solid ${c.rule}` : 'none' }} />
                <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 9, color: c.inkSoft, marginTop: 4 }}>{hex}</div>
              </div>
            ))}
          </div>

          <div style={{ marginTop: 20, fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.16em', color: c.inkSoft, marginBottom: 8 }}>TYPE</div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 24, color: c.ink }}>Source Serif 4 — display + body</div>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 13, color: c.ink, letterSpacing: '0.04em' }}>INTER TIGHT — UI LABELS</div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: c.ink }}>JetBrains Mono — hashes, code</div>
          </div>
        </div>
      </div>
    </div>
  );
}

window.MethodologyPage = MethodologyPage;
window.AppIcon = AppIcon;
window.AppIcons = AppIcons;
window.BrandOnePager = BrandOnePager;
