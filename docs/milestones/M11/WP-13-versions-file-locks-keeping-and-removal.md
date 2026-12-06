# WP-13 — Versions compared and restored, file locks, keeping and removal

**Wave 2 · Folder / branch:** `bugaboo.win5` / `WIN5` · **Model:** Opus (keep rules, removal of a person, locks with a time limit)
**Features:** DOC-02 (owner), DOC-07 (owner), DOC-08 (owner). ADR-0051 (WP-02), ADR-0019, ADR-0044, ADR-0045; answers M11-Q3, Q7, Q8. Follow-ups M10-F212, F213, F215.

## Goal

Two versions of a page can be compared word by word, two versions of a file side by side, and *Restore* makes a new version from an old one. One version can be deleted for good when it holds something that must go. A file can be locked while someone works on it outside Bugaboo. Documents in the trash and documents past their keep period follow the keep rules, and documents take part in *Download my data* and *Remove a person*.

## Where

- **Owns:** compare and restore in `crates/bb-app/src/documents/versions.rs` (the words of two page versions through the comparison of *Show changes*, M3-F54; two file versions as their previews and facts), *Delete this version* with *Manage versions*, file locks in `crates/bb-app/src/documents/file_lock.rs`, migration **82** (`m0082_file_locks_and_keeping.rs`: `document_file_lock`, the keep period of a project's documents), the job that ends file locks after 7 days, the rows of `KEEP_KINDS` (the trash of documents; the keep period of documents in the group *Deleted by an administrator*), the project setting of the keep period, documents in the plan and the change of *Remove a person* and in *Download my data*.
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, `KEEP_KINDS`, `JobKind`, the settings catalogue, the removal's change and plan, the walk of a person's data, `messages/en.json`.
- **Does not touch:** the screens (WP-16), page edit locks (WP-06, which uses ADR-0019 as it is).

## What is decided

- **Compare** (M11-Q8, answered 2026-12-04): two versions of a page give the words that one has and the other has not, by the one comparison that exists; two versions of a file give each one's preview, name, size, type, author and time (a text file's words compared as a page's). Both versions must be seen by the reader (WP-10).
- **Restore** makes a new version with the old content and the change note "Restored from version 5" (a message with the number), by the person who restores, under the page's edit lock for a page; nothing is lost.
- ***Delete this version*** needs *Manage versions*: never the newest version, never inside the project's keep period; it deletes the version and its events' copies of the content in one change (ADR-0045, decision 4), and the file when nothing else points at it; the security log records who and which document, the event of the deletion the number of the version, neither of them the content.
- **File locks** (M11-Q7, answered 2026-12-04): *Lock for editing* needs *Change documents*; one lock per file; it holds until its holder uploads a new version (with *Keep it locked*) or unlocks, or 7 days (`FILE_LOCK_DAYS`), after which a daily job ends it and tells the holder. While it holds, only the holder uploads, renames, moves or deletes the file. *Ask … to finish* works as for pages. A person with *Delete documents* may unlock the lock of another person: the holder is told and the security log records it. A lock ends at *Switch off* and *Remove a person*. A lock is a record with a version; two people locking at once give one lock and one refusal.
- **Keeping** (M11-Q3, answered 2026-12-04): the trash of documents is a row of the group *Deleted by itself* (30 days at the start, as issues); documents are business records, a row of the group *Deleted by an administrator* with the organization's keep period (*none* at the start, ADR-0045, amendment 2026-12-04), which a project may lengthen (never shorten, the setting's floor is the organization's). Nothing of a project's documents is deleted for good inside its keep period: not by the trash's purge (the document stays in the trash, hidden, as an issue with time entries does, M9-Q1), not by *Delete this version*. After it, an administrator sees how many and uses *Delete them*.
- **Removal and download** (ADR-0044): a removed person's versions, links and ready-made pages stay with *Former user*; their follows and file locks go; the plan of the removal says what stays of a record it deletes (M10-F215) and names documents in it; a check that the parts of a deleted record go with it reads the kinds, their parts and the module that deletes them from one place (M10-F213). *Download my data* holds the versions a person wrote and their change notes, and its pages give each column of a field stored in several columns its own title (M10-F212).

## Tasks

1. Write the acceptance tests below.
2. Migration 82 on both databases; marks and person links.
3. Compare and restore; *Delete this version*.
4. File locks and their job.
5. The keep rows, the project setting, the purge that skips what is inside the keep period, *Delete them* for documents.
6. Removal (the plan, the change, M10-F213 and F215) and *Download my data* (M10-F212).
7. Architecture §7, §12 and *Personal data in M11*; ADR-0051, ADR-0044 and ADR-0045 *Enforced by* lines.

## Acceptance tests (write first)

- `doc_02_two_page_versions_compare_word_by_word` and `doc_02_two_file_versions_compare_side_by_side` (both databases).
- `doc_02_restore_makes_a_new_version_and_loses_nothing`.
- `doc_02_delete_this_version_needs_manage_versions_and_never_takes_the_newest`.
- `doc_02_a_deleted_version_takes_its_content_out_of_the_events_and_the_log_names_no_content`.
- `doc_07_only_the_holder_of_a_file_lock_uploads_renames_moves_or_deletes_the_file`.
- `doc_07_two_people_locking_one_file_at_once_get_one_lock_and_one_refusal`.
- `doc_07_a_file_lock_ends_after_seven_days_and_tells_its_holder`.
- `doc_07_unlocking_the_lock_of_another_person_tells_them_and_is_logged`.
- `doc_08_nothing_inside_a_projects_keep_period_is_deleted_for_good` (the purge of the trash, *Delete this version*).
- `doc_08_a_project_may_lengthen_the_keep_period_and_not_shorten_it`.
- `doc_08_an_administrator_deletes_documents_past_their_period_with_delete_them` (the security log names whose documents went, the event of each deletion how many).
- `priv_04_removal_keeps_documents_as_former_user_and_ends_follows_and_file_locks`.
- `priv_04_the_removal_plan_names_what_stays_of_a_record_it_deletes` (M10-F215).
- `priv_04_every_part_of_a_deleted_kind_goes_with_it` (M10-F213: the check over the one list).
- `priv_03_download_my_data_holds_the_versions_and_change_notes_a_person_wrote` and the column titles (M10-F212).
- TEST-EDIT-LOCKS: a page restored while somebody edits it gives *Compare and save*.

## Checks

DATA-MIGRATIONS, DATA-MARKS, ARCH-DB-PARITY, ARCH-EVENTS, ARCH-VERSIONED, ARCH-SETTINGS, ARCH-PERMS, SEC-MATRIX, TEST-EDIT-LOCKS, PERF-N1, DOC-GENERATED (the keep table of the user docs).

## Docs to update

ADR-0044 and ADR-0045 amendments; architecture §7, §12 and *Personal data in M11*; the generated keep table and personal-data list; the follow-up rows M10-F212, F213, F215.

## Review

Code review with the SSOT/DRY/ODR gate: compare through the one comparison, deleting through the one helper of keep rules and the one *Delete them*, removal through the one plan. Privacy review: keeping, removal, *Download my data*, a deleted version.

## Personal data

A file lock names its holder and when (deleted when it ends); versions name their authors; the keep period is a setting. *Personal data in M11* lists each.

## Depends on

WP-06 merged; rebases onto WP-10.
