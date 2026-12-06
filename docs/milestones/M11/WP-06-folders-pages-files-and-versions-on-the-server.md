# WP-06 — Folders, pages, files and versions on the server

**Wave 1 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (a new record with its tables, permissions, edit locks, files from people)
**Features:** DOC-01, DOC-02, DOC-07, DOC-08 on the server (the screens are WP-15's and WP-16's). ADR-0051 (WP-02), ADR-0019, ADR-0032; answers M11-Q2, Q4, Q8.

## Goal

Each project has *Documents*: folders nested to any depth, pages written in Bugaboo and uploaded files. Every save of a page and every upload of a file makes a version with its author, time and change note. A page is saved under its edit lock, as an issue's description is. Documents are moved and renamed inside their project, deleted to the trash and restored. Every read and change checks the four new permissions in the project.

## Where

- **Owns:** `crates/bb-core/src/document.rs` (new: folder, document of kind *page* or *file*, version, the random ID of the address, names and limits), `crates/bb-app/src/documents/**` (new: make, rename, move, save a page, upload a version of a file, read a folder, a document and its versions, delete to the trash, restore), `crates/bb-store/src/documents.rs` (new), migration **75** (`m0075_documents.rs`: `document_folder`, `document`, `document_version`), `crates/bb-api/src/api/documents.rs` (new), the four permissions in `crates/bb-policy/src/catalogue.rs` (topic *Documents*), the page as a record of the editing code (`bb-app::editing`, `LONG_TEXT_ROUTES`), the person links and keep rows (`KEEP_KINDS`), the walk of a person's data (the document part only), the starting roles' table (generated, `cargo xtask gen roles`).
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, `catalogue.rs`, `KEEP_KINDS`, the editable records, the walk of a person's data, `messages/en.json`.
- **Does not touch:** restricted documents (WP-10), links and chips (WP-11), the text index (WP-12), compare, restore of a version, file locks and the keep period (WP-13), any screen.

## What is decided

- **Folders and documents** (ADR-0051): a folder belongs to one project and to at most one parent folder; a document belongs to one folder (or the project's top). Names are unique among their siblings, compared as the names of fields are. Depth has no fixed limit, but a move that would put a folder inside itself is refused. A project has at most `DOCUMENTS_PER_PROJECT_MAX` documents outside the trash (a named constant, counted inside the change under its lock), and a folder at most 1,000 children, so a folder's read is one page.
- **The address** (M11-Q4, answered 2026-12-04): each document and folder has a random short ID (no counting, PRIV-13), and its address is `/p/<project>/docs/<id>/<name>`; only the ID counts, so a rename and a move keep every link.
- **Pages** are Markdown (ADR-0011), rendered by `bb-markdown` on the server with the organization's image hosts; the answer holds the HTML (`x-safe-html`). A page is long text of the editing code: a kind of record that `bb-app` owns (`editing/records`, `editing/conflict.rs`), with the part `page`; it is saved only through its route in `LONG_TEXT_ROUTES` with its version and lock token; drafts, *Ask … to finish*, *Edit anyway* and *Compare and save* need no new code. A new page may be made with a text, like a new issue.
- **Files** are files of `bb-files` (ADR-0032): the same upload in parts, limits (the project's and the organization's), type check, signed links that check the document again on every download, previews in the child process. A new version of a file is a new upload pointing at the same document. The clean-up keeps a file while any version points at it.
- **Versions** (M11-Q8, answered 2026-12-04): each save of a page and each upload of a file makes one, with the author (no reference to the person, PRIV-04, as *Last changed by*), the time and a change note of at most 500 characters (optional). A draft is not a version. The newest version is the document's; the list of versions is a page by time.
- **Permissions** (M11-Q2, answered 2026-12-04): *See documents*, *Change documents*, *Delete documents*, *Manage versions*, each counting in the project where the document is and inherited down the tree like the others (ADR-0025). Routes say which they need; ARCH-PERMS holds them. Restriction to groups comes in WP-10 and narrows these.
- **Trash:** deleting a folder puts it and everything in it into the trash in one change, with *Undo*; restoring the folder restores what was deleted with it, not what was deleted before. The trash of documents purges by itself after its period (a row of `KEEP_KINDS`; the keep period of a project is WP-13's).
- **Events** (ADR-0007): made, renamed, moved, a new version, deleted, restored; each with its version check.
- **No AI yet:** the routes take a session or an access key with its kinds as other routes do; the tools come in WP-14.

## Tasks

1. Write the acceptance tests below.
2. The record and its rules in `bb-core`; migration 76 on both databases; marks and person links.
3. The use cases and routes; the page in the editing code; files through `bb-files`.
4. The four permissions with their sentences and starting roles; the generated tables.
5. The trash; the keep row; the walk of a person's data.
6. Architecture §7 (*Storage types*, the data model), §12; ADR-0051 *Enforced by* lines; ADR-0025 amendment (the four permissions).

## Acceptance tests (write first)

- `doc_01_a_project_has_folders_pages_and_files_nested_to_any_depth` (both databases).
- `doc_01_names_are_unique_among_siblings_and_a_folder_cannot_move_into_itself`.
- `doc_01_a_document_keeps_its_address_through_a_rename_and_a_move`.
- `doc_01_the_limits_of_a_project_and_a_folder_are_counted_inside_the_change`.
- `doc_02_every_save_of_a_page_and_upload_of_a_file_makes_a_version_with_its_author_time_and_note`.
- `doc_02_a_draft_is_not_a_version`.
- `doc_07_a_page_is_saved_only_under_its_edit_lock` (ARCH-VERSIONED: the route in `LONG_TEXT_ROUTES`) and the edit-lock scenarios of TEST-EDIT-LOCKS for a page (two people, *Ask … to finish*, *Edit anyway*, a stale save).
- `doc_01_a_download_checks_the_document_again` (a link kept after *See documents* was taken away stops working).
- `doc_08_a_deleted_folder_goes_to_the_trash_with_what_it_holds_and_comes_back_whole`.
- `doc_08_restoring_a_folder_brings_back_only_what_was_deleted_with_it`.
- `doc_03_every_document_route_needs_its_permission` (one row per route and starting role: SEC-MATRIX).
- PERF-N1: a folder of forty documents makes as many statements as a folder of five; a page with its versions a fixed number.
- `priv_03_download_my_data_holds_the_versions_and_change_notes_a_person_wrote` (the part of the walk).

## Checks

DATA-MIGRATIONS, DATA-MARKS, ARCH-DB-PARITY, ARCH-EVENTS, ARCH-VERSIONED, ARCH-PERMS, ARCH-PERSON-REF, ARCH-NO-COUNTERS, ARCH-API-FREEZE, ARCH-LOCK-ORDER, SEC-MATRIX, TEST-UPLOADS, TEST-EDIT-LOCKS, PERF-N1, SEC-RICHTEXT, TXT-TERMS.

## Docs to update

Architecture §7 and §12; ADR-0051; ADR-0025 amendment; the generated tables of permissions; the generated personal-data list. The user docs come with the screens (WP-15, WP-16).

## Review

Code review with the SSOT/DRY/ODR gate: files through the one upload and download of `bb-files`, the page through the one editing code, the permissions from the one catalogue, the trash with the one trash of issues where it can be shared. Security review: every route for a person without the permission and for an access key; a download after the permission went; a file name and a page with hostile text.

## Personal data

A version names its author and holds what they wrote (content written by a person, marked so). Documents are business records (ADR-0045): kept until deleted, with *Former user* after *Remove a person* (WP-13 finishes the removal).

## Depends on

WP-02 merged (ADR-0051, the answers). WP-10, WP-11, WP-12 and WP-13 start from it.
