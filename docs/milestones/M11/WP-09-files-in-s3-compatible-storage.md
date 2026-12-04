# WP-09 — Files in S3-compatible storage

**Wave 1 · Folder / branch:** `bugaboo.win5` / `WIN5` · **Model:** Opus (a new dependency, a second adapter of a port, backups and their restore)
**Features:** ATT-06 (owner). ADR-0052 (WP-02), ADR-0032, ADR-0046; answer M11-Q12.

## Goal

An organization can keep its files (attachments, document versions, previews) in S3-compatible storage instead of the data folder. Everything that works with files works the same with either store. `bugaboo files move` brings the files from one store to the other and checks every one. A backup still holds every file, so a restore needs nothing else.

## Where

- **Owns:** a second adapter of the port `FileStore` in `crates/bb-files/src/s3.rs` (new), on the library of M11-Q12 (recommended: `object_store`) with its register entry; the one suite of the port in `bb-files` run against both adapters; the fake S3-compatible server in `bb-testing` (the few calls the adapter makes, in memory); the settings *File storage* (`files.store`: *This computer* or *S3-compatible storage* with its address, bucket, region, a prefix and the key, the secret encrypted with the master key, SEC-16) in `bugaboo.toml` and the settings registry; the command `bugaboo files move --to <store>` in `bb-server`; the backup's and the restore's handling of files (ADR-0046); the status page's line; migration **77** only if a column must say where a file is during a move.
- **Does not touch:** the scan step (WP-08, on the port), what a file is (ADR-0032), any document code.

## What is decided

- **The port stays the one boundary** (ADR-0032; ARCH-DEPS): uploads in parts, the hold of a file, previews, the clean-up and the scan step work through it; nothing outside `bb-files` knows which store is used.
- **Every read is checked:** a file read back from the store is checked against its SHA-256 as it streams; a mismatch is an error of the store, logged and shown on the status page, never given to a person.
- **Uploads:** the parts of an upload are put together on the server's disk (as today) and the finished file is written to the store once, by its hash; an existing object with the same hash is not written again. A preview is an object too.
- **Downloads** still go through Bugaboo's signed links, which check the person every time (ATT-07); the store is never addressed by the browser, so no pre-signed address of the store leaves the server.
- **`bugaboo files move`** (the server stopped, as for a restore): copies every file the database names to the other store, checks each by its hash, then switches the setting; an interrupted move is started again and skips what is there. It never deletes from the old store; the person deletes that by hand when they are sure.
- **Backups** (M11-Q12, recommended): a backup holds every file whatever the store; a restore writes them into the store the settings name. The backup of a big store is long; its length is written down (`written_down.backup`).
- **The secret** of the store is encrypted with the master key and never shown again, like the mail server's password.

## Tasks

1. Ask for the register entry of the library (license, size, maintainers, alternatives: the own client of M11-Q12); measure the program's size before and after.
2. Write the acceptance tests below.
3. The adapter; the suite of the port for both; the fake server.
4. The setting, its check (*Check now*: write, read and delete a small object), the status page.
5. `bugaboo files move`; backups and restore.
6. ADR-0052, ADR-0032 and ADR-0046 *Enforced by* lines; architecture §6; the user docs of running Bugaboo (*File storage*, moving files, backups).

## Acceptance tests (write first)

- The suite of the port, once per adapter (`att_06_the_disk_and_the_s3_compatible_store_pass_the_same_suite`): upload, hold, read, preview, clean-up, a file that is there already, a missing file.
- `att_06_a_file_read_back_with_other_bytes_is_an_error_and_never_given`.
- `att_06_files_move_copies_and_checks_every_file_and_starts_again_where_it_stopped`.
- `att_06_a_backup_holds_the_files_of_the_s3_compatible_store_and_a_restore_puts_them_back` (both databases).
- `att_06_the_secret_of_the_store_is_stored_encrypted_and_never_answered`.
- `att_06_the_browser_never_gets_an_address_of_the_store` (every answer that names a file holds a Bugaboo link only).
- SEC-MATRIX: the settings of the store for every starting role and an access key.

## Checks

TEST-UPLOADS (grown), DEP-REGISTER, DEP-LICENSES, DEP-SBOM, DEP-ADVISORIES, ARCH-DEPS, ARCH-SETTINGS, SEC-MATRIX, SEC-PATTERNS, DATA-MIGRATIONS (if 77).

## Docs to update

ADR-0052, ADR-0032 and ADR-0046 amendments; architecture §6 and §9 (the library's version); `docs/third-party/`; user docs of running Bugaboo.

## Review

Code review with the SSOT/DRY/ODR gate: one suite for both adapters, one check of a file's hash for every read. Security review: the secret, the bytes read back, no address of the store reaching a browser, the move that never deletes.

## Personal data

The store holds the same files as the data folder; the address and the bucket are settings of the organization, not personal data.

## Depends on

WP-02 merged (ADR-0052, the answer). Runs beside WP-08; both change the port, the later one rebases.
