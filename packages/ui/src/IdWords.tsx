export interface IdWordsProps {
  /** The four-word address over the identity id. */
  words: string;
  /** "self" explains the reader's own words; "other" a person's; "publisher" an institution's. */
  whose?: "self" | "other" | "publisher";
  /** Start expanded (the reader's own key in Settings). */
  open?: boolean;
}

/**
 * A four-word address, collapsed behind a plain label. On its own the
 * words read as random (owner, 2026-11-07), so they never sit bare under
 * a name: the label says what they are and opening it says what they are
 * for. One spelling across both apps ("ID words"; docs/PLAIN_WORDS.md).
 */
export function IdWords({ words, whose = "other", open = false }: IdWordsProps) {
  return (
    <details className="dl-idwords" open={open}>
      <summary>{whose === "self" ? "Your ID words" : "ID words"}</summary>
      <div className="dl-idwords__body">
        <span className="dl-idwords__words">{words}</span>
        <span className="dl-idwords__why">
          {whose === "self"
            ? "Four words made from your signing key. Read them to anyone who wants to vouch for you or send you something, so they can check they have the right key."
            : whose === "publisher"
              ? "Four words made from this publisher's signing key. The same key always makes the same words, so you can compare them with words the publisher gave you."
              : "Four words made from this person's signing key. The same key always makes the same words, so you can compare them with words the person gave you."}
        </span>
      </div>
    </details>
  );
}
