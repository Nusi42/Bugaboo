# WP-12 — Document search

**Wave 2 · Folder / branch:** `bugaboo.win4` / `WIN4` · **Model:** Opus (the text index of two databases, hostile files read for their text)
**Features:** DOC-05 (owner). ADR-0016 amendment (WP-02); answer M11-Q9.

## Goal

*Search documents* finds words in the names of folders and documents, in the newest version of each page, and inside the newest version of PDF and plain-text files, in one project or in every project the reader sees. A hit never comes from a document the reader may not see. Quick search finds documents by name.

## Where

- **Owns:** the sources of the text index (ADR-0016, amendment M5) grow by *document name*, *page* and *file text*, each a row with its document (`bb-store` text index, both databases), migration **81** (`m0081_document_texts.rs`: the rows of documents, and the mark that rebuilds the index), the reader of the outbox for documents, reading the text of a file in the child process (`bugaboo preview` gains the work *text*: the bytes on standard input, plain text on standard output, the same limits, in the long lane), the read of *Search documents* in `crates/bb-app/src/documents/search.rs` and its route, documents in the sources of Quick search, the rebuild command and the large dataset's marker (`RULE_MIGRATION`).
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, `JobKind`, the child's works, `messages/en.json`.
- **Does not touch:** the search language of issues (documents are not in it, DOC-10), the screens (WP-17).

## What is decided

- **What is found** (M11-Q9, answered 2026-12-04): names of folders and documents, the newest version of each page (its Markdown as text, without marks), and the text of the newest version of a file whose real type is PDF or plain text, at most the first 1 MiB of text of a file (`FILE_TEXT_MAX_BYTES`). Words follow the rules of ADR-0016 (prepared in Rust, no stemming, a word with `*`). Older versions are not searched.
- **Where the text comes from:** the server never parses a file. The job `documents.read-text` gives the bytes to the child process, which reads the text of a PDF (with the PDF library of the previews, `hayro`, if it can give text; otherwise a library chosen and registered for it, asked first) or decodes a text file as UTF-8 (other encodings are not guessed), and stops at its limits; a file that is too big, too slow or broken has no text, and the server goes on. Only a *Clean* file (or *Unchecked* while the virus check is off) is read (WP-08). On Windows the child holds the rights of the server's account (M9-F161, accepted).
- **Sight:** the search adds WP-10's condition of documents to the same statement as the words, as issues do; a hit never comes from a hidden or restricted document, a document in the trash or a project kept from the reader. No total, only pages with `next_cursor`.
- **Order:** names that hold the words first, then the newest change, then the ID. A hit says where it was found (*in the name*, *in the page*, *in the file*) and shows a short piece of text around the first word, cut from the stored words of a source the reader sees.
- **Quick search** finds documents by the words of their names, among its other sources, with the same sight.
- **The index grows** with every page and file; its rebuild after migration 81 is the one store function of ADR-0016, decision 6.

## Tasks

1. Ask for a register entry if `hayro` cannot give the text of a PDF and another library is needed.
2. Write the acceptance tests below.
3. Migration 81 on both databases; the sources; the reader of the outbox.
4. The child's work *text* and the job.
5. The read and its route; Quick search.
6. ADR-0016 *Enforced by* lines; architecture §7 and §12; the rebuild marker.

## Acceptance tests (write first)

- `doc_05_a_word_inside_a_pdf_is_found` and `doc_05_a_word_inside_a_text_file_is_found` (both databases).
- `doc_05_a_hit_never_comes_from_a_restricted_or_hidden_document` (property test, with WP-10's random trees).
- `doc_05_only_the_newest_version_is_searched`.
- `doc_05_a_file_waiting_for_its_check_or_held_back_is_not_read`.
- `doc_05_a_pdf_bomb_costs_the_child_its_limits_and_the_text_only` (as `att_04_a_pdf_bomb_costs_the_child_its_memory_limit_and_the_preview_only`).
- `doc_05_the_text_of_a_file_stops_at_its_limit`.
- `doc_05_the_same_documents_in_the_same_order_on_both_databases` (ARCH-DB-PARITY).
- `doc_05_quick_search_finds_a_document_by_its_name`.
- PERF-N1: a page of forty hits makes as many statements as a page of five.

## Checks

SEC-MATRIX (the `search` entry point with a hidden document), ARCH-DB-PARITY, DATA-MIGRATIONS, TEST-UPLOADS (the child's new work), PERF-N1, ARCH-NO-COUNTERS, DEP-REGISTER (if a library is added).

## Docs to update

ADR-0016 amendment; architecture §7 (the sources), §12 (a hostile file read for its text); user docs come with the screen (WP-17).

## Review

Code review with the SSOT/DRY/ODR gate: one index, one way to prepare words, one condition of sight. Security review: the child's new work, a hit from a hidden source, the piece of text shown.

## Personal data

The index holds the words of pages and files, as it holds the words of comments; it goes with its document.

## Depends on

WP-06 merged, WP-08 merged (the check state of a file). Rebases onto WP-10. WP-14 and WP-17 read through it.
