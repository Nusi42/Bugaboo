# WP-19 — Sample part 10, ten people, speed, the long run, the exit demo

**Wave 4 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (concurrency, speed diagnosis on 1 M issues, the release 0.7.0)
**Features:** DOC-01 to DOC-09, ATT-05, ATT-06 (proved end to end). The exit demo of [04-milestones](../../04-milestones.md) (M11) and of the README; architecture §11.

## Goal

The sample organization has documents in every project and most in *Handbook*: folders, pages that mention issues, files with versions, a restricted folder, a locked file, ready-made pages, a page in the trash. Ten people can edit pages and upload files at once without losing a word. The new reads answer within their budgets on 1 M issues, and WP-03's cuts are measured again. The release 0.7.0 holds the long run. The exit demo runs step by step as tests, with pictures in the four themes on computer and phone.

## Where

- **Owns:** sample part 10 in `crates/bb-sample/src/` (new `documents.rs`, additions where the documents name issues) and its share of the large dataset (`large_*.rs`: pages and files for 1 M issues, about 50,000 pages and 10,000 files with text, the numbers written down in architecture §11); the ten-people runs in `crates/bb-load-check/src/` and `web/app/e2e/concurrent/`; the new scenarios of `cargo xtask bench` (`web/tooling/bench/`: a new `documents-scenarios.ts`) on the budgets that exist; `web/app/e2e/m11-exit-demo.spec.ts`; the server tests of the steps the browser cannot show (the scanner of the tests, the fake S3-compatible store); the M11 parts of architecture §11; the release notes of 0.7.0.

## What is decided

- **Sample part 10,** made through the use cases (TEST-SAMPLE-DATA): *Handbook* with folders *Specs*, *Runbooks*, *Meeting notes* and *Old specs*; *Login flow* in *Website* mentioning WEB-142 and WEB-147, with seven versions by Ana and Ben; `wireframes.pdf` with words that stand only inside it, locked by Lea; a folder *Design* restricted to the *Design* group, which Ben is not in; *Release checklist* made from its ready-made page; a page in the trash; an issue in a project Ben has *No access* on, named in a page.
- **Ten people at once** (TEST-CONCURRENT, 30 minutes on each database as in every milestone): two people on one page (*Ask … to finish*, *Edit anyway*, *Compare and save*); a restore while somebody edits; a page moved while it is edited; two people locking one file; uploads of new versions while a file is locked and unlocked; a folder deleted while a page in it is edited; a restriction set while people read its folder. No text is lost; the invariants of architecture §11 hold (no lock row past its lease, no file lock past its 7 days, every version's file present).
- **The long run** of the release 0.7.0: two hours on each database, by hand at the exit on a quiet computer, with the backup in the middle (as since M9), the new scenarios included.
- **Speed** (PERF-BENCH, PERF-01) on 1 M issues, on the budgets that exist: `document-folder-of-a-big-project` (page), `document-page-with-forty-chips` (page), `document-versions` (page), `issue-page-with-documents` (page), `document-search-biggest-project` (search); written down: the text of the largest PDF the limits allow, a virus check of a 25 MiB file, a copy of a file to the fake S3-compatible store, `bugaboo files move` of the sample; the documents and editor chunks within PERF-04; WP-03's scenarios measured again. Measured by hand on a quiet computer when the lead says nothing else builds or tests.
- **The exit demo:** the eleven steps of the README, each a test titled by its number and plain sentence, with pictures in the four themes on computer and phone; step 7 with the scanner of the tests; step 8 with the fake S3-compatible store on the test server.

## Tasks

1. Write the acceptance tests below.
2. Sample part 10 and its share of the large dataset.
3. The ten-people runs of M11.
4. The scenarios of the benchmark; the measurement at the exit; the long run.
5. The exit demo as tests, with its pictures; the release notes of 0.7.0; the M11 part of architecture §11.

## Acceptance tests (write first)

- `doc_01_the_sample_has_documents_with_versions_a_restricted_folder_and_a_locked_file` (TEST-SAMPLE-DATA).
- The TEST-CONCURRENT cases above in `web/app/e2e/concurrent/documents.spec.ts` and their `bb-load-check` counterparts: `doc_07_ten_people_on_pages_lose_no_text`, `doc_02_a_restore_while_somebody_edits_asks_compare_and_save`, `doc_07_two_people_locking_one_file_get_one_lock`, `doc_08_a_folder_deleted_while_a_page_in_it_is_edited_keeps_the_text_as_a_draft`, `doc_03_a_restriction_set_under_load_leaks_nothing`.
- The PERF-BENCH scenarios above.
- Each step of the exit demo as a test of `m11-exit-demo.spec.ts`: *"1. Lea writes a page that mentions issues"*, *"2. Ben sees no chip for an issue he may not see"*, *"3. Ana and Lea edit one page"*, *"4. Lea compares two versions and restores one"*, *"5. Lea locks a file"*, *"6. Ana finds text inside a PDF"*, *"7. A file waits for its virus check"*, *"8. The files live in S3-compatible storage"*, *"9. The assistant answers from the handbook"*, *"10. A deleted folder comes back"*, *"11. Ana reaches her documents fast"*.

## Checks

TEST-SAMPLE-DATA, TEST-CONCURRENT, TEST-CONNECTIONS, PERF-BENCH, PERF-BUNDLE, META-SPEED, TEST-A11Y, TEST-VISUAL, THEME-ONLY.

## Docs to update

Architecture §11 (*Documents (M11, part 10)*, *The M11 exit demo on the sample*, the measurements on 1 M issues); the release notes of 0.7.0; `docs/compliance.md` if a measurement changes a promise.

## Review

Code review with the SSOT/DRY/ODR gate: the sample through the use cases only, one helper for each kind of wait in the browser tests (architecture §11), the budgets once in the bench budgets. A UX review of the pictures of the exit demo in the four themes, on computer and phone.

## Personal data

The sample's people are invented. The files of the sample are generated; nothing of a real person is in a page or a PDF.

## Depends on

Waves 1 to 3 merged and WP-18 pushed. Runs alone at its measurements and the long run: no other folder builds or tests meanwhile.
