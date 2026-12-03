# 0026. Accepted ADRs may take attribution-only redactions; the decision and its rationale never change

- **Status:** Accepted
- **Acceptance:** Prospective. Owner decision, 2026-12-02, made while preparing the repository for public viewing and outside contributors.
- **Date:** 2026-12-02
- **Deciders:** owner (decision); this session (drafting)
- **Sources:** `adr/README.md` (immutability rule); ADR-0001, ADR-0002, ADR-0003, ADR-0004, ADR-0005, ADR-0008, ADR-0010, ADR-0016, ADR-0018, ADR-0020, ADR-0021, ADR-0023, ADR-0025 (the first ADRs redacted under this one)

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

`adr/README.md` makes an Accepted ADR immutable: to change a decision you
write a superseding ADR and touch only the old one's Status line. That rule
protects the record of *why* the system has its shape.

The repository is about to be read by the public and by outside
contributors. Several Accepted ADRs name things that should not be public
and that carry no weight in the decision: an earlier private project and its
crate names, internal incident references, a person's local disk layout, and
internal working documents that now live in a private repository. Writing a
superseding ADR for each one would restate unchanged decisions only to drop
a name, and the old text, still in the tree, would keep the name anyway.

## Decision

1. An Accepted ADR may be edited **only** to remove or neutralise
   attribution:
   - names of private projects, their crates, files, issue or incident ids,
     and their own ADR numbers;
   - names of people;
   - local paths and machine details (home directories, sibling checkouts,
     daemon or instance names tied to one machine or user);
   - pointers to documents now held only in a private repository. These
     become a neutral description of what they recorded (for example "owner
     decision, YYYY-MM-DD" or "open owner question"), keeping any date.
2. A redaction must not change the decision, the options considered, the
   reasons one option won, the consequences, or the validation. A lesson
   learned elsewhere stays in the text; only its source is generalised (for
   example "an earlier private prototype").
3. Each redacted ADR carries one line directly under its header list:
   `> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.`
4. Anything beyond attribution still needs a superseding ADR, exactly as
   `adr/README.md` says.

## Alternatives considered

1. **Superseding ADRs for each affected decision.** Correct under the old
   rule, but it restates thirteen unchanged decisions to remove names, and the
   superseded text, still in the tree, keeps the names. Rejected.
2. **Leave the ADRs as they are.** Keeps immutability absolute, but publishes
   private names and paths and leaves links to files contributors cannot
   open. Rejected.
3. **Publish a fresh repository with edited ADRs and no rule.** Silently
   breaks the immutability promise and gives the next editor no boundary.
   Rejected in favour of a written, narrow exception.

## Consequences

### Positive

- The public tree names no private project, person or local path, and every
  ADR still says what was decided and why.
- The exception is narrow and visible: each redacted ADR says so in one line.

### Negative

- Immutability is no longer absolute. A careless edit under this ADR could
  shift meaning; reviewers must read a redaction diff as closely as a
  decision change.
- Some sources become less precise. A reader can no longer follow a lesson
  back to the incident or file it came from.
- Pointers to the private working documents become descriptions. The full
  reasoning in those documents is visible only to people with access to the
  private repository.

### Neutral

- Git history before the public, squashed repository is not published, so
  the pre-redaction text is not part of the public record.

## Validation

- `git grep -n 'Redacted per ADR-0026'` lists every redacted ADR.
- A redaction diff touches only names, paths, source pointers and the note
  line; any other change to an Accepted ADR still comes with a superseding
  ADR.
