// daylight-prototype.jsx — navigable site shell wiring existing page components.
// Hash routes: #/, #/article, #/methodology, #/reporter, #/outlet, #/feed,
//              #/source, #/source/onboarding, #/source/conversation,
//              #/inbox, #/desk, #/settings, #/attestation,
//              #/transparency, #/governance, #/receipts, #/network,
//              #/corrections, #/edit-history, #/evidence,
//              #/donate, #/tip, #/account.

const ROUTES = [
  { path: '/',                title: 'Home',                  comp: 'Homepage',           nav: 'FEED' },
  { path: '/article',         title: 'Article',               comp: 'ArticlePageStrata',  nav: 'FEED' },
  { path: '/feed',            title: 'Reader feed',           comp: 'ReaderFeed',         nav: 'FEED', mobile: true },
  { path: '/methodology',     title: 'Methodology',           comp: 'MethodologyPage',    nav: 'METHODOLOGY' },
  { path: '/reporter',        title: 'Reporter profile',      comp: 'ReporterProfile',    nav: 'FEED' },
  { path: '/outlet',          title: 'Outlet profile',        comp: 'OutletProfile',      nav: 'FEED' },
  { path: '/evidence',        title: 'Evidence inspector',    comp: 'EvidenceInspector',  nav: 'FEED' },
  { path: '/edit-history',    title: 'Edit history',          comp: 'EditHistory',        nav: 'FEED' },
  { path: '/corrections',     title: 'Corrections',           comp: 'CorrectionsInbox',   nav: 'FEED' },
  { path: '/source',                  title: 'Submit',                comp: 'SourceIntake',       nav: 'SUBMIT', mobile: true },
  { path: '/source/onboarding',       title: 'Source onboarding',     comp: 'SourceOnboarding',   nav: 'SUBMIT', mobile: true },
  { path: '/source/conversation',     title: 'Source conversation',   comp: 'SourceConversation', nav: 'SUBMIT', mobile: true },
  { path: '/inbox',           title: 'Reporter inbox',        comp: 'ReporterInbox',      nav: 'STAFF' },
  { path: '/desk',            title: 'Drafting desk',         comp: 'PublishingDesk',     nav: 'STAFF' },
  { path: '/settings',        title: 'Settings · keys',       comp: 'SettingsKeys',       nav: 'STAFF' },
  { path: '/attestation',     title: 'Identity attestation',  comp: 'AttestationFlow',    nav: 'STAFF' },
  { path: '/workflow',        title: 'Editorial workflow',    comp: 'EditorialWorkflow',  nav: 'STAFF' },
  { path: '/transparency',    title: 'Transparency log',      comp: 'TransparencyLog',    nav: 'TRANSPARENCY' },
  { path: '/governance',      title: 'Governance',            comp: 'GovernancePage',     nav: 'TRANSPARENCY' },
  { path: '/receipts',        title: 'Receipts',              comp: 'ReceiptsLedger',     nav: 'TRANSPARENCY' },
  { path: '/network',         title: 'Network',               comp: 'NetworkStats',       nav: 'TRANSPARENCY' },
  { path: '/donate',          title: 'Support',               comp: 'DonationPage',       nav: 'SUPPORT' },
  { path: '/tip',             title: 'Tip',                   comp: 'TippingFlow',        nav: 'SUPPORT', mobile: true },
  { path: '/account',         title: 'Account',               comp: 'ReaderAccount',      nav: 'FEED' },
];

const NAV_ITEMS = [
  { label: 'FEED',         to: '/' },
  { label: 'METHODOLOGY',  to: '/methodology' },
  { label: 'TRANSPARENCY', to: '/transparency' },
  { label: 'SUBMIT',       to: '/source' },
  { label: 'STAFF',        to: '/inbox' },
  { label: 'SUPPORT',      to: '/donate' },
];

function useHashRoute() {
  const get = () => {
    const h = window.location.hash || '#/';
    return h.replace(/^#/, '') || '/';
  };
  const [path, setPath] = React.useState(get());
  React.useEffect(() => {
    const onChange = () => {
      setPath(get());
      // scroll the page body to top on every route change
      requestAnimationFrame(() => {
        const sc = document.getElementById('proto-scroll');
        if (sc) sc.scrollTop = 0;
      });
    };
    window.addEventListener('hashchange', onChange);
    return () => window.removeEventListener('hashchange', onChange);
  }, []);
  return [path, (to) => { window.location.hash = '#' + to; }];
}

// ---------- Working masthead ----------
function NavMasthead({ mode, currentNav, navigate, path }) {
  const c = strataColors(mode);
  return (
    <div style={{
      borderBottom: `1px solid ${c.rule}`,
      padding: '20px 56px',
      display: 'flex',
      justifyContent: 'space-between',
      alignItems: 'center',
      background: c.bg,
      position: 'sticky',
      top: 0,
      zIndex: 50,
      backdropFilter: 'blur(6px)',
    }}>
      <a
        href="#/"
        onClick={(e) => { e.preventDefault(); navigate('/'); }}
        style={{ display: 'flex', alignItems: 'center', gap: 14, textDecoration: 'none', color: 'inherit', cursor: 'pointer' }}
      >
        <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 22, color: c.ink }}>daylight</span>
        <span style={{ width: 6, height: 6, borderRadius: '50%', background: c.amber }} />
      </a>
      <div style={{ display: 'flex', gap: 28, fontFamily: "'Inter Tight', sans-serif", fontSize: 11, fontWeight: 500, letterSpacing: '0.16em' }}>
        {NAV_ITEMS.map(item => {
          const active = item.label === currentNav;
          return (
            <a
              key={item.label}
              href={'#' + item.to}
              onClick={(e) => { e.preventDefault(); navigate(item.to); }}
              style={{
                color: active ? c.ink : c.inkSoft,
                textDecoration: 'none',
                cursor: 'pointer',
                position: 'relative',
                paddingBottom: 4,
                borderBottom: active ? `1px solid ${c.amber}` : '1px solid transparent',
              }}
            >{item.label}</a>
          );
        })}
      </div>
    </div>
  );
}

// ---------- Breadcrumb / quick-jump strip ----------
// Shown below the masthead on every interior page so the user always sees
// where they are AND can hop to related surfaces. We pick the related links
// per route — this is the prototype's "hyperlink" layer.
function ContextStrip({ mode, path, navigate }) {
  const c = strataColors(mode);
  const links = contextLinksFor(path);
  if (!links || links.length === 0) return null;
  return (
    <div style={{
      borderBottom: `1px solid ${c.ruleFnt}`,
      padding: '10px 56px',
      display: 'flex',
      gap: 18,
      alignItems: 'center',
      background: c.bg,
      fontFamily: "'Inter Tight', sans-serif",
      fontSize: 10,
      letterSpacing: '0.14em',
      color: c.inkSoft,
      flexWrap: 'wrap',
    }}>
      <span style={{ color: c.inkFaint }}>RELATED</span>
      {links.map((l, i) => (
        <a
          key={i}
          href={'#' + l.to}
          onClick={(e) => { e.preventDefault(); navigate(l.to); }}
          style={{ color: c.ink, textDecoration: 'none', cursor: 'pointer', borderBottom: `1px solid ${c.ruleFnt}`, paddingBottom: 1 }}
        >{l.label}</a>
      ))}
    </div>
  );
}

function contextLinksFor(path) {
  switch (path) {
    case '/':                  return [
      { to: '/article',         label: 'Read featured article' },
      { to: '/methodology',     label: 'How the score works' },
      { to: '/source',          label: 'Submit a tip' },
      { to: '/transparency',    label: 'Public transparency log' },
    ];
    case '/article':           return [
      { to: '/reporter',        label: 'Reporter profile' },
      { to: '/methodology',     label: 'Score methodology' },
      { to: '/evidence',        label: 'Evidence inspector' },
      { to: '/edit-history',    label: 'Edit history' },
      { to: '/corrections',     label: 'Corrections' },
    ];
    case '/feed':              return [
      { to: '/account',         label: 'Account & follows' },
      { to: '/article',         label: 'Open an article' },
    ];
    case '/methodology':       return [
      { to: '/article',         label: 'See it on an article' },
      { to: '/governance',      label: 'Who sets methodology' },
      { to: '/transparency',    label: 'Transparency log' },
    ];
    case '/reporter':          return [
      { to: '/article',         label: 'Recent article' },
      { to: '/outlet',          label: 'Their outlet' },
      { to: '/attestation',     label: 'How identity is verified' },
    ];
    case '/outlet':            return [
      { to: '/reporter',        label: 'Lead reporter' },
      { to: '/governance',      label: 'Governance' },
    ];
    case '/evidence':          return [
      { to: '/article',         label: 'Back to article' },
      { to: '/methodology',     label: 'Methodology' },
    ];
    case '/edit-history':      return [
      { to: '/article',         label: 'Back to article' },
      { to: '/corrections',     label: 'Corrections inbox' },
    ];
    case '/corrections':       return [
      { to: '/article',         label: 'See an article' },
      { to: '/methodology',     label: 'Methodology' },
    ];
    case '/source':            return [
      { to: '/source/onboarding', label: 'Threat model · what we can / can\u2019t' },
      { to: '/source/conversation', label: 'After your tip · the channel' },
    ];
    case '/source/onboarding': return [
      { to: '/source',          label: 'Back to intake' },
      { to: '/source/conversation', label: 'Continue \u2192 channel' },
    ];
    case '/source/conversation': return [
      { to: '/source',          label: 'Back to intake' },
      { to: '/source/onboarding', label: 'Threat model' },
    ];
    case '/inbox':             return [
      { to: '/desk',            label: 'Drafting desk' },
      { to: '/settings',        label: 'Keys & devices' },
      { to: '/attestation',     label: 'Identity attestation' },
      { to: '/workflow',        label: 'Editorial workflow' },
    ];
    case '/desk':              return [
      { to: '/inbox',           label: 'Inbox' },
      { to: '/workflow',        label: 'Workflow stages' },
      { to: '/settings',        label: 'Keys & devices' },
    ];
    case '/settings':          return [
      { to: '/inbox',           label: 'Inbox' },
      { to: '/attestation',     label: 'Re-attest identity' },
    ];
    case '/attestation':       return [
      { to: '/reporter',        label: 'Profile after attestation' },
      { to: '/settings',        label: 'Keys & devices' },
    ];
    case '/workflow':          return [
      { to: '/desk',            label: 'Drafting desk' },
      { to: '/article',         label: 'Published article' },
    ];
    case '/transparency':      return [
      { to: '/governance',      label: 'Governance' },
      { to: '/receipts',        label: 'Quarterly receipts' },
      { to: '/network',         label: 'Network statistics' },
    ];
    case '/governance':        return [
      { to: '/transparency',    label: 'Transparency log' },
      { to: '/receipts',        label: 'Receipts' },
      { to: '/methodology',     label: 'Methodology they set' },
    ];
    case '/receipts':          return [
      { to: '/transparency',    label: 'Transparency log' },
      { to: '/governance',      label: 'Governance' },
      { to: '/donate',          label: 'Support' },
    ];
    case '/network':           return [
      { to: '/transparency',    label: 'Transparency log' },
      { to: '/methodology',     label: 'Methodology' },
    ];
    case '/donate':            return [
      { to: '/tip',             label: 'Tip a reporter directly' },
      { to: '/receipts',        label: 'Where the money goes' },
      { to: '/governance',      label: 'Who decides' },
    ];
    case '/tip':               return [
      { to: '/donate',          label: 'Support Daylight overall' },
      { to: '/reporter',        label: 'The reporter' },
    ];
    case '/account':           return [
      { to: '/feed',            label: 'Your feed' },
      { to: '/methodology',     label: 'Score methodology' },
    ];
    default: return [];
  }
}

// ---------- Suppress in-component Mastheads while prototype is mounted ----------
// Each existing page component renders its own <Masthead>. The prototype shell
// has its own working masthead, so we set a flag the local Masthead in
// daylight-pages.jsx checks. (We can't override a closed-over function from
// outside its script.)
window.__suppressMasthead = true;

// ---------- Page wrapper ----------
function PageFrame({ mode, children, mobile, label }) {
  const c = strataColors(mode);
  if (mobile) {
    // Mobile-sized components render in a centered phone frame on the canvas
    // shell so they look right inside the desktop site.
    return (
      <div style={{
        background: c.paper ? '#E9E5DA' : '#06080F',
        minHeight: 'calc(100vh - 70px)',
        padding: '40px 20px 80px',
        display: 'flex', justifyContent: 'center', alignItems: 'flex-start',
      }}>
        <div style={{
          width: 400,
          minHeight: 760,
          background: c.bg,
          border: `1px solid ${c.rule}`,
          boxShadow: c.paper ? '0 30px 80px rgba(0,0,0,.12)' : '0 30px 80px rgba(0,0,0,.55)',
          overflow: 'hidden',
          display: 'flex', flexDirection: 'column',
        }}>
          <div style={{
            padding: '10px 16px',
            fontFamily: "'Inter Tight', sans-serif",
            fontSize: 9,
            letterSpacing: '0.18em',
            color: c.inkFaint,
            borderBottom: `1px solid ${c.ruleFnt}`,
            display: 'flex', justifyContent: 'space-between',
          }}>
            <span>{(label || 'MOBILE').toUpperCase()}</span>
            <span>{'x0x \u00b7 secure'}</span>
          </div>
          <div style={{ flex: 1, position: 'relative' }}>
            {children}
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="proto-page" style={{ background: c.bg, minHeight: 'calc(100vh - 70px)' }}>
      {children}
    </div>
  );
}

// ---------- Override outer overflow/height on existing components ----------
// Existing components use width:100% / height:100% / overflow:hidden because
// they were authored for fixed-size artboards. In the prototype they should
// flow with their content. We expose a stylesheet that targets `.proto-page
// > div > div` (the component's outer div) and unsets height/overflow.

// ---------- Lookup the component for a route ----------
function componentForPath(p) {
  const r = ROUTES.find(r => r.path === p);
  return r;
}

// Map component name to actual component reference (looked up at render time
// since they live on window).
function resolveComp(name) {
  return window[name];
}

// ---------- Entry-point shell ----------
function PrototypeApp() {
  const [tweaks, setTweak] = useTweaks(/*EDITMODE-BEGIN*/{
    "mode": "dark"
  }/*EDITMODE-END*/);
  const mode = tweaks.mode;
  const [path, navigate] = useHashRoute();

  const route = componentForPath(path) || ROUTES[0];
  const Comp = resolveComp(route.comp);
  const c = strataColors(mode);

  return (
    <div style={{
      minHeight: '100vh',
      background: c.bg,
      color: c.ink,
      fontFamily: "'Source Serif 4', serif",
    }}>
      <style>{`
        body { margin: 0; }
        a { color: inherit; }
        #proto-scroll { overflow-y: auto; height: 100vh; scroll-behavior: smooth; }
        /* Existing components were authored as fixed-size artboards. In the
           prototype shell they should flow with their content, not clip. */
        .proto-page > div > div { height: auto !important; min-height: 0 !important; overflow: visible !important; }
        .proto-page > div > div > div { overflow: visible !important; }
      `}</style>

      <div id="proto-scroll">
        <NavMasthead mode={mode} currentNav={route.nav} navigate={navigate} path={path} />
        <ContextStrip mode={mode} path={path} navigate={navigate} />

        <PageFrame mode={mode} mobile={route.mobile} label={route.title}>
          {Comp ? (
            <div style={{ position: 'relative' }}>
              <Comp mode={mode} />
            </div>
          ) : (
            <div style={{ padding: 80, textAlign: 'center', color: c.inkSoft }}>
              Component not found: {route.comp}
            </div>
          )}
        </PageFrame>

        <SiteFooter mode={mode} navigate={navigate} />
      </div>

      <ModeChip mode={mode} setTweak={setTweak} />
    </div>
  );
}

function ModeChip({ mode, setTweak }) {
  const c = strataColors(mode);
  return (
    <div style={{
      position: 'fixed', right: 24, bottom: 24, zIndex: 100,
      display: 'flex', gap: 0,
      border: `1px solid ${c.rule}`,
      background: c.bg,
      fontFamily: "'Inter Tight', sans-serif",
      fontSize: 10, letterSpacing: '0.16em',
    }}>
      {['light', 'dark'].map(m => (
        <button
          key={m}
          onClick={() => setTweak('mode', m)}
          style={{
            padding: '8px 14px',
            background: mode === m ? c.ink : 'transparent',
            color: mode === m ? c.bg : c.inkSoft,
            border: 'none',
            cursor: 'pointer',
            fontFamily: 'inherit',
            fontSize: 'inherit',
            letterSpacing: 'inherit',
          }}
        >{m.toUpperCase()}</button>
      ))}
    </div>
  );
}

function SiteFooter({ mode, navigate }) {
  const c = strataColors(mode);
  const cols = [
    { h: 'READ',         items: [['Today', '/'], ['Reader feed', '/feed'], ['Account', '/account']] },
    { h: 'TRANSPARENCY', items: [['Methodology', '/methodology'], ['Transparency log', '/transparency'], ['Network statistics', '/network'], ['Quarterly receipts', '/receipts']] },
    { h: 'PARTICIPATE',  items: [['Submit a tip', '/source'], ['Source threat model', '/source/onboarding'], ['Support', '/donate'], ['Tip a reporter', '/tip']] },
    { h: 'GOVERNANCE',   items: [['Who decides', '/governance'], ['Corrections inbox', '/corrections'], ['Editorial workflow', '/workflow']] },
    { h: 'STAFF',        items: [['Reporter inbox', '/inbox'], ['Drafting desk', '/desk'], ['Identity attestation', '/attestation'], ['Keys & devices', '/settings']] },
  ];
  return (
    <div style={{
      borderTop: `1px solid ${c.rule}`,
      padding: '56px 56px 40px',
      background: c.bg,
      color: c.ink,
    }}>
      <div style={{
        display: 'grid',
        gridTemplateColumns: 'minmax(220px, 1fr) repeat(5, minmax(0, 1fr))',
        gap: 40,
        marginBottom: 48,
      }}>
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 14 }}>
            <span style={{ fontFamily: "'Source Serif 4', serif", fontSize: 28 }}>daylight</span>
            <span style={{ width: 6, height: 6, borderRadius: '50%', background: c.amber }} />
          </div>
          <div style={{ fontSize: 13, lineHeight: 1.6, color: c.inkSoft, fontStyle: 'italic', maxWidth: 240 }}>
            Verifiable journalism. Donation-funded, advertising-free. Sources reach us over the x0x network.
          </div>
        </div>
        {cols.map((col, i) => (
          <div key={i}>
            <div style={{ fontFamily: "'Inter Tight', sans-serif", fontSize: 10, letterSpacing: '0.18em', color: c.inkFaint, marginBottom: 14 }}>{col.h}</div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {col.items.map(([label, to], j) => (
                <a
                  key={j}
                  href={'#' + to}
                  onClick={(e) => { e.preventDefault(); navigate(to); }}
                  style={{ fontSize: 13, color: c.ink, textDecoration: 'none', cursor: 'pointer' }}
                >{label}</a>
              ))}
            </div>
          </div>
        ))}
      </div>
      <div style={{
        borderTop: `1px solid ${c.ruleFnt}`,
        paddingTop: 18,
        display: 'flex',
        justifyContent: 'space-between',
        alignItems: 'center',
        fontFamily: "'JetBrains Mono', monospace",
        fontSize: 10,
        color: c.inkFaint,
        letterSpacing: '0.04em',
      }}>
        <span>The Daylight Foundation \u00b7 a project of the Open Press Foundation</span>
        <span>Article hashes verified \u00b7 x0x network online</span>
      </div>
    </div>
  );
}

window.PrototypeApp = PrototypeApp;
