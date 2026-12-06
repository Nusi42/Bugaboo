# WP-11 — Links, mentions, following and ready-made pages

**Wave 2 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (links that must not tell of what the reader cannot see, notifications, a settings list)
**Features:** DOC-04 (owner), DOC-06 (owner); ISS-07 (follow documents), CF-08 (own fields on documents), ISS-05 and NTF-01 (mentions in pages). ADR-0051 (WP-02), ADR-0033; answers M11-Q5, Q6, Q13.

## Goal

A page that names `WEB-142` is linked to that issue, and anybody who may change both ends can link a document to an issue by hand. The issue shows its *Documents*, the page its *Related issues*, each only where the reader may open the other end. A mention in a page tells the person, and people can follow a document. Own fields work on documents. New pages start from ready-made pages that the organization changes in the screens.

## Where

- **Owns:** links in `crates/bb-app/src/documents/links.rs` (new; *Mentioned in* worked out from the newest version of a page when it is saved, and links by hand), the issue's *Documents* read, the chips of a page through the read of `bb-markdown`'s tokens that exists, mentions in a page through the mentions of comments (`bb-app` mentions, ADR-0033), following a document through the follows of issues, own fields on documents (the field catalogue's kinds gain *documents*, ADR-0006, with values in `field_value` under the kind `document`), ready-made pages in `crates/bb-core/src/document/ready_made.rs` (the four starting ones as data) and `bb-app` (change, add, remove), migration **80** (`m0080_document_links.rs`: `document_issue_link`, `document_follow`, `ready_made_page`), their routes.
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, the field catalogue's kinds, the notification kinds, `KEEP_KINDS`, `messages/en.json`.
- **Does not touch:** the screens (WP-15), the text index (WP-12).

## What is decided

- **Two kinds of link** (M11-Q5, answered 2026-12-04): *Mentioned in* (made and removed by the server when the newest version of a page names or stops naming the issue; at most 200 issues per page, the rest stay chips without a link) and a link by hand (*Link a document*, *Link an issue*; needs *Change documents* on the document or the right to change the issue, and sight of both). A file has only links by hand.
- **Sight of both ends:** the issue's *Documents* lists only documents the reader may see (WP-10's rule), the page's *Related issues* only issues the reader sees (the search's condition), with no count of the others. A document in the trash shows its links to nobody and gets them back with its restore.
- **Chips** are resolved per reader, in one read for a page (PERF-N1): status and title of each issue the reader sees, plain text for the others.
- **Mentions** in a page tell the mentioned person (in-app and by e-mail as their settings say), only if they may see the page; a page saved again with the same mention does not tell again. **Following** a document tells of each new version and each rename or move, batched per document as for issues; the person who made the page follows it from the start, as for issues. Both follow *Short e-mails* (ADR-0033).
- **Own fields on documents** (M11-Q13, answered 2026-12-04): a field may be made for documents with the field types and permissions that exist; values are set on a page or file under its version check, are not versioned with the page, and are not searched in M11.
- **Ready-made pages** (M11-Q6, answered 2026-12-04): the organization's list, at the start *Specification*, *Runbook*, *Meeting notes* and *Release checklist*, as data written once (`READY_MADE_PAGES`), copied into the organization once, by the first start of 0.7.0, also for organizations that exist (migration 80 makes the tables only). People with *Change organization settings* change, add and remove them; *New page* offers them and an empty page; a page made from one is a copy. A ready-made page is Markdown under the same editor and the same lock as a page.

## Tasks

1. Write the acceptance tests below.
2. Migration 80 on both databases; marks and person links.
3. Links: *Mentioned in* on save; links by hand; the reads of both blocks.
4. Chips of a page; mentions and following through the code that exists for issues.
5. Own fields on documents.
6. Ready-made pages: the data, the copy at the upgrade, the routes.
7. Architecture §7, §12; ADR-0051 and ADR-0033 *Enforced by* lines.

## Acceptance tests (write first)

- `doc_04_a_page_that_names_an_issue_is_linked_to_it_and_unlinked_when_it_stops` (both databases).
- `doc_04_a_link_by_hand_needs_the_right_to_change_one_end_and_sight_of_both`.
- `doc_04_a_chip_shows_only_an_issue_the_reader_sees` (property test with hidden projects; SEC-MATRIX names it).
- `doc_04_an_issues_documents_list_only_documents_the_reader_may_see_and_count_nothing`.
- `doc_04_a_document_in_the_trash_shows_its_links_to_nobody`.
- `iss_05_a_mention_in_a_page_tells_the_person_once_if_they_may_see_the_page`.
- `iss_07_a_follower_of_a_document_hears_of_a_new_version_batched`.
- `cf_08_own_fields_on_documents_follow_field_permissions`.
- `doc_06_the_four_ready_made_pages_are_there_after_the_upgrade_and_can_be_changed_by_an_administrator`.
- `doc_06_a_page_made_from_a_ready_made_page_is_a_copy`.
- PERF-N1: a page with forty chips and an issue with forty documents make a fixed number of statements.

## Checks

SEC-MATRIX, ARCH-NO-COUNTERS, ARCH-AUTHZ-ONLY, ARCH-PERSON-REF, DATA-MIGRATIONS, DATA-MARKS, ARCH-DB-PARITY, ARCH-EVENTS, ARCH-VERSIONED, PERF-N1, TXT-TERMS.

## Docs to update

Architecture §7 and §12; ADR-0051, ADR-0033 and ADR-0006 amendments; the feature list's DOC-06 wording (WP-02 writes it).

## Review

Code review with the SSOT/DRY/ODR gate: mentions, follows and own fields through the code of issues and comments, not a copy; the ready-made pages as one list of data. Security review: a link, a chip and a notification each tell nothing more than the reader sees. Privacy review: mentions and following.

## Personal data

A follow names its person (deleted at *Remove a person*); a mention names a person in a page's text (content written by people, as in comments); a link by hand records who made it (an event).

## Depends on

WP-06 merged; rebases onto WP-10 if it lands first, or WP-10 rebases onto it.
