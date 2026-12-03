// daylight-score.jsx — three interpretations, six scales each.
// Encoding for weak pillars: beam exists but barely clears horizon haze.
//   strength 0.0 → beam top sits at horizon, opacity ≈ 0.08
//   strength 1.0 → beam top reaches near top of canvas, opacity ≈ 0.95
// Colors never traffic-light. Always amber family on dark, deep-amber on paper.

const PILLARS = [
  { id: 'capture',   label: 'CAPTURE',   long: 'Capture provenance' },
  { id: 'storage',   label: 'STORAGE',   long: 'Storage integrity' },
  { id: 'identity',  label: 'IDENTITY',  long: 'Identity verification' },
  { id: 'edits',     label: 'EDITS',     long: 'Edit integrity' },
  { id: 'citations', label: 'CITATIONS', long: 'Citation density' },
];

// Five canonical angles — fan from -32° to +32° (brief default)
const ANGLES = [-32, -16, 0, 16, 32];

// ---------- Interpretation A — Sunrise (canonical, refined) ----------
// Hard horizon line dissolved into atmospheric haze. Sun sits ON the horizon.
// Beams = parallel-sided, very slight outward taper, soft inner edge.
function ScoreA({ values, size = 600, mode = 'dark', showLabels = true, showNumber = true, numberStyle = 'serif', animate = true, idSuffix = '' }) {
  const W = size;
  const H = size * 0.55;
  const cx = W / 2;
  const horizonY = H * 0.78;          // horizon ~78% down — sun sits on it
  const sunR = H * 0.085;
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2); // 0–100
  const aggNorm = aggregate / 100;

  const paper = mode === 'light';
  const bg     = paper ? '#FAF7F0' : '#0A0E1A';
  const haze   = paper ? '#E8C68A' : '#2D2419';
  const sky    = paper ? '#FAF7F0' : '#0A0E1A';
  const sunCore = paper ? '#E89A3C' : '#FFE9B3';
  const sunMid  = paper ? '#F4B860' : '#F4B860';
  const beam    = paper ? '#C77A28' : '#F4B860';
  const horiz   = paper ? '#9C7038' : '#3A2E1C';
  const ink     = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#7A7E8A' : '#6B6E7A';

  const uid = `${idSuffix || Math.random().toString(36).slice(2, 7)}`;

  // beam dimensions
  const beamMaxLen = horizonY - H * 0.08;        // reaches ~8% from top
  const beamW      = Math.max(2, W * 0.012);

  return (
    <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} style={{ display: 'block', maxWidth: '100%', height: 'auto' }}>
      <defs>
        {/* Sky vertical gradient — subtle dawn */}
        <linearGradient id={`sky-${uid}`} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0%"  stopColor={sky} />
          <stop offset="60%" stopColor={sky} />
          <stop offset="100%" stopColor={paper ? '#F2E4C0' : '#1A1B26'} />
        </linearGradient>

        {/* Horizon haze — soft amber band */}
        <linearGradient id={`haze-${uid}`} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0%"   stopColor={haze} stopOpacity="0" />
          <stop offset="50%"  stopColor={haze} stopOpacity={paper ? 0.35 : 0.55} />
          <stop offset="100%" stopColor={haze} stopOpacity="0" />
        </linearGradient>

        {/* Sun radial — brighter inner, soft corona */}
        <radialGradient id={`sun-${uid}`} cx="50%" cy="50%" r="50%">
          <stop offset="0%"  stopColor={sunCore} stopOpacity={0.4 + 0.6 * aggNorm} />
          <stop offset="35%" stopColor={sunMid}  stopOpacity={0.3 + 0.5 * aggNorm} />
          <stop offset="100%" stopColor={sunMid} stopOpacity="0" />
        </radialGradient>

        {/* Sun corona — extra glow */}
        <radialGradient id={`corona-${uid}`} cx="50%" cy="50%" r="50%">
          <stop offset="0%"   stopColor={sunMid} stopOpacity={0.25 * aggNorm} />
          <stop offset="100%" stopColor={sunMid} stopOpacity="0" />
        </radialGradient>

        {/* Beam gradient — fade to transparent at top, full at base */}
        <linearGradient id={`beam-${uid}`} x1="0" x2="0" y1="1" y2="0">
          <stop offset="0%"  stopColor={beam} stopOpacity="0.85" />
          <stop offset="60%" stopColor={beam} stopOpacity="0.45" />
          <stop offset="100%" stopColor={beam} stopOpacity="0" />
        </linearGradient>

        {/* Grain */}
        <filter id={`grain-${uid}`}>
          <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="3" />
          <feColorMatrix values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 0.04 0" />
          <feComposite in2="SourceGraphic" operator="in" />
        </filter>

        <clipPath id={`clip-${uid}`}>
          <rect x="0" y="0" width={W} height={H} />
        </clipPath>
      </defs>

      <rect x="0" y="0" width={W} height={H} fill={`url(#sky-${uid})`} />

      <g clipPath={`url(#clip-${uid})`}>
        {/* Beams — drawn under the sun */}
        {ANGLES.map((deg, i) => {
          const v = values[i] / 10;
          const len = beamMaxLen * (0.06 + 0.94 * v); // base nub + scaled
          const opacity = 0.08 + 0.87 * v;
          const x = cx;
          const y = horizonY;
          return (
            <g key={i} transform={`rotate(${deg} ${x} ${y})`}>
              <rect
                x={x - beamW / 2}
                y={y - len}
                width={beamW}
                height={len}
                fill={`url(#beam-${uid})`}
                opacity={opacity}
                style={animate ? {
                  transformOrigin: `${x}px ${y}px`,
                  animation: `dl-rise 900ms ${120 + i * 80}ms cubic-bezier(.2,.7,.2,1) both`,
                } : null}
              />
            </g>
          );
        })}

        {/* Horizon haze band */}
        <rect x="0" y={horizonY - H * 0.18} width={W} height={H * 0.36} fill={`url(#haze-${uid})`} />

        {/* Corona */}
        <circle cx={cx} cy={horizonY} r={sunR * 4.5} fill={`url(#corona-${uid})`} />
        {/* Sun */}
        <circle cx={cx} cy={horizonY} r={sunR * 2.8} fill={`url(#sun-${uid})`} />
        <circle cx={cx} cy={horizonY} r={sunR * (0.8 + 0.4 * aggNorm)} fill={sunCore} opacity={0.55 + 0.45 * aggNorm} />

        {/* Horizon line — hairline, broken by sun */}
        <line x1="0" y1={horizonY} x2={cx - sunR * 1.2} y2={horizonY} stroke={horiz} strokeWidth="1" />
        <line x1={cx + sunR * 1.2} y1={horizonY} x2={W} y2={horizonY} stroke={horiz} strokeWidth="1" />

        {/* Grain overlay */}
        <rect x="0" y="0" width={W} height={H} filter={`url(#grain-${uid})`} opacity="0.6" />
      </g>

      {/* Pillar labels */}
      {showLabels && size >= 360 && ANGLES.map((deg, i) => {
        const v = values[i] / 10;
        const len = beamMaxLen * (0.06 + 0.94 * v) + 18;
        const rad = (deg - 90) * Math.PI / 180;
        const lx = cx + Math.cos(rad) * len;
        const ly = horizonY + Math.sin(rad) * len;
        return (
          <text key={i} x={lx} y={ly}
            textAnchor="middle"
            fontFamily="'Inter Tight', sans-serif"
            fontSize={size * 0.018}
            letterSpacing="0.12em"
            fill={inkSoft}
            opacity={0.45 + 0.55 * v}>
            {PILLARS[i].label}
          </text>
        );
      })}

      {/* Number */}
      {showNumber && (
        <g>
          {numberStyle === 'serif' && (
            <text x={cx} y={horizonY + H * 0.16}
              textAnchor="middle"
              fontFamily="'Source Serif 4', serif"
              fontWeight="300"
              fontSize={size * 0.072}
              fill={ink}
              letterSpacing="-0.02em">
              {aggregate}
            </text>
          )}
          {numberStyle === 'mono' && (
            <text x={cx} y={horizonY + H * 0.13}
              textAnchor="middle"
              fontFamily="'JetBrains Mono', monospace"
              fontSize={size * 0.028}
              fill={inkSoft}
              letterSpacing="0.08em">
              {`${aggregate.toString().padStart(3, '0')} / 100`}
            </text>
          )}
          {numberStyle === 'huge' && (
            <text x={cx} y={horizonY + H * 0.20}
              textAnchor="middle"
              fontFamily="'Source Serif 4', serif"
              fontWeight="200"
              fontSize={size * 0.14}
              fill={ink}
              letterSpacing="-0.03em">
              {aggregate}
            </text>
          )}
        </g>
      )}
    </svg>
  );
}

// ---------- Interpretation B — Strata (linear, more austere) ----------
// Five stacked horizontal strata; each stratum = one pillar. Bar fills
// from the left; height variation creates the "horizon" silhouette.
// Reuters/Bloomberg-coded; information-dense.
function ScoreB({ values, size = 600, mode = 'dark', showLabels = true, showNumber = true, numberStyle = 'serif', animate = true, idSuffix = '' }) {
  const W = size;
  const H = size * 0.55;
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#7A7E8A' : '#9DA0AD';
  const inkFaint = paper ? '#B8B2A0' : '#3A3F4E';
  const beam = paper ? '#C77A28' : '#F4B860';
  const beamDim = paper ? '#E8C68A' : '#3A2E1C';

  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  const uid = `b-${idSuffix || Math.random().toString(36).slice(2, 7)}`;

  const padX = size * 0.06;
  const padY = size * 0.06;
  const numW = size * 0.18;          // number column on right
  const trackX0 = padX + size * 0.14; // labels column 14% wide
  const trackX1 = W - padX - numW - size * 0.02;
  const trackW = trackX1 - trackX0;
  const rowH = (H - padY * 2) / 5.5;

  return (
    <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} style={{ display: 'block', maxWidth: '100%', height: 'auto' }}>
      <rect x="0" y="0" width={W} height={H} fill={bg} />

      {/* Top hairline + meta */}
      <line x1={padX} y1={padY * 0.7} x2={W - padX} y2={padY * 0.7} stroke={inkFaint} strokeWidth="0.5" />

      {ANGLES.map((_, i) => {
        const v = values[i] / 10;
        const y = padY + i * rowH + rowH * 0.5;
        const fillW = Math.max(size * 0.005, trackW * v);
        return (
          <g key={i}>
            {/* Label */}
            {showLabels && (
              <text x={padX} y={y + 4}
                fontFamily="'Inter Tight', sans-serif"
                fontSize={size * 0.019}
                fontWeight="500"
                letterSpacing="0.14em"
                fill={inkSoft}>
                {PILLARS[i].label}
              </text>
            )}
            {/* Track (faint underlay) */}
            <line x1={trackX0} y1={y} x2={trackX1} y2={y} stroke={inkFaint} strokeWidth="0.5" />
            {/* Filled */}
            <line x1={trackX0} y1={y} x2={trackX0 + fillW} y2={y}
              stroke={beam} strokeWidth={size * 0.012}
              opacity={0.25 + 0.75 * v}
              style={animate ? {
                strokeDasharray: trackW,
                strokeDashoffset: trackW - fillW,
                animation: `dl-fill 800ms ${100 + i * 70}ms cubic-bezier(.4,0,.2,1) both`,
              } : null}
            />
            {/* Tick at end */}
            <circle cx={trackX0 + fillW} cy={y} r={size * 0.008} fill={beam} opacity={0.4 + 0.6 * v} />
            {/* Per-pillar value */}
            <text x={trackX1 + size * 0.012} y={y + 4}
              fontFamily="'JetBrains Mono', monospace"
              fontSize={size * 0.018}
              fill={inkSoft}>
              {(values[i] * 2).toString().padStart(2, '0')}
            </text>
          </g>
        );
      })}

      {/* Aggregate column */}
      {showNumber && (
        <g>
          <line x1={W - padX - numW + size * 0.02} y1={padY} x2={W - padX - numW + size * 0.02} y2={H - padY} stroke={inkFaint} strokeWidth="0.5" />
          {numberStyle === 'serif' && (
            <text x={W - padX} y={padY + size * 0.14}
              textAnchor="end"
              fontFamily="'Source Serif 4', serif"
              fontWeight="300"
              fontSize={size * 0.16}
              letterSpacing="-0.04em"
              fill={ink}>
              {aggregate}
            </text>
          )}
          {numberStyle === 'mono' && (
            <text x={W - padX} y={padY + size * 0.07}
              textAnchor="end"
              fontFamily="'JetBrains Mono', monospace"
              fontSize={size * 0.04}
              fill={ink}>
              {aggregate.toString().padStart(3, '0')}
            </text>
          )}
          {numberStyle === 'huge' && (
            <text x={W - padX} y={padY + size * 0.22}
              textAnchor="end"
              fontFamily="'Source Serif 4', serif"
              fontWeight="200"
              fontSize={size * 0.24}
              letterSpacing="-0.05em"
              fill={ink}>
              {aggregate}
            </text>
          )}
          <text x={W - padX} y={H - padY * 0.5}
            textAnchor="end"
            fontFamily="'Inter Tight', sans-serif"
            fontSize={size * 0.018}
            letterSpacing="0.16em"
            fill={inkSoft}>
            DAYLIGHT · 100
          </text>
        </g>
      )}
    </svg>
  );
}

// ---------- Interpretation C — Aperture (concentric arcs) ----------
// Five concentric arcs on the horizon, each ¼ circle. Inner-most = capture,
// outer-most = citations. Filled portion of each arc = pillar strength.
// More architectural, suggests revealing layers.
function ScoreC({ values, size = 600, mode = 'dark', showLabels = true, showNumber = true, numberStyle = 'serif', animate = true, idSuffix = '' }) {
  const W = size;
  const H = size * 0.55;
  const paper = mode === 'light';
  const bg = paper ? '#FAF7F0' : '#0A0E1A';
  const haze = paper ? '#E8C68A' : '#2D2419';
  const ink = paper ? '#0F1623' : '#E8E4D9';
  const inkSoft = paper ? '#7A7E8A' : '#9DA0AD';
  const inkFaint = paper ? '#B8B2A0' : '#3A3F4E';
  const beam = paper ? '#C77A28' : '#F4B860';
  const beamPale = paper ? '#FFE9B3' : '#FFE9B3';

  const cx = W / 2;
  const horizonY = H * 0.92;
  const aggregate = Math.round(values.reduce((a, b) => a + b, 0) * 2);
  const aggNorm = aggregate / 100;
  const uid = `c-${idSuffix || Math.random().toString(36).slice(2, 7)}`;

  // Five concentric arcs, evenly spaced.
  const rMin = H * 0.18;
  const rMax = H * 0.82;
  const radii = [0, 1, 2, 3, 4].map(i => rMin + (rMax - rMin) * (i / 4));

  // Each arc spans 180° (horizon → horizon, going up). Filled portion centers
  // on top (90°) and grows symmetrically.
  function arcPath(r, fillFrac) {
    // centered at top: from (90 - 90*v) to (90 + 90*v) measured from horizon
    const halfSpan = 90 * fillFrac; // degrees from top
    const a1 = (180 - 90 - halfSpan) * Math.PI / 180;
    const a2 = (180 - 90 + halfSpan) * Math.PI / 180;
    const x1 = cx + Math.cos(a1) * r;
    const y1 = horizonY - Math.sin(a1) * r;
    const x2 = cx + Math.cos(a2) * r;
    const y2 = horizonY - Math.sin(a2) * r;
    const large = halfSpan > 90 ? 1 : 0;
    return `M ${x1} ${y1} A ${r} ${r} 0 ${large} 1 ${x2} ${y2}`;
  }
  function fullArc(r) {
    const x1 = cx - r;
    const y1 = horizonY;
    const x2 = cx + r;
    const y2 = horizonY;
    return `M ${x1} ${y1} A ${r} ${r} 0 0 1 ${x2} ${y2}`;
  }

  return (
    <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} style={{ display: 'block', maxWidth: '100%', height: 'auto' }}>
      <defs>
        <linearGradient id={`hazec-${uid}`} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0%"   stopColor={haze} stopOpacity="0" />
          <stop offset="100%" stopColor={haze} stopOpacity={paper ? 0.4 : 0.65} />
        </linearGradient>
      </defs>
      <rect x="0" y="0" width={W} height={H} fill={bg} />

      {/* Atmospheric haze rising from horizon */}
      <rect x="0" y={horizonY - H * 0.5} width={W} height={H * 0.5} fill={`url(#hazec-${uid})`} />

      {/* Concentric arc tracks (faint) */}
      {radii.map((r, i) => (
        <path key={`t${i}`} d={fullArc(r)} fill="none" stroke={inkFaint} strokeWidth="0.6" />
      ))}

      {/* Filled arcs */}
      {radii.map((r, i) => {
        const v = values[i] / 10;
        const opacity = 0.18 + 0.82 * v;
        return (
          <path key={`f${i}`} d={arcPath(r, Math.max(0.04, v))}
            fill="none" stroke={beam}
            strokeWidth={size * 0.011}
            strokeLinecap="butt"
            opacity={opacity}
            style={animate ? {
              animation: `dl-fade 700ms ${120 + i * 70}ms cubic-bezier(.2,.7,.2,1) both`,
            } : null}
          />
        );
      })}

      {/* Horizon line */}
      <line x1="0" y1={horizonY} x2={W} y2={horizonY} stroke={paper ? '#9C7038' : '#3A2E1C'} strokeWidth="1" />

      {/* Center sun glow */}
      <circle cx={cx} cy={horizonY} r={H * 0.06 * (0.6 + 0.6 * aggNorm)} fill={beamPale} opacity={0.3 + 0.6 * aggNorm} />
      <circle cx={cx} cy={horizonY} r={H * 0.025} fill={beamPale} opacity={0.7 + 0.3 * aggNorm} />

      {/* Outer pillar labels */}
      {showLabels && size >= 360 && radii.map((r, i) => {
        const x = cx + r + size * 0.012;
        const y = horizonY - 2;
        return (
          <text key={`l${i}`} x={x} y={y}
            fontFamily="'Inter Tight', sans-serif"
            fontSize={size * 0.016}
            letterSpacing="0.14em"
            fill={inkSoft}
            opacity={0.5 + 0.5 * (values[i] / 10)}>
            {PILLARS[i].label}
          </text>
        );
      })}

      {/* Number */}
      {showNumber && (
        <g>
          {numberStyle === 'serif' && (
            <text x={cx} y={horizonY - H * 0.04}
              textAnchor="middle"
              fontFamily="'Source Serif 4', serif"
              fontWeight="300"
              fontSize={size * 0.085}
              fill={ink}>
              {aggregate}
            </text>
          )}
          {numberStyle === 'mono' && (
            <text x={cx} y={horizonY - H * 0.02}
              textAnchor="middle"
              fontFamily="'JetBrains Mono', monospace"
              fontSize={size * 0.03}
              fill={inkSoft}
              letterSpacing="0.1em">
              {`${aggregate} / 100`}
            </text>
          )}
          {numberStyle === 'huge' && (
            <text x={cx} y={horizonY - H * 0.06}
              textAnchor="middle"
              fontFamily="'Source Serif 4', serif"
              fontWeight="200"
              fontSize={size * 0.18}
              letterSpacing="-0.04em"
              fill={ink}>
              {aggregate}
            </text>
          )}
        </g>
      )}
    </svg>
  );
}

window.ScoreA = ScoreA;
window.ScoreB = ScoreB;
window.ScoreC = ScoreC;
window.PILLARS = PILLARS;
