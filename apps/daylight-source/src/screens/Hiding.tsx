import { copy } from '../copy';

interface Props {
  /** `acknowledge`: first showing, before the first submission. `about`: from Settings. */
  mode: 'acknowledge' | 'about';
  onDone: () => void;
}

export function Hiding({ mode, onDone }: Props) {
  return (
    <main className="screen" aria-labelledby="hiding-heading">
      <h1 id="hiding-heading">{copy.hiding.heading}</h1>

      <section className="section" aria-labelledby="hidden-label">
        <div className="kicker" id="hidden-label">
          {copy.hiding.hiddenLabel}
        </div>
        <ul className="list">
          {copy.hiding.hidden.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
      </section>

      <section className="section" aria-labelledby="not-hidden-label">
        <div className="kicker" id="not-hidden-label">
          {copy.hiding.notHiddenLabel}
        </div>
        <ul className="list">
          {copy.hiding.notHidden.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
      </section>

      {mode === 'about' ? (
        <section className="section" aria-labelledby="algorithms-label">
          <div className="kicker" id="algorithms-label">
            {copy.hiding.algorithmsLabel}
          </div>
          <p className="mono">{copy.hiding.algorithms}</p>
        </section>
      ) : null}

      <div className="stack">
        <button type="button" className={mode === 'acknowledge' ? 'btn btn-primary' : 'btn'} onClick={onDone}>
          {mode === 'acknowledge' ? copy.hiding.understand : copy.settings.back}
        </button>
      </div>
    </main>
  );
}
