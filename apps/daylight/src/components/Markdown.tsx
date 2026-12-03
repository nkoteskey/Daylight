import { Fragment, type ReactNode } from "react";
import { ExternalLink } from "./ExternalLink";

/**
 * A deliberately small Markdown renderer: paragraphs, `##` headings,
 * `**bold**`, `*italic*`, and `[text](url)`. Article bodies are plain by
 * contract (Markdown is the only v1 body format) and Daylight is not an
 * editor, so a full parser is not needed here.
 */
export function Markdown({ source }: { source: string }) {
  const blocks = source.split(/\n\s*\n/).map((b) => b.trim()).filter(Boolean);
  return (
    <>
      {blocks.map((b, i) => {
        const h = /^(#{1,3})\s+(.*)$/.exec(b);
        if (h) {
          const level = h[1].length;
          const text = inline(h[2]);
          return level === 1 ? <h2 key={i}>{text}</h2> : level === 2 ? <h2 key={i}>{text}</h2> : <h3 key={i}>{text}</h3>;
        }
        if (/^>\s?/.test(b)) return <blockquote key={i}>{inline(b.replace(/^>\s?/gm, ""))}</blockquote>;
        return <p key={i}>{inline(b)}</p>;
      })}
    </>
  );
}

function inline(text: string): ReactNode {
  const parts: ReactNode[] = [];
  const re = /(\*\*[^*]+\*\*|\*[^*]+\*|\[[^\]]+\]\([^)]+\))/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let k = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) parts.push(<Fragment key={k++}>{text.slice(last, m.index)}</Fragment>);
    const tok = m[0];
    if (tok.startsWith("**")) parts.push(<strong key={k++}>{tok.slice(2, -2)}</strong>);
    else if (tok.startsWith("*")) parts.push(<em key={k++}>{tok.slice(1, -1)}</em>);
    else {
      const lm = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(tok)!;
      // A link that leaves Daylight opens in the system browser; a bare
      // anchor would take the whole app's webview away on a phone.
      parts.push(
        /^https?:\/\//i.test(lm[2]) ? (
          <ExternalLink key={k++} url={lm[2]} className="">
            {lm[1]}
          </ExternalLink>
        ) : (
          <a key={k++} href={lm[2]}>
            {lm[1]}
          </a>
        ),
      );
    }
    last = m.index + tok.length;
  }
  if (last < text.length) parts.push(<Fragment key={k++}>{text.slice(last)}</Fragment>);
  return parts;
}
