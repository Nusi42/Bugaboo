# ADR-0016: Full-text search inside the database

Status: **Accepted** · 2026-10-04

## Context

Text search must respect permissions and work on both databases at the scale target.

## Decision

Use **SQLite FTS5** and **PostgreSQL text search** (tsvector with GIN index) behind one port. The search compiler adds the text condition to the same SQL query as the permission predicates. Index updates come from the outbox.

## Consequences

- No second index to secure, back up or rebuild separately.
- Ranking quality is good, not perfect; acceptable for 1.0.

## Alternatives considered

- **tantivy or an external search server:** better ranking, but permission filtering outside SQL and another store to protect. Rejected for 1.0.

## Amendment M5: words, what is indexed, the order of results

The M5 proposals (M5-Q5, Q6) were accepted. Decided:

1. **No stemming, the same on both databases.** Texts are made comparable once, in Rust: lower case, Unicode NFC, split into words by one rule (`bb-core`). No letter is changed into another (requirement: the text handling is UTF-8 clean): an accent stays and `ß` stays `ß`, so *müller* finds *Müller*, written as one character or as two, and *Muller* and *Mueller* do not. The databases only store and match the words Rust prepared, and both find the same issues: the FTS5 table has the tokenizer `ascii`, which cuts only at the spaces between the stored words (a prepared word holds nothing but letters, numbers and marks, and the tokenizer changes nothing outside ASCII; `unicode61` was tried and folds `ς` into `σ` and a combining iota into `ι`, and drops letters such as `ⓐ`, so it is not used), and the `tsvector` of PostgreSQL is made from the stored words split at spaces and matched with quoted lexemes, so no parser of the locale decides what a word is. German and English text behave alike. A word ending in `*` matches every word that starts with it; at least two letters stand before the `*` (a search limit, architecture §7).

   **A word has at most 255 bytes** (`MAX_WORD_BYTES` in `bb-core`). A real word is never that long, and a longer run (a line of Chinese text without a stop, a hash) is not what anybody searches for; PostgreSQL refuses a word of 2047 bytes or more, and one such word in a comment would stop the whole text from being stored. So a longer run is left out when a text is stored (the other words of the text stay, and the text is stored), and a longer word typed in a search is refused by the checker with a message (the same checker in the browser and on the server; it counts the lower-cased word as typed, in bytes). One edge: NFC can make a word that passed the checker longer (a letter that takes apart into more bytes; the most is a few times as long, far below the limit of PostgreSQL, a test proves it). Such a word is looked up as it is, and because the index never keeps a word that long it is found nowhere; an issue must have every word of a search, so that search finds nothing. The port does the same for a caller that did not run the checker, and no word of that length reaches a database.

   Two steps, each with one rule. The checker of the search language decides on the text as typed (lower case, split, no NFC): how many words a `contains` has and how many letters stand before a `*`, so the browser and the server answer alike. The words that are stored and looked up come from the whole text put into NFC first and then split. The NFC step is behind the feature `canonical-text` of `bb-core`, which the store switches on, because its tables are too large for the search module of the browser, which never prepares a word for the index. A start that NFC shortens below two letters (a syllable written as two jamo and typed with `*`) passes the checker and is looked up as the whole word.
2. **What is indexed:** the title, the description, each comment, the names of attached files, and the own long-text fields. Each text is a row of its own with its source (title, description, a comment, a file, a field), so the search can leave out every source the reader may not see: a field they may not read, a comment or a file on an issue they do not see. A hit never comes from a hidden text.
3. **`contains` on its own** searches the title, the description, the comments and the names of attached files (M5-Q6); `<field> contains "…"` searches one long-text field, only if the reader may read it. What is inside a file is not searched.
4. **All the words of a `contains`** must be found in the issue, each in any of the texts searched (the lead, from the review of M5 WP-05): `contains "login error"` finds an issue with *login* in its title and *error* in a comment. One `contains` holds a limited number of words (a search limit, architecture §7), so the statement stays bounded.
5. **The order of results** when a search has text and no `sort by`: issues whose title has the words first, then the newest, then the Issue ID. The words that decide it are those of the first `contains` on its own that every found issue must meet (not one inside `or` or `not`); a search without such a `contains` is ordered newest first (the lead, from the review of M5 WP-04).
6. **The index is a reader of the outbox** (ADR-0007): it keeps its place, catches up after a restart, and `bugaboo search-index rebuild` can make it again from the stored texts. When the rule that prepares a text changes, a migration empties the index and puts a mark on the place of the reader (migration 25, `REBUILD_WANTED`). The server then, beside the jobs, takes the head of the outbox, makes the rows of every issue again a page and a transaction at a time, and puts the reader at that head. Until it has finished, the index is empty or partial and a search finds less; the jobs do not wait, and the reader reads no event until the rebuild is done, then reads what came after the head. The start of the server, `bugaboo search-index rebuild` and the program that makes the large sample organization all use that one store function (take the head, make the rows page by page, move the reader to the head, only forward, so a reader that has gone past the head by itself stays where it is). Like the other commands that look after an installation, the command migrates nothing: it stops with a sentence when the data is older than the program, because an index made under the old rule would be emptied again by the migration at the next start. A benchmark dataset carries a marker with the number of the migration that last changed the rule (`RULE_MIGRATION`): the program that makes the dataset builds its index and writes the marker, and `cargo xtask bench` builds the index again with the command when the marker is older or missing.

   Two servers on one database both rebuild when both start while the mark is set. That is correct and only costs the work twice: each page is one transaction under the advisory lock of the index, the rows of an issue are replaced by what the stored texts say at that moment, so the second pass writes the same rows or newer ones; both take the head before they read, and the reader only moves forward. A lock for the whole rebuild is not taken, because it would hold a connection for as long as the data is large. If the rebuild fails the worker tries again after a wait that doubles up to a minute, and a rebuild task that panics is logged and started again.

Enforced by: ARCH-DB-PARITY (the same issues in the same order on both databases), SEC-MATRIX (the `search` entry point with a hidden field, comment and file), and the tests of M5 WP-05.

## Enforced by

SEC-MATRIX (search entry point), ARCH-DB-PARITY (see `tools/checks/catalog.toml`).

## Amendment (2026-12-04, documents)

The maintainer took the recommendation of M11-Q9 of [the M11 plan](../milestones/M11/README.md). *Search documents* ([ADR-0051](0051-documents.md), decision 13) uses the same index, the same rules of words and the same port. Decided:

1. **What is indexed:** the names of folders and documents, the newest version of each page (its Markdown as words, without its marks), and the text of the newest version of a file whose real type is PDF or plain text. Each is a row of its own with its source (*name*, *page*, *file*), so a hit says where it was found. Older versions are not searched. The text of a file is at most its first 1 MiB (`FILE_TEXT_MAX_BYTES`); the text of a scanned PDF (pictures of text) and of Office files is not read (DOC-05, M11-Q15).
2. **The text of a file is read in the child process.** Reading a PDF is parsing a hostile file, so the server never does it: the job `documents.read-text` (long lane) gives the bytes to the child of the previews (`bugaboo preview`, its limits on memory and time, ADR-0032 §4), which gives back the text of a PDF or decodes a text file as UTF-8 (other encodings are not guessed); a file that is too big, too slow or broken has no text, and the server goes on. Only a file that may be given is read ([ADR-0052](0052-virus-checks-and-s3-compatible-storage.md), decision 3). On Windows the child holds the rights of the server's account; the accepted risk of M9-F161 (architecture §12, *Accepted risks*) covers reading the text too.
3. **Sight in the same statement.** The search adds the one condition of sight of documents (ADR-0051, decision 7) to the statement of the words, as it adds the sight of issues: a hit never comes from a hidden or restricted document, from a document in the trash, or from a project the reader may not see. No total; pages with `next_cursor`.
4. **Order and words:** names that hold the words first, then the newest change, then the ID. The words follow decision 1 of the amendment M5 (no stemming, a word with `*`). The search language of issues does not find documents; that is DOC-10. Quick search finds documents by the words of their names, with the same sight.
5. **The rebuild** is the one rebuild of decision 6 of the amendment M5, which makes the rows of documents again with those of issues.

Enforced by (additional): SEC-MATRIX (the entry point of *Search documents* with a restricted and a hidden document; `doc_05_a_hit_never_comes_from_a_restricted_or_hidden_document`), ARCH-DB-PARITY (the same documents in the same order on both databases; `doc_05_the_same_documents_in_the_same_order_on_both_databases`), ARCH-NO-COUNTERS, TEST-UPLOADS (a PDF bomb costs the child its limits and the text only; `doc_05_a_pdf_bomb_costs_the_child_its_limits_and_the_text_only`, `doc_05_the_text_of_a_file_stops_at_its_limit`), PERF-N1 (`perf_05_a_page_of_forty_documents_found_runs_as_many_statements_as_five`); the tests `doc_05_a_word_inside_a_pdf_is_found`, `doc_05_a_word_inside_a_text_file_is_found`, `doc_05_only_the_newest_version_is_searched`, `doc_05_a_file_waiting_for_its_check_or_held_back_is_not_read` and `doc_05_quick_search_finds_a_document_by_its_name` (both databases).

Built (DOC-05): the rows of folders and documents in the table of the index, the text of files in `file_text`, and the mark of the rebuild are migration 81 (`RULE_MIGRATION`); the text of a PDF is read by `hayro`, the PDF library of the previews, so no library was added.
