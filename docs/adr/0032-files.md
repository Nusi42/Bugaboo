# ADR-0032: Files: stored by content, checked from their content, previews in a separate process

Status: **Accepted** · 2026-10-16 · refines ATT-01…ATT-04, ATT-07, SEC-13; decisions M4-Q3, M4-Q4

## Context

M4 lets people add files to issues and comments (ATT-01). A file is the most dangerous thing a person can give the server. It may claim to be an image and be a script, it may be an SVG or HTML page that runs in the browser, it may be a small file that unpacks to gigabytes, and it may be built to crash the program that reads it. The data folder already has an empty `files/` folder (architecture §6), and `bb-files` is an empty crate.

## Decision

### 1. Storage

- A file is stored once, by the SHA-256 of its content, under `files/` in the data folder, outside any web root (ATT-02). The server never serves that folder directly.
- An **attachment** points to a file and to its issue or comment. It records who added it, its name and its real type.
- A file is deleted when no attachment, document version or keep rule points to it any more. A daily job (ADR-0017) does it. Enforced by: a test of the job on both databases (M4 WP-05).
- A deleted attachment goes to the trash with *Undo*, like an issue (M4-Q3).
- Storage sits behind a port (`FileStore` in `bb-app`), so S3-compatible storage (ATT-06, V1) is a second adapter later. Enforced by: ARCH-DEPS (`bb-app` never imports `bb-files`).

### 2. Uploads

- **Parts:** an upload goes in parts. Bugaboo's own small protocol: start an upload (size, name), send parts with their offset, finish. An interrupted upload goes on from the last part the server has. An unfinished upload is deleted after a day. No extra library.
- **Body limit:** each upload route sets its own body limit for a part. All other routes keep the 1 MiB limit (M1-F30).
- **Size (M4-Q4):** at most 25 MiB per file by default. A project may set less, and the organization up to 100 MiB (a MiB is 1,048,576 bytes; the settings count in these units). A file over the limit is refused before its parts are stored.
- **Type:** the real type is read from the content (`infer`), never trusted from the name or the browser (ATT-03). All types are accepted. The organization may list types it never accepts (for example `.exe`).
- **Who may add:** a person who may change the issue (Guests on the issues they reported), or a person who may comment, for files on their own comment (M4-Q3).
- **Who may delete:** whoever may change issues, and the person who added the file while they may still add one there (the rule of comments: the right to change the issue for a file of the issue, the right to comment for a file of a comment). *Undo* follows the same rule.
- Enforced by: TEST-UPLOADS (new in M4 WP-05) and SEC-MATRIX.

### 3. Downloads

- **Signed links:** a download goes through a signed link, valid for 5 minutes and for one person (ATT-07).
- **Checked every time:** every download checks again that the person still sees the issue and the comment, so a link a person passes on, or keeps after losing access, stops working. Enforced by: TEST-UPLOADS and SEC-MATRIX.
- **Headers:** every download is sent with `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, and the content security policy `default-src 'none'; frame-ancestors 'none'; sandbox`, which allows nothing and lets no page frame it. Enforced by: SEC-HEADERS (the policy is exactly that, and no other code sets the policy header).
- **No HTML or SVG in the page:** SVG, HTML and every other type the browser could run are never shown inside Bugaboo, only downloaded.

### 4. Previews

- Images and PDFs get a preview: a small image the server makes (ATT-04). Nothing else does.
- **In a separate process:** a preview is made by `bugaboo preview`, a child process with limits on memory, time and pixels (a named constant each). It is given nothing of the server's: an empty environment, the previews work folder as its working folder and the bytes of the file on its standard input (no path); it writes one small PNG on its standard output. On Linux it shuts itself in before it reads a byte (amendment of 2026-11-22). **On Windows that is not a sandbox:** the child runs as the account of the server and so holds that account's rights (if code runs in it, it can read the keys and the database and reach the network). The protection there is the separation of the process, the limits on memory, time and pixels, and the set of decoders; it stops crashes and bombs, not a compromise through a memory-safety bug in a decoder. A restricted token, a user of its own or a job object on Windows is the follow-up M9-F161, and the risk is among the accepted risks of the security architecture. A file that is too big, takes too long or crashes the child gets no preview, and the server goes on.
- **As a job:** previews are made in a job (ADR-0017), in the long lane of the queue, one at a time on a server (amendment of 2026-11-22).
- **Libraries:** `image` for images and `hayro` for PDFs, both pure Rust. `hayro`'s license is checked before it is added (DEP-LICENSES). What reads a file in the child is more than these two names: for pictures the gif, jpeg (`zune-jpeg`), png and webp (`image-webp`) decoders of `image`; for PDFs `hayro` with `hayro-syntax` and `hayro-interpret`, its decoders of CCITT, JBIG2 and JPEG 2000 pictures, of character maps and of PostScript functions, the font readers `skrifa` and `read-fonts`, the colour management `moxcms`, the inflater `flate2` with `zlib-rs`, and the renderer `vello_cpu`.
- **Served like files:** a preview is shown in the page as an image from our own origin, through a signed link like the file itself.
- Enforced by: TEST-UPLOADS (a decompression bomb, a broken PDF and a huge image each end with no preview and a running server).

### 5. Personal data

- An attachment records who added it, and a file's content is personal data like a comment.
- Files of an issue in the trash are kept as long as the issue is. Nothing purges trashed issues yet, so the files of a deleted issue are kept until the purge of the trash exists (M9, with the deletion rules for personal data; M4-F131). Trashed attachments of a live issue go after 30 days (`files.clean-up`).
- Enforced by: DATA-MARKS.

## Consequences

- The issue page gets a *Files* block. Comments show their files. The many-issues bar does not add files.
- Virus scanning (ATT-05) stays V1: the port has room for a scan step before a file becomes visible.

## Alternatives considered

- **tus or another upload library:** more than we need, and one more dependency in the browser and the server. Rejected for our own three routes.
- **Previews in the server process:** a crafted file could take the server down. Rejected.
- **Files in the database:** backups grow with every screenshot, and PostgreSQL large objects are awkward. Rejected; the database holds only the attachment rows.

## Built in M4 WP-05

What the build decided where this record left a choice:

- **Protocol.** The upload protocol says `offset`: a part names where it starts, and the server answers with the offset of its copy (no counter that grows, ARCH-NO-COUNTERS). A browser that lost the connection asks where the server stands and goes on from there; *Try again* goes on with the same upload, and a refusal or *Close* throws it away. A person who loses access in the middle of an upload ends it: the next part or the finish is refused and its bytes and row are thrown away at once.
- **Limits.** A person has at most 20 open uploads that declare at most four times the biggest file together (`OPEN_UPLOADS_MAX`, `OPEN_UPLOADS_BYTES_MAX`; the count, the sum and the insert are one step); an issue holds at most 200 files, those in the trash included, judged when an upload starts and again when it finishes; a part is refused (`file.no-room`, 507) when the disk would be left with less than 1 GiB (`DISK_KEPT_FREE_BYTES`).
- **Names.** A name loses the dots and spaces at its end (Windows drops them) and is refused with a control or format character in it (U+202E turns `gpj.exe` into `exe.jpg` on the screen), before the list of blocked types is read.
- **Downloads.** A download is the bytes of the file, always sent as `application/octet-stream`; a preview is always `image/png`. The type found in the content is only shown to people. The key of the signed links is the key of the CSRF tokens, kept apart by a name of its own that every signature starts with (`bugaboo.link.v1`).
- **Previews.** Every attachment has its own preview status (`pending`, `ready` or `without`) and its own job `files.preview`. A file that is stored already is not told apart from a new one: finishing it answers exactly as for a new file, with no preview and no link; the job of the attachment takes an existing preview of the same content only when it runs, as the attachment's own status, and makes none again. The page reads the list again while a preview is pending.
- **Jobs.** Only the clean-up is daily (ADR-0017): `files.clean-up` deletes unfinished uploads after one day, trashed attachments after 30 days, and files nothing points to. A file is held (`FileStore::hold`) from putting its bytes into the store until its attachment is there, and the clean-up holds it while it deletes the row, by one conditional statement, and then the bytes, so it cannot take the bytes of a file that is being added.
- **The child process.** It starts with an empty environment, the previews work folder as its working folder, the bytes of the file on standard input and one PNG on standard output; the server reads at most one byte more than a preview may have and writes the file itself. Before it reads a byte it limits itself: pixels (40 million, from the header), what the decoder may allocate (512 MiB), input size (the biggest file the settings allow), and memory. The memory limit is `MAX_CHILD_MEMORY_BYTES` (1 GiB) on the heap on every system, by the `cap` allocator that the program runs with (a refused allocation ends the child, and the server reads that as no preview), and on Linux also `MAX_CHILD_ADDRESS_SPACE_BYTES` (2 GiB) of address space by `setrlimit`. On Windows there is no limit of the address space: no safe crate sets the memory limit of a job object, and `unsafe` code is forbidden; the heap limit counts what Rust code asks for, not stacks, code or what the system maps. The server stops the child after 20 seconds. The test `att_04_a_pdf_bomb_costs_the_child_its_memory_limit_and_the_preview_only` runs the real program on a PDF whose picture unpacks to one and a half times the limit.
- **Accepted risk: the time of the preview (§4).** The preview of a file that is stored already is taken over by the job of its attachment as soon as that job runs, while the preview of a new file is made first, which takes longer. A person who adds a picture or a PDF and watches how soon its preview appears can tell, a little, that the same content was stored before, by somebody they cannot know. The statuses and links in every answer are the same, no delay is added, and the risk is accepted: the person already holds the content, nothing of the other attachment is shown, and a delay as long as the slowest preview would make every picture wait.
- **Accepted risk.** Finishing a file that is stored already is a little faster than finishing a new one (the bytes are not moved), so a person who measures the time can tell that the same content was stored before, by somebody they cannot know. Nothing else tells it: the answers are the same. Recorded in the security chapter, accepted because the content is already known to the person who adds it, nothing of the other attachment is shown, and equal time would mean reading and writing the file again for nothing.

## Amendment (2026-11-22, previews that wait)

- **Previews do not hold up other work.** A preview job runs in the long lane of the queue (ADR-0017, amendment of the same day), apart from e-mail and every other short job. The preview is made without the hold of its file (`FileStore::hold`, which the uploads and the clean-up of every file with the same first byte of its hash share); the file store takes the hold only to move the finished preview into place, and throws it away when the file went meanwhile, and the job takes it again to set the status.
- **A limit per person.** The first `PREVIEWS_PER_PERSON_MAX` (60) files a person adds in `PREVIEW_WINDOW` (an hour), counted over every file the person added in that time, get a preview; a file beyond starts *without* a preview and is not queued, and it can be downloaded like any other.
- **The child shuts itself in on Linux.** Before it reads a byte the child of a preview sets the limits of the system (`setrlimit`, with `rlimit`): its address space, no new process or thread (`RLIMIT_NPROC` 0), no file written (`RLIMIT_FSIZE` 0) and no core dump (`RLIMIT_CORE` 0); then Landlock (the crate `landlock`) with no rule: no file can be opened, renamed or deleted, and on Landlock ABI 4 and later no TCP port bound or connected; and last no new descriptor (`RLIMIT_NOFILE` at the lowest free number, found by copying standard input): no file, pipe or socket of any kind can be opened, so no UDP port and no Unix socket either (the systemd unit allows `AF_UNIX`, and a local PostgreSQL server listens on one), while standard input, output and error stay usable. Landlock ABI 4 blocks only TCP; the limit of descriptors is what keeps UDP and Unix sockets closed. A kernel without Landlock, or with an older version, keeps what it supports (the crate asks for the best it has), and the limits of the system still hold; a call that fails ends the child. The child says on its standard error how far Landlock shut it in (`fully`, `partly`, `not`); the server logs it once when it is not `fully` and the status page shows it with the rights of the program and its settings. The systemd unit allows the three calls of Landlock beside `@system-service`. On Windows nothing of this exists: no safe crate sets a job object (`win32job` needs the whole `windows` crate), and the risk stays accepted (M9-F161).
- **PDF previews can be switched off.** The organization setting *Previews of PDF files* (`files.pdf-previews`, on at the start) keeps to previews of pictures: a PDF gets none and can still be downloaded. The job reads it when it runs.
- Enforced by: TEST-UPLOADS and review (`att_04_a_slow_preview_does_not_hold_the_files_of_others`, `att_04_a_person_who_adds_files_without_end_gets_no_preview_beyond_the_limit`, `att_04_the_child_of_a_preview_writes_no_file_and_starts_no_program`, `att_04_an_organization_may_keep_to_previews_of_pictures`).

## Amendment (2026-12-04, files of documents, the virus check, a second store)

The maintainer took the recommendations of M11-Q11 and M11-Q12 of [the M11 plan](../milestones/M11/README.md). [ADR-0052](0052-virus-checks-and-s3-compatible-storage.md) decides both; what changes here:

- **Files of documents are files.** A version of a file of the documents ([ADR-0051](0051-documents.md), decision 3) points to a stored file by its hash, as an attachment does (§1), with the same uploads, limits, type check, previews and clean-up; its signed download checks the document again every time, through the sight of documents. The clean-up keeps a file while any version of a document, in the trash or not, points to it.
- **The scan step** that §1 left room for is built (ADR-0052, decisions 1 to 7): while the virus check is on, a new file is given only after the check finds it clean, and every path that gives a file (download, signed link, preview, the text read for search) asks the one place that decides. The consequence "Virus scanning (ATT-05) stays V1" is met.
- **The second adapter** of `FileStore` is *S3-compatible storage* (ADR-0052, decisions 8 to 11); `bb-app` still never imports `bb-files`, and every file read back from either store is checked against its hash.

Enforced by (additional): TEST-UPLOADS (one suite of the port for both stores; a file given to nobody before its check: `att_05_a_file_is_given_to_nobody_before_its_check`, `att_05_a_second_upload_of_held_back_content_is_held_back_at_once`), ARCH-DEPS, SEC-MATRIX (downloads of document files; the routes of *Virus check*).

## Enforced by

TEST-UPLOADS (new), SEC-MATRIX (attachment routes and downloads), SEC-HEADERS (download headers), ARCH-DEPS (the port), DATA-MARKS, DEP-LICENSES and DEP-REGISTER (`infer`, `image`, `hayro`), and review (no route serves `files/` directly).
