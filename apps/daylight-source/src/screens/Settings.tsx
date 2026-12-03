import { copy } from '../copy';

interface Props {
  onDelete: () => void;
  onProtect: () => void;
  onAbout: () => void;
  onBack: () => void;
}

export function Settings({ onDelete, onProtect, onAbout, onBack }: Props) {
  return (
    <main className="screen" aria-labelledby="settings-heading">
      <h1 id="settings-heading">{copy.settings.heading}</h1>
      <div className="rows">
        <button type="button" className="row" onClick={onDelete}>
          {copy.settings.deleteEverything}
        </button>
        <button type="button" className="row" onClick={onProtect}>
          {copy.settings.protect}
        </button>
        <button type="button" className="row" onClick={onAbout}>
          {copy.settings.about}
        </button>
      </div>
      <div className="stack">
        <button type="button" className="btn btn-quiet" onClick={onBack}>
          {copy.settings.back}
        </button>
      </div>
    </main>
  );
}
