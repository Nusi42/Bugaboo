# Deployment

The same binary runs in both models (DIST-01).

## Sold: the customer runs it (self-hosted)

```mermaid
flowchart LR
  subgraph host["Customer's server — Windows, Linux or WSL"]
    bin["bugaboo<br/>(Windows service or systemd)"]
    subgraph data["Data folder"]
      db[("bugaboo.db<br/>SQLite")]
      fl[("files/")]
      key["keys/master.key"]
      bk[("backups/")]
      cfg["bugaboo.toml<br/>(start-up settings only)"]
    end
  end
  pg[("PostgreSQL<br/>(optional)")]
  s3[("S3-compatible storage<br/>(optional)")]
  users(["People"]) -- HTTPS --> bin
  bin --> data
  bin -.-> pg
  bin -.-> s3
```

- **Install:** download, `bugaboo setup` (data folder, port, HTTPS), `bugaboo service install`, then the browser setup with the setup code. User pages: `userDocs/install/`.
- **Start-up settings** (address, port, data folder, certificates, database URL) live in `bugaboo.toml` or environment variables. Everything else is in the database and changed in the UI.
- **HTTPS (SEC-10):** built-in TLS (rustls with the `ring` provider) with a generated certificate, a provided certificate, or ACME (V1). Plain HTTP is allowed only on this computer (`127.0.0.1`, `::1`) or behind explicitly named proxies. Enforced by: the start-up settings check (tests `sec_10_…` in `crates/bb-server`) and SEC-HEADERS for HSTS.
- **Master key:** generated on first start, stored outside the database, readable only by the service account. It encrypts stored secrets. Backups hold no keys and are not encrypted in the MVP (ADR-0046, decision 6; encryption with the master key is SEC-20, V1).
- **Upgrades (OPS-06, ADR-0046 decision 5):** replace the binary. On start, Bugaboo compares the set of migrations applied to the database with its own; when it lacks some (and has any: a new database needs no backup), it opens the keys, makes the backup `bugaboo-before-upgrade-<moment>-<version>.backup` in `backups/` of the data folder through the one routine of backups, then runs the migrations and records the backup like any other. If the backup fails, nothing is migrated. If a migration fails, it puts the backup back (database only: nothing else was written), checks that the database has the migrations it had, and stops with a plain explanation of what failed, where the backup is and which version worked with it before (`version.txt`), with an exit code of its own (`UPGRADE_STOPPED` = 65 in `crates/bb-core/src/service.rs`, a service-specific code for a Windows service) that a service manager reads so it does not start the program again and again. A database a newer program changed, or one with a migration this program does not have in the same form, is refused the same way. From the backup to the end of the migrations `version.txt` also names the backup: a start after one that was cut off part way says that the database may be half changed, tells the administrator not to start Bugaboo on it, names that backup (while it is there) to be kept, and does not say that the previous program works with the database. The newest `backups.keep-before-upgrade` (3) such backups are kept; the rotation deletes older ones. User page: `userDocs/install/upgrade.md`; the test of every release: architecture §11, *The upgrade test*.
- **Also offered:** container image (non-root, read-only file system except the data volume), winget/MSI, .deb/.rpm.

### Start-up settings (OPS-10)

Read when the server starts, strongest first: command line, environment variable, `bugaboo.toml`, built-in default. Each setting has the same name everywhere; its variable is `BUGABOO_` plus the name in capitals. Wrong values stop the start with a plain sentence (messages `config.*`).

| Setting | Meaning | Default |
|---------|---------|---------|
| `address` | IP address to listen on | `127.0.0.1` |
| `port` | Port to listen on | none; the start stops without one (ADR-0023) |
| `data_dir` | The data folder | `bugaboo-data` next to the program |
| `database_url` | `sqlite:…` or `postgres://…`; empty means the built-in SQLite file in the data folder | empty |
| `tls_mode` | `self-signed`, `files` or `off` | `self-signed` |
| `tls_cert`, `tls_key` | Certificate chain and private key (PEM), with `tls_mode = "files"` | none |
| `tls_names` | Extra host names or addresses for the generated certificate | none |
| `trusted_proxies` | Addresses of proxies that add HTTPS; with `tls_mode = "off"` only they may connect | none |
| `log_level` | `error`, `warn`, `info` or `debug` | `info` |
| `max_connections` | Most connections open at once | `1024` |
| `header_timeout_seconds` | Time allowed for a client to send the headers of a request | `30` |
| `rate_limit_per_minute` | API requests one client network may make per minute | `600` |
| `sign_in_attempts_per_minute` | Sign-in attempts per minute, for one client network and for one account | `10` |
| `access_key_requests_per_minute` | Requests per minute that come with one access key | `300` |
| `searches_per_minute` | Searches per person and minute, with a session or a key (SEC-17) | `60` |
| `mail_batch_seconds` | Seconds that changes to one issue wait for each other before one e-mail goes, at least 1 and at most 86400 (one day, refused at start-up beyond that); a short time is for tests and demos | `300` |
| `files_store` | Where the files are kept: `disk` (*This computer*, the data folder) or `s3` (*S3-compatible storage*, ADR-0052, decision 10); changed only by `bugaboo files move` | `disk` |
| `files_s3_address`, `files_s3_bucket`, `files_s3_region`, `files_s3_prefix`, `files_s3_key_id` | The S3-compatible store, with `files_store = "s3"`; the secret of the key is kept encrypted with the master key, never in this file (SEC-16) | none |

`tls_mode = "off"` on an address that is not this computer is refused unless `trusted_proxies` is set. The settings file can be named with `--config` or `BUGABOO_CONFIG`; without a name `bugaboo.toml` next to the program is read if it exists. Defaults are relative to the program's folder, not the current folder (a Windows service starts in `System32`); relative paths inside the file are relative to the file. With `tls_mode = "files"`, a key file that other accounts can read (Linux: a group or world bit; Windows: an entry for a group that stands for many) is reported at every start and on the status page (*Data folder* below). A PostgreSQL `database_url` whose host is not this computer (not `localhost`, a loopback address or a Unix socket) and whose `sslmode` is not `verify-full` or `verify-ca` is reported as a warning on the console, in the log and on the status page, because sqlx asks for `prefer` when nothing is said and so accepts any server in between; the start is not refused, so installations that exist keep starting. `bugaboo setup` adds `sslmode=verify-full` to the address of such a server when it says nothing about `sslmode` (`bb_store::with_checked_certificate`). A `--database-url` with a password in it (`bugaboo setup` and the commands that look after the stored data take the option; `serve` has none) prints a warning, because other people on the computer can read the command line. The warning of the stored-data commands names the settings file and the variable `BUGABOO_DATABASE_URL` as the safe places; the warning of `setup`, which saves the address in the settings file, says so and says to answer the setup question or use the variable next time. Neither repeats the address. A password with an unencoded `/` or `#` is not recognised (M2 follow-up). Enforced by: review (the tests `ops_10_…` and `sec_10_…` in `crates/bb-server` cover it; no catalogue check yet).

### Commands (OPS-03)

| Command | What it does |
|---------|--------------|
| `bugaboo serve` | Runs the server. The setup code of a fresh installation is printed to the console, or written to `setup-code.txt` in the data folder when the output is not a terminal. |
| `bugaboo preview <image or pdf>` | Not for people: the server starts it as a child process to make the preview of one file (ADR-0032). The file comes on the standard input, the preview leaves on the standard output as a PNG, and the exit code says why there is none. The child limits its own memory before it reads a byte, gets an empty environment and the folder `files/previews/work/` as its working folder. It is hidden from the help. |
| `bugaboo setup` | Asks for the data folder, address, port (suggestion 8443, checked to be free), HTTPS, public address and database, checks the answers with the same code that reads the settings at start, and writes `bugaboo.toml`. `--non-interactive` asks nothing; `--overwrite` replaces an existing file. |
| `bugaboo service install` / `uninstall` / `status` | Windows: a service named `Bugaboo` that runs as the virtual account `NT SERVICE\Bugaboo` (no password), started with the computer, stopping on the service manager's stop and shutdown messages. The install refuses, before it creates anything, a program, a folder above it or a folder of the settings file that an account other than the system, the administrators of the computer and the installer of Windows may change (rights that write, delete or take over, read from the access list, and an owner that is none of these, who may always change the access list unless an entry for OWNER RIGHTS limits it, read with Windows PowerShell because `icacls` does not show owners; every path is judged by its real path, links and junctions followed; for a folder further up only the rights that replace what is in it, so the right of the signed-in accounts to add folders on the system drive does not count, and the root of a drive, which cannot be deleted or renamed, counts only for the rights that replace what is in it, as Windows Sandbox lets the signed-in accounts modify `C:\`), and a program inside the data folder; once the service and so its account exist, it gives the settings file an access list of its own (reading for the service account, full control for the administrators, nothing inherited), and each private file of the data folder that a start run by a person made before (the files of `keys`, `tls` and `logs`, the version written down and the setup code) the access list a start gives itself (full control for the service account, reading for the administrators, nothing inherited): such a file has an access list of its own, which the grant on the folder does not reach, so a service installed over a data folder that 0.6.0 used by hand could not open its keys and ended at every start. The installer made those files and owns them, so it may set their access lists; when `icacls` refuses one, the install stops and names it. It also refuses a program that this account cannot run (their access lists read as SDDL through `icacls /save`, the entries of the service's own SID, from `sc.exe showsid`, and of the groups every service account belongs to; a program in a person's user folder is the common case). Its failure actions start the service again after `RESTART_DELAY` (10 s, `crates/bb-core/src/service.rs`), `RESTARTS` (3) times in a row, counted again after `RESTART_COUNT_RESET` (a day), so Windows starts it again at most three times a day and then leaves it stopped, while systemd tries again every 10 s without a limit; they apply only to a crash (`FailureActionsOnNonCrashFailures` off): a start that stopped at an upgrade reports *stopped* with the service-specific code 65 and is not started again, any other failure ends the process without that report and is. Linux (systemd, also WSL 2 with systemd): the user `bugaboo` (no password, no shell, no home folder), `bugaboo.service` in the folder for units that an administrator installs, as systemd names it (`systemd-path systemd-system-conf`, else `pkg-config`; the folder and the `nologin` shell are used only when root owns them alone and nobody else can write to them), that runs `serve --config <the settings file in place>`; the settings file keeps its place and becomes `root:bugaboo`, mode `640`. The unit is hardened: `NoNewPrivileges=yes`, `CapabilityBoundingSet=` (empty, so no port below 1024), `ProtectSystem=strict` with `ReadWritePaths=` the data folder, `ProtectHome=yes`, `PrivateTmp=yes`, `PrivateDevices=yes`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`, `UMask=0077`, `ProtectKernelTunables=yes`, `ProtectKernelModules=yes`, `ProtectKernelLogs=yes`, `ProtectControlGroups=yes`, `ProtectClock=yes`, `ProtectProc=invisible`, `RestrictNamespaces=yes`, `RestrictSUIDSGID=yes`, `LockPersonality=yes`, `MemoryDenyWriteExecute=yes` (the server runs no code it writes itself; WebAssembly runs in the browser) and `SystemCallFilter=@system-service` with the three calls of Landlock that the preview child needs, with `SystemCallErrorNumber=EPERM`, so a call outside the list fails instead of ending the process; a path in the unit is quoted with its line breaks escaped, so it cannot add a line; it restarts `on-failure` after `RestartSec=` the same delay, except after the exit code of an upgrade stop (`RestartPreventExitStatus=65`). Every line was kept after the try-out in WSL showed the server starting and serving under it. Because `ProtectHome=yes` hides the home folders, the install asks systemd, with the same line, whether a service sees the program, the settings file and the data folder (`systemd-run --wait --property=ProtectHome=yes test -e <path>`; a data folder not made yet by the nearest folder above it that is there) and refuses, naming the path, when it does not: such a service could never start, and systemd would try again and again. `status` names the state for both systems (installed or not, starting, running, starting again after a failure (systemd), ended unexpectedly (Windows, which starts it again only a few times a day), stopping, stopped, stopped at an upgrade, stopped with an exit code, ended by a signal nobody asked for (systemd, from `ExecMainCode` and `Result`)) and needs no administrator rights. Installing takes over only what Bugaboo made (the data folder itself, its known files and its own sub-folders, never `chown -R` over the folder as a whole; every `chown` uses `-h`, and `-R` uses `-P`, so a link is changed itself and never what it points to; a link is no known file, and a link in place of a sub-folder refuses the install) and refuses a folder that is not empty and holds none of what only Bugaboo makes (`keys/master.key`, the built-in database, or a layout of all its sub-folders, all empty), on Windows too. One more folder is taken over, but only with the flag `--take-over-data-folder`: a folder whose only content is the person's own files in `tls/` (a certificate put there before the first start; the other sub-folders may be there but empty; no folder or link inside `tls/`, on Linux no file with more than one name; an entry that cannot be read refuses the folder). The refusal of such a folder names the flag; any other content is refused with or without it (follow-up M1-F66, test `ops_03_a_data_folder_with_own_certificates_is_taken_over_only_with_the_flag`). On Linux the program is refused when it, its folder or a folder above it does not belong to root or can be changed by the group or by everybody, or when it lies inside the data folder (the same rule as on Windows, in `crates/bb-server/src/host_rights.rs`); the settings file is refused when it is a link, when it lies inside the data folder (both are compared by their real paths, so `..` and links do not hide it), or when the folder that holds it does not belong to root or can be changed by the group or by everybody. A data folder that is a link is planned and written into the unit with its real path (`chown -h` would change the link and not the folder), and the install says so. Both need administrator rights and keep the data when removed. The steps of the Linux install are a list that is built first and run second, so tests check it without root. |
| `bugaboo security-log verify` | Checks the security log chain, the checkpoint and the anchor file, and prints the head (place and hash). A log with entries and no anchor is reported as a warning. An anchor file that reaches further than the database (the database lacks the newest entries) is reported as an error that says what to check: a restore from an older backup, or lost writes. |
| `bugaboo rotate-key` | Makes a new master key and re-encrypts the stored secrets with it. |
| `bugaboo keys export <folder>` | Copies the key files to a folder that only its owner can open (Linux: others who can open it make the command refuse). Each copy is made in a folder of its own (a new folder under a random name, never one that existed) that only the account can enter, made private itself (mode `0600`, or on Windows an access list for the owner and the administrators), filled, and then moved into place without replacing anything (a hard link, which fails when the copy exists; on a drive without hard links, such as a FAT32 or exFAT stick or some network drives, the copy is made new in the target instead, which fails the same way, and on such a drive there is no access list to keep); a copy that exists is never replaced, a write that fails leaves nothing behind, and a run that meets an old copy removes what it made. |
| `bugaboo keys import <folder>` | The twin of `keys export` (OPS-07): copies `master.key` and `log.key` from the folder into `keys/`, each made private before the key goes in. A key file that is there and differs is never replaced while the database holds data that needs it (stored secrets or a security log): the keys go into a new data folder, and the backup is restored there. On Windows every key file then gets its own access list (M1-F22). |
| `bugaboo backup` / `backup list` | Creates a backup while the server may run (ADR-0046), into `backups/` or a folder given with `--to` that only the account can open, and records it (a row of migration 54, its event, a line of the security log); `list` lists the backups of the folder. |
| `bugaboo files move --to <disk or s3>` | Moves the files to the other file storage with the server stopped, like `restore` (ADR-0052, decision 11): copies every file the database names, checks each copy by its hash, starts again where an interrupted move stopped, and only then switches `files_store`; it never deletes from the old store. |
| `bugaboo restore <file>` | Restores a backup with the server stopped (ADR-0046, decision 4): refused while a server holds `server.lock`, and from another account like the commands below. It checks the whole backup (names, sizes, checksums, kind of database, migrations) and that the master key opens its stored secrets before anything changes; then creates a backup of the present (`bugaboo-before-restore-…`, kept for the keep period of the security log), puts the database and the files back (SQLite: the file is replaced; PostgreSQL: the tables are dropped, made again by the backup's own migrations and filled table by table, rows that point into their own table after the rows they point to, counting columns continued), runs the migrations the backup lacks, ends every session, merges the replay lists (the data folder's, the backup's, `--replay-list`) and runs the lines newer than the backup, writes a new start into the anchor file with the lost range, records the restore and verifies the log. `keys export` copies the replay list beside the keys. |

`security-log verify`, `rotate-key`, `keys export`, `keys import`, `backup` and `restore` refuse to run, with the command to use instead, when the account that runs them is not the owner of the data folder (Linux, found from the owner of `/proc/self`) or cannot read and change the files in `keys/`: a run from the wrong account would leave files that the service cannot read. On Windows the account of a service has no password, so there is no tested way yet to start the command as it (follow-up M1-F57).

Besides the tests of the plan and the texts, the services are installed, started, upgraded and removed for real by `cargo xtask try-install windows-sandbox` (a clean Windows in Windows Sandbox) and `cargo xtask try-install wsl` (a fresh WSL distribution with systemd from the published Ubuntu image), with one list of steps for both (`xtask/src/try_install/`, architecture §11, *The try-out of the install*).

### Data folder

```text
bugaboo.db   the built-in database (made by the store)
files/       files of attachments and documents (with `files_store = "disk"`; with `s3` only uploads/ and previews/work/ stay here): uploads/ (files on their way), content/ (finished files, by the SHA-256 of the content), previews/ (the small pictures; previews/work/ is the working folder of the preview child)
keys/        the master key and other secrets
backups/     backups (`bugaboo-<moment>-<version>.backup`, `bugaboo-before-restore-…` and `bugaboo-before-upgrade-…`: a tar archive with `manifest.json`, the copy of the database, the files it points to and a copy of the replay list; no keys)
tls/         the generated certificate and its key
privacy/     replay.list, what a restore must not undo (ADR-0044, decision 8)
server.lock  held by the running server, so a restore can tell that it runs
setup-code.txt   the setup code of a server without a console (dead once an account exists; deleted by the change that makes the first administrator, and again at the next start)
version.txt  the version of the program that last started on the data, which the words of an upgrade that stops name, and while an upgrade migrates, the backup made before it
```

Folders that Bugaboo creates are readable by their owner only: mode `0700` on Linux, and on Windows an access list that grants only the account running Bugaboo. Key and certificate files are written with mode `0600` on Linux. `keys/` and `tls/` are checked on **every start** and made private again if someone loosened them (Windows: the access list is reset to the running account, found by its SID, not its name). Certificate and key are written as new files and renamed into place (key first, certificate second), and a key that does not belong to the certificate is replaced. A self-signed certificate is valid for one year and renewed when less than 30 days are left at start-up, or when `tls_names` changes. **While the server runs** (follow-up M1-F03) a timer looks at the certificate every hour: a generated certificate with under 30 days left is renewed, and an own certificate (`tls_mode = "files"`) is read again and used when its files hold another one. The new certificate is swapped into the settings of the listener, so connections that start from then on get it and nothing restarts; open connections keep the one they started with. Files that cannot be used (half a copy, a key of another certificate) are reported in the log and the old certificate keeps serving until the next look. The status page shows the end of the certificate it serves now. **The program and its settings are looked at too**: at every start and on the status page Bugaboo reports, with the same words, a program, its folder or a folder above it that another account than the one that runs Bugaboo and the administrators can change, a program inside the data folder, a settings file that a group standing for many can read or another account can change, and the private key of an own certificate that other accounts can read. **The rest of an existing folder is only looked at** (follow-up M1-F65): at every start Bugaboo checks the data folder itself, the database file (and the files SQLite keeps next to it), `files/`, `backups/` and the setup code file, and reports what other accounts on this computer can open, in the log and on the console, and the status page shows it with the same words. Too open means: on Linux a group or world permission bit is set; on Windows the access list gives something to everybody, to all users or to all signed-in accounts. A part whose rights cannot be read (the system tool fails or its answer cannot be understood) is reported as *unknown*, never as private. The status page looks on a thread of its own and keeps the answer for a minute. A folder that a person made or moved keeps its rights, because making it private could lock out the account that backs it up (the backup command is OPS-06, M9). The built-in database file is made with mode `0600` before SQLite opens it, so a default install reports nothing. Enforced by: tests `sec_16_…` and `sec_10_…` (`sec_10_a_certificate_near_its_end_is_renewed_without_a_restart` with a clock that is moved on, `sec_10_an_own_certificate_that_changed_is_served_after_the_next_look`, `ops_08_the_status_shows_the_end_of_the_certificate_it_serves_now`; `sec_16_a_too_open_data_folder_is_reported_at_start` and its Windows form, `sec_16_the_status_page_shows_what_of_the_data_folder_is_too_open`).

### The virus scanner and the file store (ATT-05, ATT-06)

Both are optional and run beside Bugaboo, never inside it ([ADR-0052](../adr/0052-virus-checks-and-s3-compatible-storage.md)). The **virus scanner** is a ClamAV daemon (`clamd`) the organization runs, reached by TCP or, on Linux, a Unix socket; its address is the organization setting *Virus check* (`files.virus-check`), off at the start. While it is on and the daemon does not answer, new files wait and the status page says so. The **S3-compatible store** is a bucket of a storage service the organization chooses, named by the start-up settings `files_s3_*` above; every file read from it is checked against its hash, and a backup still holds every file, so a restore needs neither the old store nor the old data folder.

### One file per system (OPS-01, DIST-01)

`cargo xtask build` builds the browser app and then the release program with the browser app inside (`rust-embed`); `--target` builds for another system. Windows x64 is built on the development PC. Static Linux programs (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`) are built by `cargo xtask ci` on Linux machines (there is no hosted CI, ADR-0037). Windows ARM64 waits for the MSVC ARM64 tools (follow-up M1-F01). The program has no edition or model switch: differences between self-hosted and hosted come from the settings above only.

The Windows programs carry the C runtime inside (`-C target-feature=+crt-static` under `[target.x86_64-pc-windows-msvc]` in `.cargo/config.toml`), so they start on a Windows without the Visual C++ runtime installed; a clean computer has none, as the try-out in Windows Sandbox showed. Cargo takes the flags of `target.<triple>.rustflags` instead of those of `build.rustflags`, and does not add them together, so a `build.rustflags` in a machine's own `.cargo/config.local.toml` is ignored for that target: flags a machine needs for Windows go into a `[target.x86_64-pc-windows-msvc]` table of that file, whose list Cargo joins to this one. The variable `RUSTFLAGS` replaces both, so a build with it names `+crt-static` itself or gets a program that needs the runtime installed. The optimised builds of xtask add the neutral names of the folders of the computer (SEC-BUILD-PATHS) as a `target.'cfg(all())'.rustflags` setting of their own, which Cargo joins to the target's list on every system; so on Linux too a `build.rustflags` of `.cargo/config.local.toml` is ignored for these builds, and `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` in the environment drops the neutral names, which xtask warns about.

## Served: we run it (hosted by Bugaboo)

```mermaid
flowchart TB
  subgraph eu["EU data centre"]
    cp["Control plane<br/>set-up · updates · backups · health<br/>(no customer data)"]
    subgraph c1["Customer A — isolated"]
      a1["bugaboo instance"]
      adb[("database A")]
      afl[("files A<br/>own key")]
    end
    subgraph c2["Customer B — isolated"]
      b1["bugaboo instance"]
      bdb[("database B")]
      bfl[("files B<br/>own key")]
    end
    edge["HTTPS entry<br/>a.bugaboo.example · b.bugaboo.example"]
  end
  edge --> a1 & b1
  a1 --> adb & afl
  b1 --> bdb & bfl
  cp -- "operator API<br/>(no data access)" --> a1 & b1
```

- **One isolated instance per customer:** own process/container, own PostgreSQL database, own file bucket with its own encryption key, own web address. No database or file store is shared between customers (DIST-02).
- **Control plane** is a separate service: it creates instances, rolls out updates, runs and checks backups, and watches health. It has an **operator API** on each instance that can do maintenance but cannot read customer data.
- **Emergency access** (DIST-03): an operator requests access; the customer's administrator approves in their own Bugaboo; access is time-limited and every action appears in the customer's security log.
- **Data location:** EU only; the sub-processor list and data-location statement come from the control plane's configuration (DIST-05).
- **Switching:** a customer can export everything and import it into a self-hosted installation, and the other way round (DIST-06).

## Releases

```mermaid
flowchart LR
  src["Tagged commit"] --> ci["Local run: cargo xtask check all"]
  ci --> build["Build matrix<br/>windows-x64 · windows-arm64<br/>linux-x64-musl · linux-arm64-musl"]
  build --> sbom["SBOM (CycloneDX + SPDX)<br/>third-party notices"]
  sbom --> zip["A zip per system:<br/>program, notices, how to start"]
  zip --> sign["Sign the checksums<br/>of the zips and the SBOM"]
  sign --> pub["Publish: release page,<br/>update feed, technical file"]
```

- Every release has five files (ADR-0047, as amended on 2026-12-04): a zip for each system (`bugaboo-<version>-windows-x64.zip`, `bugaboo-<version>-linux-x64.zip`), each with the program, the third-party notices and a short text on how to start Bugaboo and where its setup code is; the SBOM (`bugaboo-<version>.cdx.json`, with the VEX statements); `SHA256SUMS`; and its signature, the only one. The release notes are the text of the release and name the known issues and the **support period** (COMP).
- Security fixes can ship as patch releases on supported versions.
- The served model receives the same signed release; the control plane verifies the signature before rollout.
