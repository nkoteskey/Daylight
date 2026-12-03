// daylight-applications.jsx — wordmarks, type/color specimens, article + reporter mockups.

// ---------- Wordmark exploration ----------
function WordmarkA({ mode = 'dark', size = 72 }) {
  // Default: pure type, lowercase, slightly relaxed tracking. Subtle ink-trap on 'l'.
  const ink = mode === 'light' ? '#0F1623' : '#E8E4D9';
  return (
    <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 400, fontSize: size, color: ink, letterSpacing: '0.005em', lineHeight: 1, fontFeatureSettings: '"liga" 1, "dlig" 1' }}>
      daylight
    </div>
  );
}

function WordmarkB({ mode = 'dark', size = 72 }) {
  // With a horizon-mark accent: a thin horizontal underline broken by a dot
  // (sun on horizon) sitting under the wordmark.
  const ink = mode === 'light' ? '#0F1623' : '#E8E4D9';
  const amber = mode === 'light' ? '#C77A28' : '#F4B860';
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: size * 0.18, alignItems: 'flex-start' }}>
      <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 400, fontSize: size, color: ink, letterSpacing: '0.005em', lineHeight: 1 }}>
        daylight
      </div>
      <svg viewBox="0 0 200 8" width={size * 3} height={size * 0.12} style={{ display: 'block' }}>
        <line x1="0" y1="4" x2="86" y2="4" stroke={ink} strokeWidth="1" opacity="0.7" />
        <circle cx="100" cy="4" r="3" fill={amber} />
        <line x1="114" y1="4" x2="200" y2="4" stroke={ink} strokeWidth="1" opacity="0.7" />
      </svg>
    </div>
  );
}

function WordmarkC({ mode = 'dark', size = 72 }) {
  // Small-caps masthead style: DAYLIGHT in caps with extreme letterspacing,
  // sitting between two thin rules.
  const ink = mode === 'light' ? '#0F1623' : '#E8E4D9';
  const rule = mode === 'light' ? '#9C7038' : '#3A2E1C';
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: size * 0.12 }}>
      <div style={{ width: '100%', height: 1, background: rule }} />
      <div style={{ fontFamily: "'Source Serif 4', serif", fontWeight: 300, fontSize: size * 0.5, color: ink, letterSpacing: '0.6em', textTransform: 'uppercase', paddingLeft: '0.6em' }}>
        Daylight
      </div>
      <div style={{ width: '100%', height: 1, background: rule }} />
    </div>
  );
}

function MarkGlyph({ mode = 'dark', size = 64 }) {
  // The horizon-and-sun glyph: a thin horizontal rule with a small filled
  // half-disc rising above its center. Mono-line, monochromatic.
  const ink = mode === 'light' ? '#0F1623' : '#E8E4D9';
  const amber = mode === 'light' ? '#C77A28' : '#F4B860';
  const r = size * 0.28;
  return (
    <svg viewBox="0 0 100 60" width={size} height={size * 0.6} style={{ display: 'block' }}>
      <defs>
        <clipPath id={`mg-clip-${size}`}>
          <rect x="0" y="0" width="100" height="38" />
        </clipPath>
      </defs>
      <circle cx="50" cy="38" r={r * 100 / size} fill={amber} clipPath={`url(#mg-clip-${size})`} />
      <line x1="0" y1="38" x2="100" y2="38" stroke={ink} strokeWidth="1.5" />
    </svg>
  );
}

// ---------- Type specimen ----------
function TypeSpecimen({ mode = 'dark' }) {
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#7A7E8A' : '#9DA0AD';
  const rule = paper ? '#DCD6C7' : '#2A2F3C';
  return (
    <div style={{ background: bg, color: ink, padding: 48, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%' }}>
      <div style={{ display: 'grid', gridTemplateColumns: '180px 1fr', gap: 24, paddingBottom: 16, borderBottom: `1px solid ${rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, paddingTop: 6 }}>TYPOGRAPHY</div>
        <div style={{ fontSize: 13, color: inkSoft, fontStyle: 'italic' }}>Source Serif 4 (Tiempos stand-in) · Inter Tight (Söhne stand-in) · JetBrains Mono</div>
      </div>

      <div style={{ paddingTop: 32, paddingBottom: 32, borderBottom: `1px solid ${rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 16 }}>DISPLAY · 96/300</div>
        <div style={{ fontSize: 96, fontWeight: 300, lineHeight: 1.02, letterSpacing: '-0.02em' }}>Sunlight is the<br/>best disinfectant.</div>
      </div>

      <div style={{ paddingTop: 24, paddingBottom: 32, borderBottom: `1px solid ${rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 16 }}>HEADLINE · 44/400</div>
        <div style={{ fontSize: 44, fontWeight: 400, lineHeight: 1.1, letterSpacing: '-0.01em', maxWidth: 880 }}>Every claim has a chain. Every photograph has a fingerprint. Every edit has a witness.</div>
      </div>

      <div style={{ paddingTop: 24, paddingBottom: 32, borderBottom: `1px solid ${rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 16 }}>BODY · 17/400 · 17/italic</div>
        <div style={{ fontSize: 17, fontWeight: 400, lineHeight: 1.55, maxWidth: 640 }}>
          Daylight is a journalism platform that makes evidence verifiable. Every article carries a cryptographic chain of custody — from the moment a photo is captured, through every edit, to every cited source. Readers see a <em style={{ color: paper ? '#C77A28' : '#F4B860' }}>Daylight Score</em> reflecting how thoroughly an article's evidence holds together.
        </div>
      </div>

      <div style={{ paddingTop: 24, display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 48 }}>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 12 }}>UI · INTER TIGHT 13/500</div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 13, fontWeight: 500, letterSpacing: '0.04em' }}>READ ARTICLE  ·  METHODOLOGY  ·  SUBMIT TIP  ·  SUPPORT</div>
        </div>
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 12 }}>MONO · JETBRAINS 13/400</div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 13, color: inkSoft }}>sha256:9f2a..c41e · captured 2026-04-12T08:14Z</div>
        </div>
      </div>
    </div>
  );
}

// ---------- Color tokens ----------
function ColorTokens({ mode = 'dark' }) {
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#7A7E8A' : '#9DA0AD';
  const rule = paper ? '#DCD6C7' : '#2A2F3C';

  const swatches = [
    { name: 'amber-pale',   hex: '#FFE9B3', label: 'highlights' },
    { name: 'amber-bright', hex: '#F4B860', label: 'canonical' },
    { name: 'amber',        hex: '#E89A3C', label: 'core' },
    { name: 'amber-deep',   hex: '#C77A28', label: 'shadow' },
    { name: 'amber-ember',  hex: '#8A4A14', label: 'deepest dim' },
    { name: 'bg-deep',      hex: '#0A0E1A', label: 'predawn' },
    { name: 'bg-warm',      hex: '#14151F', label: 'warmer' },
    { name: 'bg-haze',      hex: '#2D2419', label: 'horizon haze' },
    { name: 'paper',        hex: '#FAF7F0', label: 'warm off-white' },
    { name: 'ink-deep',     hex: '#0F1623', label: 'on paper' },
    { name: 'ink-cream',    hex: '#E8E4D9', label: 'on dark' },
    { name: 'ink-muted',    hex: '#9DA0AD', label: 'secondary' },
  ];

  return (
    <div style={{ background: bg, color: ink, padding: 48, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%' }}>
      <div style={{ display: 'grid', gridTemplateColumns: '180px 1fr', gap: 24, paddingBottom: 16, borderBottom: `1px solid ${rule}` }}>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, paddingTop: 6 }}>COLOR</div>
        <div style={{ fontSize: 13, color: inkSoft, fontStyle: 'italic' }}>Warm amber on deep navy. Never red, yellow, or green as signal.</div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 16, paddingTop: 32 }}>
        {swatches.map(s => (
          <div key={s.name} style={{ display: 'flex', flexDirection: 'column' }}>
            <div style={{ height: 88, background: s.hex, border: paper && s.hex.startsWith('#FA') ? `1px solid ${rule}` : 'none' }} />
            <div style={{ display: 'flex', justifyContent: 'space-between', paddingTop: 10, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.08em' }}>
              <span style={{ color: ink }}>{s.name}</span>
              <span style={{ color: inkSoft }}>{s.label}</span>
            </div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: inkSoft, paddingTop: 4 }}>{s.hex}</div>
          </div>
        ))}
      </div>

      <div style={{ marginTop: 40, paddingTop: 24, borderTop: `1px solid ${rule}`, display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 24, fontFamily: "'Inter Tight', sans-serif", fontSize: 12 }}>
        <div>
          <div style={{ fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 8 }}>CONTRAST</div>
          <div style={{ color: ink }}>cream on deep · 14.2:1 AAA</div>
          <div style={{ color: inkSoft }}>amber-bright on deep · 9.8:1 AAA</div>
          <div style={{ color: inkSoft }}>amber-deep on paper · 5.1:1 AA</div>
        </div>
        <div>
          <div style={{ fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 8 }}>USAGE</div>
          <div style={{ color: ink }}>amber-bright — primary accent</div>
          <div style={{ color: inkSoft }}>amber-pale — sun core, cite hover</div>
          <div style={{ color: inkSoft }}>haze — atmospheric only</div>
        </div>
        <div>
          <div style={{ fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 8 }}>DO NOT</div>
          <div style={{ color: inkSoft }}>· red / yellow / green as signal</div>
          <div style={{ color: inkSoft }}>· pure #000 or #FFF</div>
          <div style={{ color: inkSoft }}>· crypto blues, web3 purples</div>
        </div>
      </div>
    </div>
  );
}

// ---------- Article page ----------
function ArticlePage({ mode = 'dark' }) {
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const bgElev = paper ? '#F2EDE0' : '#14151F';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#4A4F5C' : '#9DA0AD';
  const inkFaint = paper ? '#7A7E8A' : '#6B6E7A';
  const rule = paper ? '#DCD6C7' : '#2A2F3C';
  const amber = paper ? '#C77A28' : '#F4B860';

  return (
    <div style={{ background: bg, color: ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      {/* Masthead */}
      <div style={{ borderBottom: `1px solid ${rule}`, padding: '20px 56px', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22, letterSpacing: '0.005em' }}>daylight</div>
        <div style={{ display: 'flex', gap: 28, fontFamily: "'Inter Tight', sans-serif", fontSize: 12, letterSpacing: '0.14em', color: inkSoft }}>
          <span>FEED</span><span>METHODOLOGY</span><span>SUBMIT</span><span>SUPPORT</span>
        </div>
      </div>

      <div style={{ padding: '48px 56px 0', display: 'grid', gridTemplateColumns: '1fr 320px', gap: 56, maxWidth: 1240, margin: '0 auto' }}>
        {/* Article body */}
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.18em', color: amber, marginBottom: 16 }}>INVESTIGATION · ENVIRONMENT</div>
          <h1 style={{ fontSize: 56, fontWeight: 400, lineHeight: 1.05, letterSpacing: '-0.015em', margin: '0 0 24px', maxWidth: 700 }}>
            The river that disappeared from the maps
          </h1>
          <p style={{ fontSize: 21, lineHeight: 1.45, color: inkSoft, fontStyle: 'italic', maxWidth: 640, margin: '0 0 32px' }}>
            For three years, a tributary of the Brahmaputra moved 1.4 kilometers north. Government surveys did not record the change. We found the photographs that did.
          </p>

          {/* Byline + attestation */}
          <div style={{ display: 'flex', gap: 16, alignItems: 'center', paddingTop: 24, borderTop: `1px solid ${rule}`, paddingBottom: 24 }}>
            <div style={{ width: 44, height: 44, borderRadius: '50%', background: bgElev, border: `1px solid ${rule}` }} />
            <div style={{ flex: 1 }}>
              <div style={{ fontSize: 15, fontWeight: 500 }}>Anika Sharma</div>
              <div style={{ fontSize: 12, color: inkFaint, fontFamily: "'Inter Tight', sans-serif", letterSpacing: '0.04em' }}>Reporter · Verified ▪ Press credential ▪ Outlet endorsed</div>
            </div>
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: inkFaint, textAlign: 'right' }}>
              <div>2026-04-22 · 18 min</div>
              <div>3 corrections, all visible</div>
            </div>
          </div>

          {/* Score panel — embedded ScoreA at article scale */}
          <div style={{ background: bgElev, border: `1px solid ${rule}`, padding: '24px 32px 16px', marginBottom: 32 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', paddingBottom: 8 }}>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft }}>DAYLIGHT SCORE · ARTICLE</div>
              <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.04em', color: amber }}>view methodology →</div>
            </div>
            <ScoreA values={[8, 9, 7, 8, 9]} size={520} mode={mode} showLabels={true} showNumber={true} numberStyle="serif" animate={false} idSuffix="art" />
          </div>

          {/* Body text */}
          <div style={{ fontSize: 18, lineHeight: 1.65, maxWidth: 640 }}>
            <p style={{ margin: '0 0 18px' }}>The first photograph arrived on a Tuesday in November. It was taken from the deck of a fishing boat by a woman named Bhadra, who had been making the same crossing for twenty-six years and could no longer find the channel. The image was unremarkable: a stretch of brown water, a low bank, a sky going to dusk. What made it useful was the timestamp baked into its capture signature, and the GPS coordinates that placed it nine hundred meters from where her grandfather had marked the bank with a stone in 1971.</p>
            <p style={{ margin: '0 0 18px' }}>Over the next eight months, <a href="#" style={{ color: amber, textDecoration: 'underline', textDecorationColor: amber, textUnderlineOffset: 3 }}>forty-one boatmen</a> sent us images from the same stretch of river. Each photograph was signed at the moment of capture by a small camera utility one of them had taught the others to install. Each was timestamped against a public ledger. Each placed the new bank slightly further north than the last…</p>
          </div>
        </div>

        {/* Sidebar: pillar breakdown */}
        <aside style={{ paddingTop: 0 }}>
          <div style={{ position: 'sticky', top: 24 }}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 16, paddingBottom: 12, borderBottom: `1px solid ${rule}` }}>EVIDENCE BREAKDOWN</div>
            {[
              { label: 'CAPTURE',   v: 16, note: '41 of 41 images signed at capture' },
              { label: 'STORAGE',   v: 18, note: 'Pinned to 7 archive nodes' },
              { label: 'IDENTITY',  v: 14, note: 'Reporter + 2 sources verified' },
              { label: 'EDITS',     v: 16, note: '3 corrections, all attributed' },
              { label: 'CITATIONS', v: 18, note: '47 primary, 12 cross-checked' },
            ].map((p, i) => (
              <div key={i} style={{ paddingBottom: 14, marginBottom: 14, borderBottom: `1px solid ${rule}` }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: "'Inter Tight', sans-serif", fontSize: 12, letterSpacing: '0.14em', color: inkSoft, marginBottom: 6 }}>
                  <span>{p.label}</span>
                  <span style={{ fontFamily: "'JetBrains Mono', monospace", letterSpacing: 0, color: ink }}>{p.v}/20</span>
                </div>
                <div style={{ height: 2, background: rule, marginBottom: 8 }}>
                  <div style={{ height: 2, width: `${(p.v / 20) * 100}%`, background: amber }} />
                </div>
                <div style={{ fontSize: 13, color: inkSoft, lineHeight: 1.45 }}>{p.note}</div>
              </div>
            ))}
            <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: inkFaint, paddingTop: 4 }}>
              article hash<br/>9f2a · 7c81 · 4d10 · c41e
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}

// ---------- Reporter profile + attestation stack ----------
function ReporterProfile({ mode = 'dark' }) {
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const bgElev = paper ? '#F2EDE0' : '#14151F';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#4A4F5C' : '#9DA0AD';
  const inkFaint = paper ? '#7A7E8A' : '#6B6E7A';
  const rule = paper ? '#DCD6C7' : '#2A2F3C';
  const amber = paper ? '#C77A28' : '#F4B860';

  const attestations = [
    { layer: '01', label: 'DOMAIN VERIFIED',      detail: 'anika.daylight.press · DNS-attested 2025-09-12', strength: 1.0 },
    { layer: '02', label: 'CROSS-PLATFORM LINKED',detail: 'Mastodon · GitHub · ORCID · 4 platforms', strength: 0.9 },
    { layer: '03', label: 'PRESS CREDENTIAL',     detail: 'IFJ membership #4471 · valid through 2027', strength: 0.85 },
    { layer: '04', label: 'OUTLET ENDORSED',      detail: 'The Hindu · Reuters India (former staff)', strength: 0.7 },
    { layer: '05', label: 'PEER ENDORSEMENTS',    detail: '12 verified reporters · 3 editors', strength: 0.6 },
  ];

  return (
    <div style={{ background: bg, color: ink, fontFamily: "'Source Serif 4', serif", width: '100%', height: '100%', overflow: 'hidden' }}>
      {/* Masthead */}
      <div style={{ borderBottom: `1px solid ${rule}`, padding: '20px 48px', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <div style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22 }}>daylight</div>
        <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft }}>REPORTER PROFILE</div>
      </div>

      <div style={{ padding: '56px 48px', display: 'grid', gridTemplateColumns: '320px 1fr', gap: 56 }}>
        {/* Identity column */}
        <div>
          <div style={{ width: 200, height: 200, background: bgElev, border: `1px solid ${rule}`, marginBottom: 24 }}>
            <div style={{ width: '100%', height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center', fontFamily: "'JetBrains Mono', monospace", fontSize: 10, color: inkFaint, letterSpacing: '0.1em' }}>
              [ portrait ]
            </div>
          </div>
          <div style={{ fontSize: 32, fontWeight: 400, letterSpacing: '-0.01em', lineHeight: 1.1 }}>Anika Sharma</div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 13, color: inkSoft, marginTop: 6 }}>Investigative reporter · Guwahati, Assam</div>
          <div style={{ fontSize: 14, color: inkSoft, fontStyle: 'italic', lineHeight: 1.5, marginTop: 16, paddingTop: 16, borderTop: `1px solid ${rule}` }}>
            Environment, infrastructure, and the slow disappearance of physical landscapes from the public record.
          </div>
          <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: inkFaint, marginTop: 24 }}>
            41 articles · joined 2025-08<br/>median score · 87
          </div>
        </div>

        {/* Attestation stack */}
        <div>
          <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 11, letterSpacing: '0.16em', color: inkSoft, marginBottom: 4 }}>IDENTITY ATTESTATION STACK</div>
          <div style={{ fontSize: 13, color: inkSoft, fontStyle: 'italic', marginBottom: 32 }}>Five independent layers. Each strengthens the next; none alone is sufficient.</div>

          {attestations.map((a, i) => (
            <div key={i} style={{
              display: 'grid',
              gridTemplateColumns: '48px 1fr 200px',
              gap: 24,
              alignItems: 'baseline',
              padding: '20px 0',
              borderTop: `1px solid ${rule}`,
            }}>
              <div style={{ fontFamily: "'JetBrains Mono', monospace", fontSize: 12, color: inkFaint }}>{a.layer}</div>
              <div>
                <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 13, fontWeight: 500, letterSpacing: '0.1em', color: ink, marginBottom: 4 }}>{a.label}</div>
                <div style={{ fontSize: 14, color: inkSoft }}>{a.detail}</div>
              </div>
              {/* strength bar — five horizontal strokes whose opacity reflects strength */}
              <div style={{ display: 'flex', alignItems: 'center', gap: 4, justifyContent: 'flex-end' }}>
                {[0,1,2,3,4].map(k => {
                  const filled = (k + 1) / 5 <= a.strength + 0.05;
                  return (
                    <div key={k} style={{
                      width: 24, height: 4,
                      background: filled ? amber : rule,
                      opacity: filled ? 0.4 + 0.6 * a.strength : 1,
                    }} />
                  );
                })}
              </div>
            </div>
          ))}
          <div style={{ borderTop: `1px solid ${rule}`, paddingTop: 24, marginTop: 8, fontFamily: "'JetBrains Mono', monospace", fontSize: 11, color: inkFaint }}>
            stack hash · 7c81·9f2a·c41e·4d10 · last updated 2026-04-18
          </div>
        </div>
      </div>
    </div>
  );
}

window.WordmarkA = WordmarkA;
window.WordmarkB = WordmarkB;
window.WordmarkC = WordmarkC;
window.MarkGlyph = MarkGlyph;
window.TypeSpecimen = TypeSpecimen;
window.ColorTokens = ColorTokens;
window.ArticlePage = ArticlePage;
window.ReporterProfile = ReporterProfile;
