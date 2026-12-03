import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useBackend } from "../backend";
import type { Draft } from "../backend/Backend";
import { useAsync } from "../components/useAsync";

/**
 * Institution publishing (PRODUCT_PLAN §2.5): courts, agencies and
 * universities publish primary sources under a domain-verified key so that
 * citations can point at a signed original instead of a URL. No byline.
 */
/** Document types: the stored value, then what the menu shows. */
const DOCUMENT_TYPES: [string, string][] = [
  ["ruling", "Ruling"],
  ["filing", "Filing"],
  ["dataset", "Dataset"],
  ["press-release", "Press release"],
  ["transcript", "Transcript"],
  ["statement", "Statement"],
];

export function Institution() {
  const backend = useBackend();
  const nav = useNavigate();
  const { data: c } = useAsync(() => backend.outletConsole(), []);
  const [title, setTitle] = useState("");
  const [documentType, setDocumentType] = useState("ruling");
  const [officialReference, setOfficialReference] = useState("");
  const [declared, setDeclared] = useState(false);
  const [body, setBody] = useState("");
  const [file, setFile] = useState<File | null>(null);
  const [error, setError] = useState<string | null>(null);

  const publish = async () => {
    setError(null);
    const draft: Draft = {
      title,
      body,
      language: "en",
      claims: [],
      citations: [],
      sources: [],
      kind: "primary_source",
      documentType,
      officialReference: officialReference || undefined,
      noGeneratedContent: declared,
      media: file ? [{ localId: "doc", name: file.name, mime: file.type || "application/pdf", bytes: file.size, role: "primary", manifestAttached: false }] : [],
    };
    try {
      const r = await backend.publish(draft);
      nav(`/article/${r.ref}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="page page--narrow">
      <div className="page__head">
        <div className="dl-eyebrow">Publish an original source</div>
        <h1 className="page__title">Publish the signed original.</h1>
        <p>
          The document is saved so anyone can check it hasn't changed, and the record is signed with your institution's key{c?.domain ? ` (web address checked: ${c.domain})` : ""}. Reporters can then link to this signed original instead of a web page. There's no byline: the institution is the author.
        </p>
        {c && (
          <details className="article__tech">
            <summary>Technical details</summary>
            <div className="dl-mono dl-muted">Signed with key {c.newsroomKey}</div>
          </details>
        )}
      </div>
      <div className="stack">
        <label className="dl-field">
          <span className="dl-label">Title</span>
          <input className="dl-input" value={title} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <div className="two-col">
          <label className="dl-field">
            <span className="dl-label">Document type</span>
            <select className="dl-select" value={documentType} onChange={(e) => setDocumentType(e.target.value)}>
              {DOCUMENT_TYPES.map(([t, label]) => (
                <option key={t} value={t}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <label className="dl-field">
            <span className="dl-label">Official reference number (docket, DOI or bill number)</span>
            <input className="dl-input" value={officialReference} onChange={(e) => setOfficialReference(e.target.value)} />
          </label>
        </div>
        <label className="dl-field">
          <span className="dl-label">Description, in the institution's own words (Markdown works)</span>
          <textarea className="dl-textarea" value={body} onChange={(e) => setBody(e.target.value)} />
        </label>
        <div className="row">
          <label className="dl-btn">
            {file ? file.name : "Attach the document"}
            <input type="file" hidden onChange={(e) => setFile(e.target.files?.[0] ?? null)} />
          </label>
          <span className="dl-small dl-muted">The document is the evidence. The description only explains it.</span>
        </div>
        <label className="desk__declaration">
          <input type="checkbox" checked={declared} onChange={(e) => setDeclared(e.target.checked)} />
          <span className="dl-small">
            Nothing in this record was produced by a generative AI model. This statement is signed with your institution's key and stays on the record.
          </span>
        </label>
        {error && <p className="dl-small dl-muted">{error}</p>}
        <div className="row">
          <button type="button" className="dl-btn dl-btn--primary" disabled={!title.trim() || !body.trim() || !declared} onClick={publish}>
            Sign with the institution's key and publish
          </button>
        </div>
      </div>
    </div>
  );
}
