# Test fixtures

Real Congress.gov API v3 responses captured 2026-10-23 for H.R. 1 (119th Congress), fetched with the public `DEMO_KEY`:

- `congress_actions_119_hr1.json` — `GET /v3/bill/119/hr/1/actions?limit=8` (first page; newest first; contains the duplicate Library-of-Congress / House-floor entries the parser de-duplicates and a recorded vote with a clerk.house.gov roll-call URL).
- `congress_text_119_hr1.json` — `GET /v3/bill/119/hr/1/text` (six text versions, including the undated "Enrolled Bill" and the `PLAW-` public-law URL).

Public records; no license restrictions. Used by `tests/congress_fixtures.rs`.

Added 2026-10-23 (later):

- `house_roll_119_1_190_trimmed.xml` — real `https://clerk.house.gov/evs/2025/roll190.xml` (H.R. 1, On Motion to Concur in the Senate Amendment, 218–214) with `<vote-data>` trimmed from 432 recorded votes to 9 (the sponsor, three Ayes, three Noes, two Not Voting). Metadata and totals are verbatim.
- `senate_roll_119_1_00376_handmade.xml` — **hand-authored** from the published senate.gov `roll_call_vote` schema (the live file was WAF-blocked from the build container). Real LIS ids; subset of members.
- `fec_candidates_search_arrington.json` — real `api.open.fec.gov /v1/candidates/search/?q=Arrington&office=H&state=TX`.
- `fec_totals_handmade.json` — **hand-authored** from the published `/v1/candidate/{id}/totals/` schema; placeholder figures.
- `congress_amendments_handmade.json` — **hand-authored** from the published `/amendments` schema.

Added 2026-11-08 (ADR-0025, govinfo.gov, no key):

- `govinfo_billstatus_119_hr26.xml` — real `https://www.govinfo.gov/bulkdata/BILLSTATUS/119/hr/BILLSTATUS-119hr26.xml` (three text versions, a House roll call).
- `govinfo_BILLS-119hr26{ih,eh,rfs}.htm` — real text versions from `https://www.govinfo.gov/content/pkg/BILLS-119hr26<code>/html/`.
- `govinfo_BILLS-119hr26ih.pdf` — real, unmodified `https://www.govinfo.gov/content/pkg/BILLS-119hr26ih/pdf/BILLS-119hr26ih.pdf`, signed by the U.S. Government Publishing Office (detached PKCS#7, DigiCert Document Signing CA → DigiCert Assured ID Root CA).
- `govinfo_billstatus_batch_trimmed.xml` — real `https://www.govinfo.gov/rss/billstatus-batch.xml` trimmed to four batches; in the oldest one, one URL was **edited** to name H.R. 26 so the fixture bill is reachable.

Added 2026-11-08:

- `congress_bill_list_handmade.json` — **hand-authored** from the published `/v3/bill` list schema (`bills[]` with `latestAction`, `updateDate`); the H.R. 1 row's facts are real, the H.Res. 9 and S. 5 rows are placeholders.
