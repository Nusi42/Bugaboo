# WP-02 — Decision records, words, the UX gaps, the maintainer's answers

**Wave 0 · Folder / branch:** `bugaboo.win1` / `WIN1` · **Model:** Opus (the lead)
**Features:** DOC-01 to DOC-09, ATT-05, ATT-06 (as docs). Docs only, like WP-01 of M8 to M10.

## Goal

Every answer of the maintainer to M11-Q1…Q15 is written where it belongs before any builder of wave 1 starts, so the package files, the decision records, the glossary, the architecture and the UX design say the same thing. The two new decision records are accepted, and the frames that the UX design does not draw yet are drawn.

## Owns

`docs/adr/0051-documents.md` and `docs/adr/0052-virus-checks-and-s3-compatible-storage.md` (new) and the amendments below; `docs/glossary.md`; `docs/architecture/07-cross-cutting.md` (the documents in the data model and the permissions, as decisions; the code's details are written by the packages), `docs/architecture/12-security.md` (*Documents (M11)* and *Personal data in M11*), `docs/architecture/02-context.md` and `06-deployment.md` (the scanner and the store, as decided); `docs/02-ux-design.html` (§2.1, §3.1, §3.3, §4.1, §4.4, §4.8, §5.1, §5.7, the new frames); `docs/01-feature-list.md` (wording only: DOC-03, DOC-06, DOC-08, and ATT-05 if the answers change it); `docs/04-milestones.md` (the M11 outline and exit demo, if an answer changes them; a cut of M11-Q14); the package files `WP-03-…` to `WP-19-…` where an answer changes them; the generated HTML pages these change (`cargo xtask gen docs`).

## What is decided

- Nothing new: this package writes down what the maintainer decides. An answer that differs from a recommendation changes the record and the package files first, in the same commit.
- Pictures before questions: M11-Q1 (a restricted folder seen by a member of its group and by an outsider), Q4 (the address), Q5 (*Documents* on an issue, *Related issues* on a page), Q7 (a locked file and its badge), Q8 (*Compare* of two versions of a page and of a file) and Q11 (*Waiting for its check*, *Held back*) are asked with small mocks in the style of the UX design page, with its tokens and words, light and dark, on one question page kept outside the repository.
- Words are checked against the message catalogue and the API before they are added (TXT-TERMS).

## Tasks

1. Ask M11-Q1…Q15 on the question page (commentable, link outside the repository), with the mocks above.
2. Write each answer under its question in the README of M11 (*Answer (date): …*) and where it belongs.
3. **ADR-0051 *Documents*:** folders, pages and files of one project; versions (Q8); addresses (Q4); the four permissions and *Restricted* (Q1, Q2); links and mentions (Q5); ready-made pages (Q6); file locks (Q7); the trash and the keep period (Q3); following and own fields (Q13); what AI apps, agents and the assistant may do (Q10); what stays out (Q15).
4. **ADR-0052 *Virus checks and S3-compatible storage*:** the scan step and its states, fail closed, what is told to whom, the daemon's protocol (Q11); the second store, its library, `bugaboo files move`, backups (Q12).
5. **Amendments:** ADR-0011 and ADR-0009 (the editor's schema is what `bb-markdown` renders; the conversion both ways in Rust; no Markdown library in the browser), ADR-0016 (names, pages and the text of PDF and text files in the index, each with its source; the text read in the child process; the limit of text of a file, Q9), ADR-0019 (pages as long text, `EntityRef` of a page; file locks are not edit locks and keep their own rule, Q7), ADR-0025 (the four permissions, their topic *Documents*, their starting roles), ADR-0032 (the scan step before a file is given; the second store), ADR-0033 (following documents, mentions in pages; the decision on M10-F76 in the same amendment), ADR-0013 and ADR-0042 (the three tools, Q10), ADR-0044 (documents at *Switch off* and *Remove a person*: a document is a business record and stays with *Former user*; a file lock ends), ADR-0045 (the rows of the trash of documents and of the keep period of documents, Q3), ADR-0046 (a backup holds the files of either store), ADR-0050 (decision 12: pins of documents; decision 6: *Mentions* and *Recently opened* as built in WP-17).
6. **The glossary:** the words of M11 that are missing, each with what not to say. Proposed: *Folder* (of documents; not *space*), *Ready-made page* (not *template*, which the glossary keeps out of the screens), *Change note* (not *commit message*), *Restore* (of a version: a new version from an old one; not *roll back*), *Compare* (of versions; not *diff*), *Delete this version*, *Unlock* (of a file; not *check in*), *Keep it locked*, *Restricted* (of a folder or a document; the meaning of *Visibility* grows), *Mentioned in* (the link a mention makes), *Link a document* / *Link an issue*, *Related issues* (on a page), *Search documents*, *Waiting for its check* and *Held back* (of a file; not *quarantine*, *infected*), *Virus check* (the setting; not *malware scanning hook*), *File storage* with *This computer* and *S3-compatible storage*, *Move files*, *Password again* (WP-01; not *confirm password*, *repeat password*), the permissions *See documents*, *Change documents*, *Delete documents*, *Manage versions*. *Documents* gains the restricted folder; *Version* gains the change note; *Lock for editing* gains its 7 days (Q7).
7. **The UX gaps,** as frames of the UX design page, each with its words and following the ten rules of §1.1 and §6.4: the tree with a restricted folder (for a member and as it is absent for others); the window *Restricted* with its groups; *New page* with the ready-made pages; *Organization settings › Ready-made pages*; a page with *Related issues* and *Link an issue*; the issue's *Documents* block; *Follow* on a page; the side panel with own fields; *Compare* of a page and of a file; *Delete this version* and its question; a locked file, *Unlock*, *Keep it locked*; *Waiting for its check* and *Held back* on a file and an attachment; the trash of documents; *Search documents* with hits in a PDF; documents in Quick search; a pinned page; *Recently opened* and *Mentions* on *Home*; *Virus check* and *File storage* in *Organization settings*; the phone's folder list, page and info sheet.
8. **The architecture:** §12 *Documents (M11)* (the threats: a restricted document named or counted, a chip of a hidden issue, a hostile file read for its text, a file given before its check, a store that answers with other bytes, a document sent to an AI provider) and *Personal data in M11* (authors of versions, file locks, followers, mentions in pages, own fields on documents); §7 the documents in the data model, the four permissions, the scan step and the second store.
9. **The feature list:** DOC-03 (restriction narrows only, Q1), DOC-06 (*Ready-made pages*, Q6), DOC-08 (a keep period per project, Q3), and ATT-05 if Q11 changes it.

## Acceptance tests (write first)

Docs only: no code test. The checks of a docs change are the tests: PLAN-TRACE (every feature of M11 owned once), DOC-ADR-ENFORCED and META-RULE-TRACE (every rule of the records and chapters names its check), DOC-GENERATED (the HTML pages), TXT-TERMS (the new words), LINT-LINKS, LINT-SPELL, FMT-MD.

## Checks

`cargo xtask check staged`, PLAN-TRACE, DOC-ADR-ENFORCED, META-RULE-TRACE, DOC-GENERATED, TXT-TERMS, LINT-LINKS, LINT-SPELL, FMT-MD.

## Review

A reviewer with a fresh context reads the changed docs against the answers and this plan, applying the SSOT/DRY/ODR gate to the docs (one home for each rule, the others point to it). A docs-only round is read before the merge.

## Personal data

The records name what M11 stores about people: the author of each version and its change note, who locked a file and since when, who follows a document, who is mentioned in a page, who made a ready-made page, who set a restriction. *Personal data in M11* says how each is kept and removed.

## Depends on

The maintainer's answers. Wave 1 waits for it; WP-01, WP-03, WP-04 and WP-05 run beside it.
