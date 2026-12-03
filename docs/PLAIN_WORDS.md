# Plain words

> The words Daylight shows people, and the protocol terms they replace. One
> spelling per idea across the reader and Daylight Source. This file is plain
> text on purpose, so people and agents can both read it.

The owner asked for this on 2026-11-07: the text "all blend[s] together" and
"things are named so formally that it seems like it's not really human
readable". It covers the reader readability pass (plain-reading) and Source
plain words (PR #7).

## Rules

1. **Say what a thing is for, not what it is called in the protocol.**
   "Requests to vouch" instead of "Endorsement requests".
2. **One term, one spelling, both apps.** The table below is the list. Add
   a row here before you introduce a new term in either app.
3. **Technical names go under "Technical details".** Hashes, record IDs,
   record types, key fingerprints and algorithm names are shown only there,
   in mono, for whoever wants them. They never sit in running prose.
4. **Never leave a four-word address bare.** On its own it looks like random
   words (owner, 2026-11-07). It always sits behind the `IdWords` disclosure
   (`packages/ui/src/IdWords.tsx`), labelled "ID words", and explains itself
   when opened.
5. **No verdicts.** Plain words still describe what is known, never whether
   a story is good (ADR-0007, `DESIGN_CONTRACT_SCORE.md` §Copy guard). Never
   use: trustworthy, untrustworthy, credible, discredited, fake news, true
   story, red flag, green light. Avoid "real", "really" and "genuine": they
   read as a verdict.
6. **Daylight Source keeps its calm voice.** It uses no contractions and no
   reassurance the code cannot enforce (`forbiddenReassurances` in
   `apps/daylight-source/src/copy.ts`). Plainer must never mean stronger:
   for example, the photo note claims photos only, because that is all the
   app strips.
7. **The five pillar names are locked** (`daylight_protocol::Pillar`). They
   are not rewritten; each one gets a plain sentence instead (below).

## The five pillars, in one sentence each

Each sentence says what the pillar checks, never what a result means. The
sentences live in `packages/embed/src/score.ts` (`PILLAR_EXPLAIN`) and
`packages/ui/src/types.ts` (`PILLARS[].explain`), and a test keeps the two
equal. The legend shows each value as "N of 20".

| Pillar | What it checks |
|---|---|
| Capture Provenance | Checks whether photos and video carry a signed record of how they were made. |
| Storage Integrity | Checks whether each file is kept at a permanent address tied to its exact contents. |
| Identity Verification | Counts who has vouched for the people named in the byline. |
| Edit Integrity | Checks whether every change since publishing is signed and listed in public. |
| Citation Density | Counts the claims that link to the documents they rest on. |

On a bill (`BILL_PILLAR_EXPLAIN`, ADR-0021 §2) the same five pillars read government documents, so the sentence under each name says so:

| Pillar | What it checks on a bill |
|---|---|
| Capture Provenance | Checks whether each draft was copied straight from the official record and still matches it word for word. |
| Storage Integrity | Checks whether each draft is kept at a permanent address tied to its exact text. |
| Identity Verification | Checks whether the sponsors are listed in Congress's own records and linked to their campaign filings. |
| Edit Integrity | Checks whether every draft is signed, so each change from one draft to the next can be traced. |
| Citation Density | Counts the official documents linked to the bill: reports, votes, cost estimates. |

## Term map

| Instead of | Say | Where |
|---|---|---|
| four-word address, "four words" | **ID words** ("Your ID words" for your own) | both apps |
| identity (meaning a person) | **this person** | reader |
| fingerprint | **Reporter's key check** | Source, compose |
| `RECIPIENT` / `CHANNEL` / `EVIDENCE` | **Sending to** / **How it is sent** / **Files** | Source, compose (locked copy) |
| metadata stripped on your device before send | **Hidden details in photos (metadata) are removed on this phone before sending.** | Source, compose (locked copy) |
| sealed to the reporter's identity key; no daemon, relay or store sees plaintext | **sealed … so only the reporter's key can open them. No computer they pass through can read them.** | Source, what is hidden |
| Autonomi storage nodes | **storage computers** | Source, what is hidden |
| IP | **internet address (IP)** | Source, what is hidden |
| ML-KEM-768 + ML-DSA-65 | under **Technical details** | Source About screen only |
| hashes, record IDs, record types, offline-copy export | under **Technical details** | reader |
| local cache, local store | **this device** | reader |
| primary sources | **original sources** | reader |
| Media | **Photos and video** | reader, Article |
| Reference withheld for source safety | **The original photo is held back to protect a source** | reader, Article and evidence panel |
| Signed claims | **What others have said about it** | reader, Check |
| Generated by an AI model / Synthetic composite / An authentic capture | **It was made by an AI model** / **It's pieced together, with computer-made parts** / **It's an unedited camera capture** | reader, Check |
| Forecasts made in this publication | **Predictions in this story** | reader, Article |
| Not yet resolved | **Not settled yet** | reader, Article |
| File a challenge | **Challenge a passage** | reader, Article |
| Passage, quoted verbatim | **The passage, copied exactly** | reader, challenge form |
| Dispute basis | **Why you disagree** | reader, Identity checks |
| Evidence (required) | **Why you say so (required)** | reader, Check |
| Endorsement requests / None open | **Requests to vouch** / **Nobody right now** | reader, Identity checks |
| attestation layers ("Five layers…") | **Identity checks** ("Five ways to show readers who you are") | reader, Identity checks |
| Create and enrol this device | **Make my key** | reader, first setup |
| Desk · pre-flight | **Desk · before you publish** | reader, Desk |
| Signed, stored, announced | **Signed, saved, announced** | reader, Desk |
| Panic executed | **Panic done** | reader, Panic |
| Verified origin (`verified_origin`) | **Signed by a known camera or app** | reader Check, extension |
| Declared AI (`declared_ai`) | **The file says AI made it** | reader Check, extension |
| Capture + AI edit (`mixed`) | **Camera capture, then an AI edit** | reader Check, extension |
| Signed, signer unverified | **Signed, but not by a known signer** | reader Check, extension |
| Provenance broken | **Its record does not match the file** | reader Check, extension |
| Declared artwork (not AI) | **The file says it is artwork, not AI** | reader Check |
| No provenance | **No record of how it was made** | reader Check, extension |
| declares generated or AI-edited content | **the file says AI made or edited it** | reader Check, "Allowed in a story?" |
| estimated N% likely generated | **guesses N% likely made by AI (a guess, not evidence)** | reader Check |
| Hardware-signed / App-signed capture | **Signed by the camera itself** / **Signed by the camera app** | reader, evidence panel |
| Apple capture credential | **Apple's capture record** | reader, evidence panel |
| revocation list | **list of withdrawn records** | reader, evidence panel |
| reference image | **original photo** | reader, evidence panel and ledger |
| commitment (to a withheld reference) | **fingerprint published earlier** | reader, evidence panel and ledger |
| fork | **the history splits** | reader, ledger |
| claimed time precedes first sighting by independent witnesses | **dated earlier than anyone outside the byline first saw it** | reader, ledger |
| fork(s), claim(s), version(s) | the right count and noun: **twice**, **1 signed claim**, **3 versions are** | everywhere |
| evidentiary media items | **photos and video offered as evidence** | reader, Score facts |
| signed at capture and verified | **signed when taken, with a signature that checks out** | reader, Score facts |
| manifest (C2PA) | **a record of how it was made** | reader, Score facts and Check |
| this link stays dark, which is not a penalty | **This link stays unlit, which does not count against the story.** | reader, Score facts |
| content references resolved to bytes matching their hash | **found … at a permanent address that matches the exact contents** | reader, Score facts |
| attestation layers on the byline (`domain_verified`, …) | **identity checks on the byline (Domain verified, …)** (the chip names) | reader, Score facts |
| every link in the chain verified | **Every change is signed and points to the version before it.** | reader, Score facts |
| resolved / unchecked / signed primary / self-citation | **found** / **not checked** / **signed original source** / **to the byline's own work** | reader, Score facts |
| One claim is assumed per 250 words until claims are annotated | **Until claims are marked in the text, one claim is counted per 250 words.** | reader, Score facts |
| export the record as text | **Save as plain text** (the file is a **plain-text record**) | reader, Article |
| machine attestation (ADR-0007) | **machine** (a check made by software, not a person) | reader, byline chips and plain-text record |
| branch of a fork | **Side version** (it is not on the line that leads to the newest version) | reader, edit history and plain-text record |
| first sighting by independent witnesses | **first seen by someone outside the byline** (counted in **signed receipts**) | reader, edit history and plain-text record |
| refresh from govinfo.gov | **Check for new bills** (and "That site sees your IP address, not which bill you open.") | reader, Civic tab |
| alerts derived on device | **What moved** (with "Worked out on this device") | reader, Civic tab |
| PKCS#7 / CMS signature on the official PDF, verified to a pinned root | **Signed by the U.S. Government Publishing Office on <date>** (the signer's name verbatim from its certificate), with a link **Official PDF** | reader, bill page |
| measure | **bill** on screen (the code says measure, ADR-0023) | reader, Civic tab and bill page |

The engine verdict names (`verified_origin`, `declared_ai`, `mixed`,
`unknown`) are fixed by ADR-0016 and stay in code and in data. Only the words
on screen change. The platform hooks (`crates/daylight-hooks`, the Mastodon
bot and the Bluesky labeler) still post the older labels; their text is
public and moving it is a separate change.

## The plain-text record

"Save as plain text" on a story writes
`exports/<title-in-words>-<first 8 of the story record's hash>.daylight.txt`
beside the offline copy. It is made by
`crates/daylight-app-core/src/plain_record.rs` from the same view the screen
shows, so the words and headings match the app: the story at a glance, "What
was checked" (the five pillars with their sentence and facts), "Who wrote it"
(with ID words labelled and explained), "Edit history", "Sources", the story
text, and a closing "Technical details" section that alone holds hashes,
record IDs and key checks. The layout has a version number (`FORMAT_VERSION`)
so an agent can tell when it changes. Phones do not offer the button yet:
the exports folder is out of reach there (below).

## Still to come

- The same record from the command line (`daylight get --format text`), and
  a share button for it on phones, where the exports folder is out of reach.
- The platform hooks' labels (`crates/daylight-hooks/src/text.rs`), as
  above.
