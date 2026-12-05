# WP-08 — Checking files for viruses

**Wave 1 · Folder / branch:** `bugaboo.win4` / `WIN4` · **Model:** Opus (files from strangers, a network protocol, fail closed)
**Features:** ATT-05 (owner). ADR-0052 (WP-02), ADR-0032; answer M11-Q11.

## Goal

An organization that runs ClamAV can have every new file checked before anybody gets it. Until the check says the file is clean it is *Waiting for its check*: nobody can download it and it gets no preview. A file found harmful is *Held back* for good, and the people who need to know are told. When the scanner does not answer, files wait; nothing gets through unchecked.

## Where

- **Owns:** the scan step of the port in `bb-app` (`FileStore` and the uploads: a file becomes given only after its check), the client of the ClamAV daemon in `crates/bb-files/src/scan.rs` (new: `INSTREAM` over TCP or a Unix socket, written here, no library), the job `files.check` (long lane, ADR-0017), migration **76** (`m0076_file_check.rs`: the check state of a stored file, when and by which scanner answer), the organization setting *Virus check* (`files.virus-check`: off, or the daemon's address) in the settings registry, the status page's line, the security log entries, the notifications to the person who added the file and to administrators, the states on the *Files* block of an issue (`web/app/src/features/files/`), the fake scanner in `bb-testing`.
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, the settings catalogue, `JobKind`, `messages/en.json`.
- **Does not touch:** the second store (WP-09; the check works on the port, so both get it), document screens (WP-16 shows the states on a document file).

## What is decided

- **Off at the start** (M11-Q11, answered 2026-12-04). When an administrator sets the daemon's address, *Check now* tries it and says whether it answered and which version it reports; the setting is saved only when it answered.
- **One state per stored file:** *Unchecked* (stored before the check was on), *Waiting for its check*, *Clean*, *Held back*. The state belongs to the stored content (its SHA-256), so a second upload of a held-back file is held back at once, and a clean one is not checked again for the same scanner version. A file is given (download, preview, the text read for search) only when it is *Clean*, or *Unchecked* while the check is off.
- **Fail closed:** a daemon that does not answer, answers late (a named limit) or answers with anything but clean or found leaves the file waiting; the job tries again after a wait that doubles up to an hour; the status page and a notice to administrators say how many files wait and why. Switching the check off lets waiting files through only after an administrator confirms with that number in the question.
- ***Held back*:** nobody can download it, not even an administrator, and it has no preview; the person who added it is told on the file and by a notification; administrators get a notification; the security log records the file's document or issue, the name the scanner gave and when. An administrator may delete it (it goes as an attachment or a version goes); it is not deleted by itself.
- **Files stored before:** when the check is switched on, a job checks every *Unchecked* stored file once, a step at a time, in the quiet hour; they stay given while they wait (they were given before).
- **The protocol:** `zINSTREAM` with chunks of at most the daemon's stream limit, `zVERSION` for *Check now*; the answer is read with a size limit; the connection has a time limit; a Unix socket only on Linux. Written once in `bb-files`, with a test against a fake daemon that speaks the protocol and one that hangs.

## Tasks

1. Write the acceptance tests below.
2. Migration 77 on both databases; the state of a stored file.
3. The scan step in the port and every path that gives a file (download, preview, text for search later).
4. The daemon's client and the fake; the job and its retries.
5. The setting, *Check now*, the status page, notifications, the security log; the states on the *Files* block of an issue.
6. ADR-0052 and ADR-0032 *Enforced by* lines; architecture §12 (the threats); the user docs of files and of the settings.

## Acceptance tests (write first)

- `att_05_a_file_is_given_to_nobody_before_its_check` (download, preview and signed link, both databases).
- `att_05_the_eicar_test_string_is_held_back_and_its_person_and_the_administrators_are_told`.
- `att_05_a_scanner_that_does_not_answer_holds_the_file_and_the_status_page_says_so`.
- `att_05_a_second_upload_of_held_back_content_is_held_back_at_once`.
- `att_05_switching_the_check_off_lets_waiting_files_through_only_when_confirmed`.
- `att_05_files_stored_before_are_checked_once_when_the_check_is_switched_on`.
- `att_05_the_client_reads_a_bounded_answer_and_stops_at_its_time_limit` (the fake that hangs, the fake that talks too much).
- e2e `att_05 a file waits for its check and then shows its preview` (the *Files* block of an issue, computer and phone).
- SEC-MATRIX: the setting and *Check now* for every starting role and an access key.

## Checks

TEST-UPLOADS (grown), DATA-MIGRATIONS, DATA-MARKS, ARCH-DB-PARITY, ARCH-SETTINGS, ARCH-EVENTS, ARCH-DEPS (`bb-app` never imports `bb-files`), SEC-MATRIX, SEC-PATTERNS, TXT-TERMS.

## Docs to update

ADR-0052, ADR-0032 amendment; architecture §6 (the scanner beside the server), §12; user docs: files on issues, *Organization settings › Virus check*.

## Review

Code review with the SSOT/DRY/ODR gate: one place that decides whether a file may be given, used by every path. Security review: every way a file leaves the server before its check; a hostile answer of the daemon; the time limit.

## Personal data

The security log names the person who added a held-back file (as for other entries of the log). A file's check state holds no personal data.

## Depends on

WP-02 merged (ADR-0052, the answer). WP-12 reads only *Clean* files; WP-16 shows the states on a document's file.
