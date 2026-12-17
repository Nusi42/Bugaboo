# WP-07 — Encrypted backups

**Wave 1 · Folder / branch:** `bugaboo.win5` / `WIN5` · **Model:** Opus (encryption, data that could be lost)
**Features:** SEC-20 (owner), PRIV-10, OPS-07. ADR-0046, amendment 2026-12-17; the answer M12-Q13. Follow-up M10-F246.

## Goal

A stolen backup is of no use without the keys, and nobody loses a backup because they did not know that the keys matter.

## Where

- **Owns:** the archive in `bb-store` and `bb-core` (`backup`), the commands `backup`, `restore`, `keys export` and `rotate-key`, the settings of backups, the routes of the page *Backups*, migration **88** if a record of the export of the keys needs it.
- **Does not touch:** the screens (WP-13), except that the page *Backups* keeps working.

## What is decided

The amendment of ADR-0046 is the decision; what it leaves to this package:

- **No encryption of our own making.** The chained form is the STREAM construction of the crate `aead-stream`, made by the authors of the `chacha20poly1305` that exists (a new dependency, judged by coding-standards §5 first); the key of a backup is wrapped by the code that wraps stored secrets. If that needs another library, stop and ask.
- **The open head is judged before it is trusted:** it is read to a named most of bytes, and everything in it counts as data that the encryption checks.
- **Old backups restore as before,** with a test on a backup made by the released program 0.7.0.
- **Room and time.** Encryption runs while the archive is written, so a backup needs no more room on the disk than today; the time is measured on the sample and written down.
- **The export of the keys:** the moment and the IDs of the keys exported are remembered. A rotation makes the answer *not exported* again.
- **M10-F246** as the amendment says, with its own commit. The folder of the backups before an upgrade stays the data folder.

## Tasks

1. The acceptance tests.
2. The stream, the head, the wrapped key; making and restoring; both databases and both stores of files.
3. The setting: on in a new installation, asked in one that exists; the check of the confirmation on the server.
4. The rotation of the master key with backups that need an old one.
5. M10-F246.
6. The backup before an upgrade, with the file in the data folder that tells its kind; the upgrade test.

## Acceptance tests (write first)

Those that the amendment names, and `sec_20_without_its_key_a_restore_names_the_key_and_changes_nothing`, `sec_20_a_backup_of_0_7_0_still_restores`, `sec_20_nothing_readable_is_left_on_the_disk`.

## Checks

ARCH-SETTINGS, ARCH-DB-PARITY, ARCH-EVENTS, SEC-SECRETS, SEC-MATRIX, DATA-MIGRATIONS, DATA-LOGS, LINT-PATHS.

## Docs to update

Architecture §6, §7 (*Secrets and keys*) and §12; ADR-0046 where the build made it more exact; the guides on backups, restoring and keys, with the price of a lost key in the first paragraph.

## Review

Code review with the SSOT/DRY/ODR gate, and a security review of the form of the archive. The reviewer restores a backup on a data folder of their own.

## Personal data

None new.

## Depends on

WP-01.
