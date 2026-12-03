## What this changes

<!-- One paragraph. Name the phase (F-n / C-n), the ADRs it rests on, and the seams (S-nn) it opens, narrows or closes. -->

## Gates

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `pnpm -r typecheck && pnpm -r test && pnpm -r build` (if any TS changed)

## Rules that do not bend

- [ ] No bespoke crypto; no classical fallback; no persistence outside `daylight-storage`
- [ ] No fetch to hosts outside the stack from a reader or core (CLI only, S-53)
- [ ] No generated content on any publishing path (ADR-0015)
- [ ] Five pillars, one chain rule; no sixth pillar, meter, gauge, ring or traffic-light colour
- [ ] Records, never verdicts

## Hostile reader standard (required for any user-facing copy or civic record)

A deeply biased reader from either side can read every sentence I added and cannot argue with it:

- [ ] **Show, don't characterise** — quotes and figures, no adjectives about people, bills or money
- [ ] **One number, one source** — every figure links to exactly one primary document
- [ ] **Symmetry on display** — the same fields, order and typography for every side
- [ ] **Grade-school language** — short sentences, common words
- [ ] **No conclusions** — the page ends at the record
- [ ] Context notes, if any, are labelled "context", never "disputed", and sit outside the Score

## Docs

- [ ] New record or context: `docs/spec/DAYLIGHT_RECORDS_V1.md` §4.7, §5.13, §5.n updated; `contexts::ALL` count matches
- [ ] New seam: row in `docs/ARCHITECTURE.md` §7 with a code comment
- [ ] New architectural decision: an ADR in `adr/` (see `adr/README.md`)
- [ ] Anything that needs the owner is listed under "Open questions" below

## Open questions

<!-- Anything the owner must decide before or after merge. "None" is fine. -->
