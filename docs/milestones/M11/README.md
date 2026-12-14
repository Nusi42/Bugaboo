# M11 — Documents: work packages

Goal, features and exit demo: see [04-milestones.md](../../04-milestones.md) (M11). Rules: "Working in a folder", "Life of a work package", "Definition of done" and "The lead's routine" in [04-milestones.md](../../04-milestones.md), the [coding standards](../../coding-standards.md) (the SSOT/DRY/ODR review gate first), the [glossary](../../glossary.md).

**Goal:** each project's documents, as first-class as issues. A project has a *Documents* section with folders, pages written in Bugaboo and uploaded files. Every save of a page and every new upload of a file is a version; two versions can be compared and an old one restored. Documents follow the permissions of their project, and a folder or a document can be narrowed to chosen groups. A page that names `WEB-142` shows it as a live chip, only to people who may see that issue, and the issue shows the pages that name it. Pages are edited under the edit locks and confirmed saves of issues; a file can be locked while someone works on it outside Bugaboo. Document search finds words in pages and inside PDF and text files, only where the reader may look. Pages start from ready-made pages; deleted documents go to the trash. The assistant and AI apps read documents with the reader's rights, and an AI app may write a new page with a preview. Every uploaded file can be checked for viruses before anybody gets it, and files can be kept in S3-compatible storage instead of the data folder.

M11 starts from M10 (`m10-done`, version 0.6.1; API v1 frozen at `m4-done`: new routes and optional members are additions, nothing is renamed, removed or tightened). What exists:

- **Files on issues, no documents.** Attachments of issues and comments, stored once by their SHA-256 under `files/` behind the port `FileStore` (ADR-0032), uploaded in parts, checked from their content, downloaded through signed links that check the issue again, previews of images and PDFs made in a separate child process (`bugaboo preview`). The port has room for a scan step and a second store (ADR-0032, *Consequences*); neither exists. The data model of architecture §7 draws `FOLDER`, `DOCUMENT` and `DOCUMENT_VERSION`; no table exists.
- **Edit locks for any record.** Locks, drafts and the check of versions work on one part of a record named by its `EntityRef` (ADR-0019, amendments M3 WP-04 and WP-06); a kind that `bb-app` owns is added in two places (`editing/records`, `editing/conflict.rs`). Long text is saved only under its lock (`LONG_TEXT_ROUTES`).
- **Markdown and chips.** `bb-markdown` renders every text people write, on the server and in WebAssembly; issue IDs in a text become chips that the server resolves with the reader's rights (`crates/bb-markdown/src/tokens.rs`). The editor of issues is a text box with a small toolbar and a preview (M3 README, point 4: "Tiptap waits for documents"). Tiptap is named in ADR-0009 and the tech stack, not installed.
- **Text search inside the database.** FTS5 and PostgreSQL text search behind one port, one row per text with its source, fed by the outbox and rebuilt from the stored texts (ADR-0016, amendment M5). What is inside a file is not searched.
- **AI tools in one registry.** Reads and changes for the assistant, AI apps (MCP) and agents (`crates/bb-app/src/ai/tools/registry.rs`); every change has a preview (`ai_21_preview_<tool>`) and *Undo my run* for agents.
- **Keep and delete rules** in one list, `keeping::KEEP_KINDS` (ADR-0045): business records are deleted only by an administrator, the trash by itself after 30 days; "every kind of data an upcoming feature adds (documents, M11) needs a row".
- **Speed.** Four reads of whole projects are known gaps, accepted by the maintainer on 2026-11-28 "to be cut lightly in M11" (M10-F150 to F153, `[known_gaps]` of `tools/checks/perf-bench.toml`).
- **Migrations 1 to 73** (`m0073_text_index_keeps_its_pages`); decision records up to ADR-0050.

Decided already: ADR-0032 (files), ADR-0019 (edit locks and confirmed saves), ADR-0011 (Markdown, one renderer), ADR-0009 (Tiptap for the document editor), ADR-0016 (text search inside the database), ADR-0025 (roles and permissions; "documents M11" join the catalogue), ADR-0004 (authorization), ADR-0022 (*Who sees people*), ADR-0013, ADR-0029 and ADR-0042 (the assistant, agents, AI apps), ADR-0033 (notifications), ADR-0044 and ADR-0045 (removal, keep and delete rules), ADR-0046 (backups hold the files), ADR-0050 (pins, *Home*), ADR-0040 (version numbers: M11 done makes 178 of 225 features, `floor(9 × 178 / 225) = 7`, so the release at the exit is **0.7.0**).

**Decided by the rules, not asked** (the lead):

- **One renderer, both ways in Rust.** A page is stored as Markdown (ADR-0011) and edited in Tiptap, whose schema holds only what `bb-markdown` renders. Markdown becomes the editor's document, and the editor's document becomes Markdown, in `bb-markdown` (through `bb-wasm`), never with a Markdown library in the browser: SEC-RICHTEXT forbids a second parser, and Tiptap's own Markdown extension brings one. A round trip changes nothing (property test).
- **A page is long text.** It is saved only under its edit lock, with its version and lock token (ADR-0019, `LONG_TEXT_ROUTES`); *… is editing*, *Ask … to finish*, *Edit anyway*, drafts and *Compare and save* work as on an issue, with no second mechanism.
- **A document file is a file of `bb-files`.** The same uploads, limits, type check, signed downloads, previews and clean-up as attachments (ADR-0032); a version points to a file by its hash, so the same content is stored once.
- **Text inside files is read in the child process.** Reading the words of a PDF is parsing a hostile file, so it runs where the previews run (`bugaboo preview`, its limits, the long lane of the queue), never in the server; on Windows the accepted risk of M9-F161 covers it too, and the security chapter says so.
- **No count leaks** (PRIV-13): a folder shows no count of what it holds beyond what the reader sees, a search no total, an issue's *Documents* block only the documents the reader may open, and a restricted document leaves no trace (name, count, chip, search hit, answer of the assistant) for anybody outside its groups.
- **Nothing moves under the cursor** (UX design §6.4): every new screen is measured with `expectStill`, the editor and the page while a chip resolves included.
- **The new reads use the budgets that exist:** `page` (100 ms) for a folder, a page with its chips, its versions and an issue's *Documents* block; `search` (300 ms) for document search. Reading text out of a file, a virus check and a copy to S3-compatible storage are new kinds of work whose lengths are written down first (`[written_down]`), as backups were. No new budget name (SSOT, `tools/checks/perf-bench.toml`).
- **"Template" is a word the glossary keeps out of the screens** (*Starter workflows*: "template (in UI)"). DOC-06's page templates are called ***Ready-made pages***, like *Ready-made box* (the glossary).
- The release 0.7.0 at the exit gets the long run of ten people (two hours on each database, by hand on a quiet computer), as every release does since M9 (TEST-CONCURRENT).

## Waves

M11 runs in **five waves**. Wave 0 starts at once: the lead writes the records while four builders take the work that needs no answer. Then three waves of at most four builders in `bugaboo.win2` to `bugaboo.win5`, and the exit.

- **Wave 0 (now):** the small fixes the maintainer asked for on 2026-12-04 (WP-01); the lead's decision records, words, UX frames and the answers (WP-02, docs only); the light cuts of the slow reads of whole projects (WP-03); the leftovers of M10's views, small (WP-04) and with a design of their own (WP-05); and, asked for by the maintainer on 2026-12-04 after the UX review of search, search that stands out (WP-21); and, asked for by the maintainer on 2026-12-04 after the UX review of wide screens, room on wide screens and an easy way to connect AI apps (WP-20). None of them touches documents.
- **Wave 1 (four side by side, after WP-02):** the foundations in different places: folders, pages, files and versions on the server (WP-06), the page editor (WP-07), the virus check (WP-08) and the second file store (WP-09).
- **Wave 2 (four side by side):** what stands on documents: permissions with restricted folders and documents (WP-10), links, mentions, following and ready-made pages (WP-11), document search (WP-12), comparing and restoring versions, file locks, keeping and removal (WP-13).
- **Wave 3 (four side by side):** AI and MCP over documents (WP-14) and the screens: the *Documents* section with pages and the editor (WP-15), files, versions, locks, the trash and restrictions on screen (WP-16), finding and reaching documents (WP-17). **WP-14 lands after WP-12.**
- **Wave 4 (one, then one):** pictures and accessibility of the new screens (WP-18), then the exit (WP-19): sample part 10, ten people on pages, speed on 1 M issues, the long run of 0.7.0, the exit demo. WP-19's measurements run alone on a quiet computer.

| Wave | WP | Name | Model | Folder / branch | Features (owner in **bold**) | Depends on |
|------|----|------|-------|-----------------|------------------------------|------------|
| 0 | [WP-01](WP-01-the-small-fixes-of-2026-12-04.md) | The small fixes of 2026-12-04 | Sonnet | `bugaboo.win2` / `WIN2` | AUTH-01, AUTH-06, AUTH-09, THM-02, UX-01 (fixes) | nothing |
| 0 | [WP-02](WP-02-decision-records-words-and-answers.md) | Decision records, words, the UX gaps, the maintainer's answers | Opus (lead) | `bugaboo.win1` / `WIN1` | all of M11, as docs | the answers |
| 0 | [WP-03](WP-03-lighter-reads-of-whole-projects.md) | Lighter reads of whole projects | Opus | `bugaboo.win3` / `WIN3` | PERF-01, QRY-08, PLAN-06 (speed) | nothing; measures when quiet |
| 0 | [WP-04](WP-04-small-leftovers-of-the-views.md) | Small leftovers of the views | Sonnet | `bugaboo.win4` / `WIN4` | PLAN-06, ISS-08, CFG-03, PLAN-09 (fixes) | nothing |
| 0 | [WP-05](WP-05-leftovers-of-the-views-that-need-a-design.md) | Leftovers of the views that need a design | Opus | `bugaboo.win5` / `WIN5` | ISS-16, PLAN-06, PLAN-13 (fixes) | nothing |
| 0 | [WP-20](WP-20-room-on-wide-screens-and-connecting-ai-apps.md) | Room on wide screens and an easy way to connect AI apps | Opus | `bugaboo.win2` / `WIN2` | UX-01, PLAN-01, PLAN-06, CFG-03, QRY-06, TIME-04, SEC-04, CFG-08, AI-20, AI-22, AI-23, AI-24 (fixes) | nothing; asked for by the maintainer on 2026-12-04 |
| 0 | [WP-21](WP-21-search-that-stands-out.md) | Search that stands out | Opus | `bugaboo.win3` / `WIN3` | CFG-08, QRY-01, QRY-02, QRY-06, THM-01, THM-06, UX-01, UX-04, UX-05 (fixes) | nothing; asked for by the maintainer on 2026-12-04 |
| 1 | [WP-06](WP-06-folders-pages-files-and-versions-on-the-server.md) | Folders, pages, files and versions on the server | Opus | `bugaboo.win2` / `WIN2` | DOC-01, DOC-02, DOC-07, DOC-08 (server) | WP-02 |
| 1 | [WP-07](WP-07-the-page-editor.md) | The page editor | Opus | `bugaboo.win3` / `WIN3` | DOC-01 (editor), DOC-04 (chips in the editor) | WP-02 |
| 1 | [WP-08](WP-08-checking-files-for-viruses.md) | Checking files for viruses | Opus | `bugaboo.win4` / `WIN4` | **ATT-05** | WP-02 |
| 1 | [WP-09](WP-09-files-in-s3-compatible-storage.md) | Files in S3-compatible storage | Opus | `bugaboo.win5` / `WIN5` | **ATT-06** | WP-02 |
| 2 | [WP-10](WP-10-document-permissions-and-restricted-documents.md) | Document permissions and restricted documents | Opus | `bugaboo.win2` / `WIN2` | **DOC-03** | WP-06 |
| 2 | [WP-11](WP-11-links-mentions-following-and-ready-made-pages.md) | Links, mentions, following and ready-made pages | Opus | `bugaboo.win3` / `WIN3` | **DOC-04**, **DOC-06**; ISS-07, CF-08 (documents) | WP-06 |
| 2 | [WP-12](WP-12-document-search.md) | Document search | Opus | `bugaboo.win4` / `WIN4` | **DOC-05** | WP-06, WP-08 |
| 2 | [WP-13](WP-13-versions-file-locks-keeping-and-removal.md) | Versions compared and restored, file locks, keeping and removal | Opus | `bugaboo.win5` / `WIN5` | **DOC-02**, **DOC-07**, **DOC-08** | WP-06 |
| 3 | [WP-14](WP-14-ai-and-mcp-over-documents.md) | AI and MCP over documents | Opus | `bugaboo.win2` / `WIN2` | **DOC-09** | WP-10, WP-12 landed |
| 3 | [WP-15](WP-15-documents-on-screen.md) | Documents on screen: the section, pages and the editor | Opus | `bugaboo.win3` / `WIN3` | **DOC-01**; DOC-04, DOC-06 (screens) | WP-07, WP-10, WP-11 |
| 3 | [WP-16](WP-16-files-versions-locks-and-the-trash-on-screen.md) | Files, versions, locks, the trash and restrictions on screen | Sonnet | `bugaboo.win4` / `WIN4` | DOC-02, DOC-03, DOC-07, DOC-08, ATT-05 (screens) | WP-13, WP-15 frames |
| 3 | [WP-17](WP-17-finding-and-reaching-documents.md) | Finding and reaching documents: search, pins, the sidebar, *Home* | Sonnet | `bugaboo.win5` / `WIN5` | DOC-05 (screen), CFG-05 (documents) | WP-12 |
| 4 | [WP-18](WP-18-pictures-and-accessibility-of-the-document-screens.md) | Pictures and accessibility of the document screens | Sonnet | `bugaboo.win2` / `WIN2` | all document screens, in four themes | waves 1 to 3 |
| 4 | [WP-19](WP-19-sample-load-speed-and-exit-demo.md) | Sample part 10, ten people, speed, the long run, the exit demo | Opus | `bugaboo.win3` / `WIN3` | all of M11, proved end to end | WP-18 pushed |

Progress is kept only in [`docs/STATUS.md`](../../STATUS.md). A folder named for a later wave is taken when its package of the earlier wave has landed; if it has not, the lead gives the next free folder. The model column follows "The lead's routine", point 12, and the trial since M8: Opus for the server, permissions, the editor's conversion, files from strangers, AI, concurrency, speed diagnosis and work that needs a design; Sonnet where the package is an exact brief (WP-01: four fixes with their files; WP-04: small fixes with their files and tests; WP-16 and WP-17: screens whose frames, words and routes are fixed by WP-02 and waves 1 and 2; WP-18: pictures and their review); Haiku for the chores around them (re-runs, follow-up rows, notes commits, folder cleaning). The lead counts the fix rounds of each package and model.

## Every feature in exactly one package

PLAN-TRACE checks that every feature of the milestone is named; this table says which package **owns** each one (delivers it and proves it). Screens of a feature owned elsewhere name it too.

| Feature | Owner | Also on screen or proved in |
|---------|-------|-----------------------------|
| DOC-01 Documents per project | WP-15 | WP-06 (server), WP-07 (editor), WP-18, WP-19 |
| DOC-02 Versioning | WP-13 | WP-06 (a version for each save), WP-16 (screens), WP-19 |
| DOC-03 Permissions, with restricted folders and documents | WP-10 | WP-12, WP-14 (they read through it), WP-16 (screens), WP-19 |
| DOC-04 Links between documents and issues | WP-11 | WP-07 (chips in the editor), WP-15 (screens), WP-19 |
| DOC-05 Full-text search over pages and files | WP-12 | WP-17 (screen), WP-19 |
| DOC-06 Ready-made pages, changed in the screens | WP-11 | WP-15 (screens), WP-19 |
| DOC-07 Edit locks for pages, locks for files | WP-13 | WP-06 (pages under the lock), WP-16 (screens), WP-19 |
| DOC-08 Trash and keep rules | WP-13 | WP-06 (the trash), WP-16 (screens), WP-19 |
| DOC-09 AI and MCP | WP-14 | WP-19 |
| ATT-05 Virus check | WP-08 | WP-16 (a file waiting on a page), WP-19 |
| ATT-06 S3-compatible storage | WP-09 | WP-19 |

Two M features that named documents for later are completed here: ISS-07 (follow documents) and CF-08 (own fields on documents), both in WP-11 as M11-Q13 answers. CFG-05 (V1, M10) gets its document pins in WP-17.

## The packages in short

- **WP-01 (fixes; Sonnet, starts at once):** one shared field *Password again* on every form that sets a new password (M10-F216); the setup-code hint says that the file `setup-code.txt` exists only when Bugaboo runs as a service (M10-F218); the theme chosen before the first sign-in carries over to the new account, by setup, by an invitation and by signing up (M10-F219); the window *New issue* keeps its height while the project is typed (M10-F220). Also: the two fields that ask for one's current password (`account/ConfirmPasswordField.tsx`, `agents/PasswordAgain.tsx`) become one, so the name *Password again* is free for the new field.
- **WP-02 (lead, docs only):** the answers to M11-Q1…Q15, each written where it belongs. New decision records: **ADR-0051** *Documents* (folders, pages, files, versions, addresses, permissions and restricted documents, links and mentions, ready-made pages, the trash and keeping, what AI may do) and **ADR-0052** *Virus checks and S3-compatible storage*. Amendments: ADR-0011 and ADR-0009 (the editor, the conversion in Rust), ADR-0016 (documents and the text of files in the index), ADR-0019 (pages and file locks), ADR-0025 (the four document permissions), ADR-0032 (the scan step, the second store), ADR-0033 (following documents, mentions in pages; M10-F76), ADR-0013 and ADR-0042 (the three tools), ADR-0044 and ADR-0045 (documents at *Remove a person* and in the keep rules), ADR-0046 (backups with files in S3-compatible storage), ADR-0050 (pins of documents, the blocks of *Home*). The words of M11; the UX frames that are missing; the feature list wording of DOC-03, DOC-06 and DOC-08 as the answers say.
- **WP-03 (speed; Opus):** the light cuts of M10-F150 to F153: the reads of whole projects (the board of the biggest project, the totals, the time totals, the counts of releases), measured alone on a quiet computer; the known gaps shrink or stay, never grow.
- **WP-04 (fixes; Sonnet):** M10-F91 (*Only this project* on the board), F95 (*Show more* in the query cache), F103 (*Undo* for each change of a release), F106 (one edge scroll for every drag, with a desktop WebKit run), F127 (bars in the colours of their status group or priority), F131 (a box held at its span after a later read).
- **WP-05 (design; Opus; migration 75):** M10-F61 and F66 (accepted warnings by their cause; the sentence of *Cannot fit* on the due day), F94 (*Customize › Card* for a project's own permission), F111 (the words of the map's lines kept apart), F203 (*Kinds shown* kept with a saved search), F207 (TXT-TERMS knows where a term applies).
- **WP-20 (wide screens and AI apps; Opus; asked for by the maintainer on 2026-12-04):** three kinds of page instead of one column of 960: work pages as wide as `size-page-work`, settings pages as wide as `size-page-settings`, reading pages as today; a gutter that grows with the window; a board that shows every column, a wider timeline, a low window that shows more rows, wider Details and side panel on a big screen, matrices of the settings without sideways scroll; UX §3.1 and the tokens made to agree. *My settings › Connect an AI app* with the address of `/mcp` and the text to copy for Claude Code, Claude Desktop and other apps; the switch of AI apps in a topic of its own; Quick search, help, *Access keys*, the AI guide and `/connect` lead to it; the 401 of an access key on `/mcp` settled with a test. The phone does not change.
- **WP-21 (search; Opus; asked for by the maintainer on 2026-12-04):** Quick search with one big box, a footer of its keys, rows that say their kind and place, the letters that matched marked in the new color `found` (UX R4), one height while typing, an edge in the dark themes and a stronger dialog shadow, and a way on when nothing is found (*Search all issues for …*, *Create issue …*); a words box first in every filter bar and on the Search page (UX §4.3); the bar in one box with filled filter buttons; *Did you mean* as a button, the note of the last search that waits, a mistake in the address and no match that teach; *Show as* as a group of radio buttons and its icon on the saved searches of the sidebar; *Add filter* that takes letters at once, in groups with icons. *Recent* in Quick search is WP-17's *Recently opened*, which WP-17 adds as a source; *Ask in your own words* joins the no-match state when QRY-09 is built.
- **WP-06 (DOC-01, DOC-02, DOC-07, DOC-08 on the server; migration 76):** the *Documents* of a project: folders nested to any depth, pages and files, each with its versions (author, time, change note); a page saved under its edit lock; a file uploaded through `bb-files`; move and rename inside the project; delete to the trash and restore; the four new permissions in the catalogue (M11-Q2), at project level only; the addresses that survive a rename and a move (M11-Q4); keep kinds and person links.
- **WP-07 (the editor; Opus):** Markdown to the editor's document and back in `bb-markdown`, exposed by `bb-wasm`; the Tiptap editor with exactly the schema `bb-markdown` renders (heading, bold, list, checklist, table, image, code, link, chip), in a chunk of its own loaded on first use; the round-trip property tests; the controller of long text (`long-text.ts`) under it; SEC-RICHTEXT grows.
- **WP-08 (ATT-05; migration 77):** the scan step of the port: a file is *Waiting for its check* until the virus check says it is clean, and *Held back* when it is not; the ClamAV daemon reached by its own small protocol (M11-Q11); every file, attachments and documents alike; the setting, the status page, the security log; a fake scanner for the tests.
- **WP-09 (ATT-06; migration 78 if needed):** a second adapter of `FileStore` for S3-compatible storage; the one suite of the port runs against both stores; `bugaboo files move` copies the files from one store to the other and checks each; backups hold the files from either store (M11-Q12); the settings and the status page.
- **WP-10 (DOC-03; migration 79):** documents inherit the permissions of their project; a folder or a document can be *Restricted* to chosen groups (M11-Q1), which its sub-folders and documents inherit; every read of documents (tree, page, file, version, link, chip, search, assistant) goes through one rule; SEC-MATRIX grows by the documents and by the property tests of a restricted document; M10-F206.
- **WP-11 (DOC-04, DOC-06; ISS-07, CF-08 for documents; migration 80):** a page that names an issue is linked to it, and a person may link a document to an issue by hand (M11-Q5); the issue's *Documents* block; chips resolved for the reader; mentions in a page notify like mentions in a comment; following a document; own fields on documents; ready-made pages for the organization, changed in the screens (M11-Q6).
- **WP-12 (DOC-05; migration 81):** pages, document names and the text inside PDF and text files in the text index, each a row with its source, read out of the file in the child process; *Search documents* of a project and of every project the reader sees; Quick search finds documents by name; nothing from a restricted or hidden document; a file held back by the virus check is not read.
- **WP-13 (DOC-02, DOC-07, DOC-08; migration 82):** compare two versions of a page (the words, as *Show changes* does) and of a file (side by side); *Restore* makes a new version; *Delete this version* for good with *Manage versions* (M11-Q8); *Lock for editing* of a file (M11-Q7); the trash of documents and their keep rules (M11-Q3); documents at *Remove a person* and in *Download my data* (M10-F212, F213, F215).
- **WP-14 (DOC-09):** the tools `search_documents` and `get_document` (reads) and `create_page` (a change, with its preview, marked *Written with the assistant*); the assistant answers from documents through them, with the reader's rights and without the projects kept from AI (M11-Q10); *Undo my run* takes back a page an agent made (M10-F12).
- **WP-15 (DOC-01 on screen):** the *Documents* section of UX design §4.8: the tree (drag to move, and *Move to …*), a page with its contents, related issues and versions, the editor with its toolbar and chips, *New page* from a ready-made page, the ready-made pages in *Organization settings*, the issue's *Documents* block, the phone's folder list first.
- **WP-16 (screens):** a file with its preview, *Upload new version*, *Lock for editing* and its badge; the versions panel, *Compare* and *Restore*; *Waiting for its check* and *Held back* on a file and an attachment; the trash of documents; *Restricted* on a folder and a document with its groups.
- **WP-17 (screens):** *Search documents*; documents in Quick search; *Pin to sidebar* for a page, a file and a folder; the pages of a project in the sidebar (M10-F102), pins moved by drag (M10-F80) and in the narrow sidebar (M10-F81), *Pinned* that folds to the room left (M10-F84); the fixed blocks *Mentions* and *Recently opened* on *Home* (M10-F122).
- **WP-18 (all new screens):** TEST-VISUAL grows by the document screens in the four themes on a computer and a phone; TEST-A11Y grows by the tree's drag and its typed way, the editor's toolbar and keys, and the compare view.
- **WP-19 (exit):** sample part 10; ten people on pages and files; the new scenarios on 1 M issues; the measurement of WP-03's cuts; the long run of 0.7.0; the exit demo.

## Why the waves are in this order

Wave 0 first, because the answers decide what a restricted document is, how long a file lock lasts, what the trash keeps and which library talks to S3. Four builders use the time: the fixes the maintainer asked for, the speed cuts the maintainer accepted for M11 and the leftovers of M10 need no answer and touch no document code. Wave 1 lays four foundations in different places: documents a new record with its tables (`bb-core`, a new `bb-app::documents`, `bb-store`), the editor `bb-markdown`, `bb-wasm` and a new feature folder, the virus check and the second store the port of `bb-files`. Wave 2 needs documents: permissions narrow every read of them, links and ready-made pages add records beside them, search indexes them, versions and locks work on them. Wave 3 needs wave 2: the AI tools read through permissions and search; the screens draw the routes that then answer. Wave 4 compares every new screen in the four themes once every screen exists, and the exit proves everything together; WP-19's measurements start only when WP-18 has pushed its last change, because both run browser tests (one full run at a time, "The lead's routine", point 6).

**Shared files, one entry each; rebase conflicts expected:** the packages of a wave each add their entries to `crates/bb-core/src/settings/catalog.rs`, `crates/bb-store/src/migrations/mod.rs` and its list `list.rs`, `crates/bb-api/src/router.rs`, `crates/bb-policy/src/catalogue.rs` (WP-06 the four permissions), `bb_app::jobs::JobKind`, the tool registry of `crates/bb-app/src/ai/` (WP-14 only), `keeping::KEEP_KINDS`, the editable records of `bb-app::editing`, `messages/en.json`, `web/app/src/shared/paths.ts` and `web/app/src/features/shell/`, and nothing else in those files. The one who lands later rebases and keeps both. **Migrations given out:** 74 (WP-04, a board of only this project), 75 (WP-05, the options of the view *Map*), 76 (WP-06, documents), 77 (WP-08, the check of a file), 78 (WP-09, only if the store needs a column), 79 (WP-10, restricted documents), 80 (WP-11, links, follows, own fields, ready-made pages), 81 (WP-12, the text of documents in the index), 82 (WP-13, file locks and the keep period of documents). WP-03 adds none, and WP-17 only if *Recently opened* needs a table of its own; if a measurement asks for an index, the lead gives out the next free number. None depends on another (architecture §7, *Storage types*).

**New dependencies:** Tiptap and the ProseMirror packages it needs (WP-07; ADR-0009 chose it, the register entries come with it); the S3 client of M11-Q12 (WP-09). None in the browser that parses Markdown. A package that finds it needs another stops and asks (coding-standards §5).

## Follow-ups handled in M11

| Follow-up | Package |
|-----------|---------|
| M10-F216 (*Password again*), F218 (the hint on the setup code), F219 (the theme before the first sign-in), F220 (the height of *New issue*); the maintainer, 2026-12-04 | WP-01 |
| M10-F150, F151, F152, F153 (the reads of whole projects; "optimize lightly in M11"), and with them F52, F53, F104, F126 where the same read decides | WP-03 (measured in WP-19) |
| M10-F91, F95, F103, F106, F127, F131 | WP-04 |
| M10-F61, F66, F94, F111, F203, F207 | WP-05 |
| M10-F206 (the matrix counts a 400 as allowed; the next package that touches the permission matrix) | WP-10 |
| M10-F212, F213, F215 (*Download my data* and *Remove a person*, which documents touch) | WP-13 |
| M10-F12 (the preview of *Undo my run*; the next package that touches it) | WP-14 |
| M10-F80, F81, F84 (pins), F102 (the pages of a project in the sidebar), F122 (*Mentions* and *Recently opened* on *Home*) | WP-17 |
| M10-F76 (an e-mailed search and an issue that newly enters it; the next amendment of ADR-0033) | WP-02 records the decision in that amendment |

**Not taken into M11:** M10-F54 (the time of a box route; a security package after the first release), F60 (drivers over a whole search), F90 (the group of a status column; it needs a rule first), F100 (releases in the server's calendar), F110 (a map of more than 200 issues), F124 (the search bar inside a form), F128 (M13), F205 (board columns by release; a server change of its own), F210 (M12), F211 and F214 (one crate both xtask and the code read; M11 adds marks, it does not change DATA-MARKS), F158 and F209 (the first load in WebKit; no package of M11 touches the first load, and WP-07 keeps the editor out of it). M3-F49 (a long text for projects) waits on: documents do not need it. M9-F161 stays an accepted risk; WP-02 writes that it covers reading the text of a file too.

## Checks added or grown in M11

Each follows "Adding a rule" of [architecture §10](../../architecture/10-checks.md): the rule written where it belongs with `Enforced by: <ID>`, the entry in `tools/checks/catalog.toml`, the code in `xtask/src/checks/`, and its bad and good examples in `tools/checks/fixtures/<ID>/`. The META checks fail until all four are there.

- **SEC-MATRIX, documents** (WP-06, WP-10; grown). Rule: DOC-03, PRIV-13, written into architecture §12 (*Documents (M11)*). Code: every document route for every starting role, an access key and a member and an outsider of a restricted folder, on both databases; beside it the named property tests `doc_03_nothing_tells_of_a_restricted_document` (random trees of folders and documents with random restrictions: the tree, a page's links, an issue's *Documents* block, the search and the tools answer exactly as for the tree with the hidden documents taken out) and `doc_04_a_chip_shows_only_an_issue_the_reader_sees`. The check fails when the property tests are missing or switched off.
- **SEC-RICHTEXT** (WP-07; grown). The editor converts through `bb-markdown` only: no Markdown or HTML library in the browser's lockfile (`@tiptap/markdown`, `prosemirror-markdown`, `markdown-it`, `marked` named in the check), no `setContent` with HTML, and the round trip of the sanitizer corpus through the editor's document gives the same Markdown. Examples: an editor set from an HTML string (bad), from the converted document (good).
- **TEST-UPLOADS** (WP-08, WP-09; grown). One suite of the port `FileStore` runs against the disk and the S3-compatible store (a fake server in `bb-testing`); a file is given to nobody before its check; the EICAR test string is held back; a scanner that does not answer holds the file back and says so.
- **TEST-EDIT-LOCKS** (WP-06, WP-13; grown). The page scenarios: two people on one page, *Ask … to finish*, *Edit anyway*, a save after a restore, a page moved while it is edited.
- **TEST-VISUAL and TEST-A11Y** (WP-18; grown). The document screens in the four themes on a computer and a phone; the tree's drag named in `drag-kinds.ts` with *Move to …*; the editor's toolbar reachable by keys.
- **ARCH-AI-TOOLS** (WP-14; grown by entries). `search_documents` and `get_document` declare *read*; `create_page` declares *change* and has `ai_21_preview_create_page`.
- **ARCH-PERMS, DATA-MARKS, ARCH-NO-COUNTERS** (WP-06, WP-10, WP-11, WP-13; grown by entries). The four permissions with their sentences and routes; every new table with its marks and person links; no count of a folder or a search that holds hidden documents.
- **PERF-BENCH and PERF-N1** (WP-19; grown by scenarios): `document-folder-of-a-big-project`, `document-page-with-forty-chips`, `document-versions`, `issue-page-with-documents`, `document-search-biggest-project`, each on a budget that exists; the text of a big PDF, a virus check and a copy to S3-compatible storage written down; a folder of forty documents makes as many statements as a folder of five.
- **TEST-CONCURRENT** (WP-19; grown by scenarios): pages and files under ten people.

## Reviews

Every package gets a code review with the SSOT/DRY/ODR gate, with a fresh reviewer for each fix round. **Security review** (Opus, fresh): WP-06 (the routes, the addresses, files of documents through `bb-files`), WP-07 (the editor and the conversion: nothing the renderer would refuse reaches a page), WP-08 (a file nobody may get before its check; the protocol with the daemon), WP-09 (the keys of the store, a file read back that is not what was stored), WP-10 (restricted documents, before its merge), WP-11 (a chip and a link that tell nothing more than the reader sees), WP-12 (the text of hostile files, hits from hidden sources), WP-14 (what the assistant and AI apps are given). **Privacy review** (Opus, fresh): WP-11 (mentions, following), WP-13 (keeping, removal, *Download my data*), WP-14 (documents sent to an AI provider). Screens (WP-04, WP-15 to WP-18) get a UX review from pictures in the four themes on computer and phone against UX design §1.1, §7 and the frames of WP-02, and a look at frame samples for anything that changes in place (§6.4).

## The exit demo

As written in 04-milestones (M11), broken into steps, with the other features proved too. Each step is a test in `web/app/e2e/m11-exit-demo.spec.ts` titled by its number and a plain sentence, with pictures in the four themes on computer and phone (WP-19).

1. **"Lea writes a page that mentions issues"**: in *Website › Documents › Specs* she makes *Password reset* from the ready-made page *Specification*, types WEB-142 and WEB-147 and sees them as chips with their status; she saves with a change note; WEB-142's page lists *Password reset* under *Documents*. *Login flow* of the sample, with its seven versions, is the page of steps 2 and 4.
2. **"Ben sees no chip for an issue he may not see"**: on the same page the ID of an issue in a project Ben has *No access* on is plain text for him, and its issue shows him no link back.
3. **"Ben and Lea edit one page"**: Ben starts typing; Lea sees *Ben is editing*, asks him to finish, and saves after him; a stale save gets *Compare and save*. Ben, not Ana: in the sample Ana is a Contributor on *Website*, who sees documents but changes none (ADR-0051), and the demo follows what the sample can do.
4. **"Lea compares two versions and restores one"**: she picks versions 5 and 7, sees the words that changed, and *Restore* makes version 8 from version 5; nothing is lost.
5. **"Lea locks a file"**: she locks `wireframes.pdf`; Ana sees who locked it and since when and cannot upload a new version; Lea uploads hers and lets go.
6. **"Ana finds text inside a PDF"**: *Search documents* finds a word that stands only inside a PDF; Ben does not find it, because its folder is restricted to the *Design* group.
7. **"A file waits for its virus check"**: with the scanner of the tests a new file shows *Waiting for its check* and then its preview; a file with the test string is *Held back* and nobody can download it.
8. **"The files live in S3-compatible storage"**: after `bugaboo files move`, the same pages, files and previews open from the fake store, and a backup holds them.
9. **"The assistant answers from the handbook"**: Ana asks how a release is made; the answer names the page *Release checklist* it read; a page of a restricted folder is never given to it; Lea has the assistant make a page, with a preview first, marked *Written with the assistant* (a Contributor such as Ana makes no page).
10. **"A deleted folder comes back"**: Lea deletes *Old specs*, finds it in the trash with its pages and files, and restores it.
11. **"Ana reaches her documents fast"**: she pins *Login flow*; it stands under *Pinned* and under *Recently opened* on *Home*, and Quick search finds it by its name.

## Words of M11

The words of M11 are in [the glossary](../../glossary.md) since 2026-12-04, each with what not to say (TXT-TERMS): *Folder*, *Ready-made page*, *Change note*, *Compare*, *Restore*, *Delete this version*, *Unlock*, *Keep it locked*, *Restricted*, *Mentioned in*, *Link a document*, *Link an issue*, *Related issues*, *Search documents*, *Recently opened*, *Virus check*, *Waiting for its check*, *Held back*, *File storage* (*This computer*, *S3-compatible storage*), *Move files*, *Password again* and the four permissions *See documents*, *Change documents*, *Delete documents*, *Manage versions*. *Documents*, *Version*, *Lock for editing*, *Visibility* and *Pinned* grew.

## Questions for the maintainer

Each question has its options and the lead's recommendation with the reason. The answers are written by WP-02 where they belong.

**Decided (2026-12-04): the maintainer took every recommendation below.** Nothing is cut up front; M11-Q14 is the order of cuts if wave 3 runs late.

**M11-Q1: Can a folder or a document be closed to people who see the project?** DOC-03: "Permissions are inherited from the project, with overrides per folder and per document. Restricted documents use the same visibility groups as restricted issues (SEC-05)." Restricted issues come in M12.

- Options: (a) M11 builds *Restricted* for folders and documents with visibility groups (chosen groups only), and M12 uses the same rule for issues; (b) M11 has no restriction: documents follow the project only, and restricted documents come with restricted issues in M12; (c) an override may also give a role more on a folder than the project gives.
- **Recommendation: (a), narrowing only.** A handbook or a contract folder that only HR or the leads may read is the reason people ask for documents in a tracker, and it is the same rule SEC-05 needs: built once now, used twice. An override never gives more than the project, so the checks of the project stay the upper bound; a sub-folder and a document inherit the restriction of their folder and may narrow it further, never widen it. Outside the groups nothing tells of a restricted document: no name, no count, no chip, no hit, nothing the assistant is given.
- **Answer (2026-12-04):** as recommended: (a), narrowing only. *Restricted* for folders and documents with chosen groups; a sub-folder and a document inherit it and may narrow it, never widen it; nothing tells of a restricted document outside its groups; M12 uses the same rule for issues. Written in ADR-0051, decisions 6 and 7; ADR-0025, amendment 2026-12-04; the glossary (*Restricted*, *Visibility*); the feature list (DOC-03); UX design §4.8.

**M11-Q2: Which permissions, and who has them at the start?** DOC-03: "Viewing, editing, deleting and managing versions are separate permissions."

- **Recommendation:** four project permissions: ***See documents*** (Administrator, Project lead, Team member, Contributor, Viewer), ***Change documents*** (make and change folders, pages and files, upload, lock a file; Administrator, Project lead, Team member), ***Delete documents*** (to the trash, and restore; Administrator, Project lead, Team member) and ***Manage versions*** (delete one version for good, M11-Q8; Administrator, Project lead). Guests and HR start without any; an organization may give Guests *See documents*. *Restricted* is set by whoever may *Decide who has which role* in the project, because it is a decision about access. *Edit anyway* on a page is the permission that exists (*Take over text someone else is editing*).
- **Answer (2026-12-04):** as recommended. *See documents*, *Change documents*, *Delete documents* and *Manage versions* with the starting roles above; *Restricted* is set by whoever may *Decide who has which role*; *Manage versions* is of kind *Manage* and no key holds it. Written in ADR-0051, decision 5; ADR-0025, amendment 2026-12-04; the glossary.

**M11-Q3: What do the trash and "retention rules per project" do?** DOC-08: "Trash with restore, and retention rules per project." ADR-0045 says a keep period is a minimum, business records are deleted only by an administrator, the trash empties itself after 30 days, and rules per project are "not now".

- Options: (a) documents are business records: kept until somebody deletes them; the trash empties itself after its period as for issues; a project may set a longer **keep period** for its documents, during which no document or version of it can be deleted for good (not from the trash, not by *Delete this version*); after it, an administrator deletes old documents with *Delete them*, as for time entries; (b) a project may also make Bugaboo delete documents older than a period by itself; (c) one rule for the whole organization only.
- **Recommendation: (a).** It keeps the maintainer's rule that business data is deleted only on purpose, and gives a project with contracts or audits the one thing it needs: a guarantee that nothing goes too early. DOC-08 is reworded to "Trash with restore, and a keep period per project". The trash of documents is one row of `KEEP_KINDS`; the keep period of documents another, with the organization's period as the floor of a project's.
- **Answer (2026-12-04):** as recommended: (a). Documents are business records; the trash empties itself after its period; a project may set a longer keep period for its documents, inside which nothing is deleted for good; after it an administrator uses *Delete them*. The organization's period starts as *none* (ADR-0045, amendment). Written in ADR-0051, decision 11; ADR-0045, amendment 2026-12-04; the feature list (DOC-08); UX design §5.7.

**M11-Q4: What is the address of a document?** UX design §2.1 draws `/p/WEB/docs/specs/login-flow`, by the names of its folders. A rename or a move would break every link people pasted elsewhere.

- Options: (a) the address by names, as drawn, with the old address sent on to the new one after a rename or a move; (b) a short random ID with the name after it, `/p/WEB/docs/K7Q2X/login-flow`, where only the ID counts.
- **Recommendation: (b).** A link keeps working through every rename and move without a table of old addresses, says nothing about folders the reader may not see, and still reads well. The ID is random (no counting, PRIV-13). UX design §2.1 is changed.
- **Answer (2026-12-04):** as recommended: (b). `/p/WEB/docs/<id>/<name>`, where only the random ID counts. Written in ADR-0051, decision 2; UX design §2.1.

**M11-Q5: What links a document to an issue, and who sees the link?** DOC-04: "Links between documents and issues, in both directions."

- **Recommendation:** two ways. A page that names an issue in its newest version is linked to it by itself (*Mentioned in*); and anybody who may change a document or the issue may link them by hand (*Link a document*, *Link an issue*), which also works for files. An issue's *Documents* block and a page's *Related issues* list only what the reader may open on both ends. A link is removed with the mention or by hand; a document in the trash shows its links to nobody.
- **Answer (2026-12-04):** as recommended. *Mentioned in* by the server and links by hand (*Link a document*, *Link an issue*), each shown only where the reader may open both ends. Written in ADR-0051, decision 8; the glossary; UX design §4.4 and §4.8.

**M11-Q6: Where do ready-made pages live, and who changes them?** DOC-06: "Page templates (specification, runbook, meeting notes, release checklist), editable in the UI." The glossary keeps *template* out of the screens.

- **Recommendation:** they are called ***Ready-made pages***. They belong to the organization: the four of DOC-06 to start with, changed, added and removed in *Organization settings › Ready-made pages* by people with *Change organization settings*. *New page* offers them, and an empty page. A page made from one is a copy; changing the ready-made page later changes no page. No ready-made pages per project in M11.
- **Answer (2026-12-04):** as recommended. *Ready-made pages* of the organization, changed in *Organization settings › Work › Ready-made pages*; a page made from one is a copy; none per project. Written in ADR-0051, decision 9; the glossary; the feature list (DOC-06); UX design §4.8 and §5.1.

**M11-Q7: How long does a file lock last, and who can let go of it?** DOC-07: "Files can be locked for editing while someone works on them outside Bugaboo."

- **Recommendation:** the lock holds until its holder uploads a new version (with *Keep it locked* as a choice) or lets go, or for at most 7 days, after which it ends by itself and the holder is told. While it holds, only the holder uploads a new version, moves, renames or deletes the file; others see who locked it and since when, and may *Ask … to finish*. A person with *Delete documents* may let go of someone else's lock, which tells the holder and is written to the security log, as for *Edit anyway*. A lock ends at *Switch off* and *Remove a person*.
- **Answer (2026-12-04):** as recommended. A file lock holds until a new version (or *Keep it locked*), *Unlock* or 7 days; *Delete documents* may unlock somebody else's, told and logged; it ends at *Switch off* and *Remove a person*. Written in ADR-0051, decision 10; ADR-0019 and ADR-0044, amendments 2026-12-04; the glossary (*Lock for editing*, *Unlock*, *Keep it locked*); UX design §4.8.

**M11-Q8: What is a version, and can one be deleted?** DOC-02: "every save or upload creates a version".

- **Recommendation:** each *Save* of a page and each upload of a file makes a version, with its author, time and an optional change note; a draft is not a version. *Compare* shows the words that changed between two versions of a page and two versions of a file side by side (their previews; the text of a text file as words). *Restore* makes a new version from an old one, so nothing is lost. One version can be deleted for good with *Manage versions*, for a file uploaded by mistake (a password in a screenshot): the security log records who and which document, never the content; the newest version cannot be deleted, and nothing inside a project's keep period (M11-Q3).
- **Answer (2026-12-04):** as recommended. A version for each save and upload with its author, time and *Change note*; *Compare*, *Restore*, and *Delete this version* with *Manage versions*. Written in ADR-0051, decision 4; the glossary; UX design §4.8.

**M11-Q9: What does document search find, and where?** DOC-05: "Full-text search over pages and file contents (PDF and text in V1, Office formats in L), with results filtered by permissions." DOC-10 (later) names "documents in search".

- **Recommendation:** *Search documents* in a project's *Documents* and over every project the reader sees, by words (the rules of ADR-0016: no stemming, a word with `*`), finding names, the newest version of each page, and the text inside the newest version of PDF and plain-text files (at most the first 1 MiB of text of a file). Quick search finds documents by name. The search language of issues does not find documents; that is DOC-10. Text of scanned PDFs (pictures of text) is not read.
- **Answer (2026-12-04):** as recommended. Names, the newest version of each page and the first 1 MiB of text of the newest PDF and plain-text files, read in the child process; Quick search by name; no search language for documents. Written in ADR-0016, amendment 2026-12-04; ADR-0051, decision 13; UX design §4.8 and §6.2.

**M11-Q10: How does the assistant answer from documents, and what may AI write?** DOC-09: "the assistant can answer questions over documents (retrieval filtered by permissions), and MCP gets `search_documents`, `get_document` and `create_page`."

- Options for reading: (a) the assistant uses the tools `search_documents` and `get_document` and answers from what they return; (b) also a store of embeddings for searching by meaning, which needs a new library and sends every document to the provider of the embeddings.
- **Recommendation: reading (a); writing only new pages.** Retrieval is the document search, with the reader's rights and without the projects kept from AI, so nothing new leaves the organization beyond what a question needs. `create_page` makes a new page with a preview and *Written with the assistant*; AI apps for a person and agents with *Change documents* may call it; no tool changes or deletes an existing page or a file in M11. The answer names the pages it read.
- **Answer (2026-12-04):** as recommended: reading (a), writing only new pages. `search_documents`, `get_document` and `create_page`; the answer names its pages. Written in ADR-0051, decision 13; ADR-0013 and ADR-0042, amendments 2026-12-04.

**M11-Q11: How does the virus check work?** ATT-05: "Optional malware-scanning hook (ClamAV), with files quarantined until scanned."

- **Recommendation:** off at the start. When an administrator gives the address of a ClamAV daemon (`clamd`, by TCP or a Unix socket), every new file (attachments and documents) waits as *Waiting for its check*: nobody can download it or see a preview, and the person who added it sees why. A clean file becomes usable; a file found harmful is ***Held back***: nobody can get it, the person who added it and the administrators are told, the security log records it, and an administrator may delete it (it is not deleted by itself). When the daemon does not answer, files wait and the status page says so; nothing is let through unchecked. Files stored before the check was switched on are checked once by a job when it is switched on. Bugaboo talks to the daemon by its own short protocol (`INSTREAM`), so no library is added.
- **Answer (2026-12-04):** as recommended. Off at the start; ClamAV by its own protocol; *Waiting for its check* and *Held back*; fail closed; files stored before checked once. Written in ADR-0052, decisions 1 to 7; ADR-0032, amendment 2026-12-04; the glossary; UX design §4.4, §4.8 and §5.1.

**M11-Q12: Which library talks to S3-compatible storage, and what does a backup hold?** ATT-06: "local disk (default) or S3-compatible". The tech stack names `object_store`. A backup today holds the files (ADR-0046).

- Options for the library: (a) `object_store` (Apache Arrow), as the tech stack says; (b) our own small client on `ureq` with the signatures of S3 written by hand.
- Options for backups: (a) a backup holds every file whatever the store, so a restore needs nothing else; (b) a backup with files in S3-compatible storage holds the database only, and the store keeps its own copies.
- **Recommendation: library (a), backups (a).** Signing requests, uploads in parts and the many S3-compatible servers have edge cases a well-used library already handles, and the tech stack chose it; its weight is checked (DEP-SBOM, the size of the program) before it is added. One rule for backups is simpler to trust: a restore of a backup works without the store. `bugaboo files move` copies files between the stores in both directions and checks every one; the server does not start with files missing from the store it is set to.
- **Answer (2026-12-04):** as recommended: library (a), backups (a). `object_store`; every file read back checked; `bugaboo files move`; a backup holds every file whatever the store. Written in ADR-0052, decisions 8 to 12; ADR-0032 and ADR-0046, amendments 2026-12-04; the glossary (*File storage*, *Move files*); UX design §5.1.

**M11-Q13: Do documents have followers and own fields?** ISS-07 (M) says "Follow issues (and documents)"; CF-08 (M) says own fields work "also on … documents"; both were left for when documents come (M3 README).

- **Recommendation: yes to both, small.** A person may follow a document and hears of each new version, as of an issue; a mention in a page tells the person as a mention in a comment does, as UX design §4.1 draws. Own fields may be made for documents with the same field types and permissions and are shown and set in the side panel of a page or file; search of documents by own fields waits (DOC-10). They are the first cut if the milestone runs late (M11-Q14).
- **Answer (2026-12-04):** as recommended. Following documents, mentions in pages, own fields on documents in the side panel; these are the first cut. Written in ADR-0051, decision 12; ADR-0033, amendment 2026-12-04; UX design §4.1 and §4.8.

**M11-Q14: What is cut if M11 is too big?** Eleven features, nineteen packages, two new kinds of store.

- **Recommendation:** no cut up front. If wave 3 runs late, cut in this order: (1) own fields on documents (M11-Q13), (2) the side-by-side compare of two file versions, keeping the compare of pages, (3) the check of files stored before the virus check was switched on. The features stay whole without them.
- **Answer (2026-12-04):** as recommended. No cut up front; if wave 3 runs late, cut own fields on documents, then the side-by-side compare of files, then the check of files stored before. Written in ADR-0051, decision 12, and ADR-0052, decision 6.

**M11-Q15: What stays out of M11?**

- **Recommendation:** the list below.
- **Answer (2026-12-04):** as recommended. The list below stays out. Written in ADR-0051, decision 14, and the section that follows.

## What stays out of M11 (M11-Q15)

Each item keeps its place in the feature list and the plan:

- **Editing together at the same moment, approval of documents, and documents in the search language of issues** (DOC-10, later).
- **The text of Office files and of scanned PDFs** (DOC-05: Office in L; pictures of text need recognition).
- **Restricted issues** (SEC-05, M12): the rule of M11-Q1 is built for documents; issues use it in M12.
- **Live updates** of pages and folders (ISS-14, M15): a screen shows what it read and reads again on a change of its own, on focus and on *Refresh*; the check of versions every 30 seconds catches what others changed (ADR-0019).
- **Documents outside a project**, moving a document to another project, and links that let people outside the organization read a document.
- **Ready-made pages of a project**, and AI tools that change or delete an existing page or file.
- **Other virus scanners than ClamAV**, and other stores than the disk and S3-compatible storage.
- **Exporting a folder as one file**; it comes with the export of all data (COMP-12, M14).

## What the maintainer still does

- **Before wave 1:** answer M11-Q1…Q15 on the question page (link outside the repository); look at the mocks of M11-Q1 (a restricted folder for an insider and an outsider), Q4 (the address), Q5 (*Documents* on an issue, *Related issues* on a page), Q7 (a locked file), Q8 (compare) and Q11 (*Waiting for its check*, *Held back*) on it. Wave 0 runs meanwhile. Done 2026-12-04: every recommendation taken.
- **During wave 3:** look at the first pictures of the *Documents* section and the editor when the lead posts them (UX quality gate).
- **At the exit:** try the demo, approve on the review page; the lead then signs and publishes the release 0.7.0.

## Risks

- **The editor changes a page that nobody changed.** A Markdown text that the editor reads in and writes out differently would make a new version on every save and break *Compare*. WP-07 makes the conversion one module in Rust with a round-trip property test over the sanitizer corpus and generated texts, and a page whose text the editor cannot hold opens as text with a sentence that says why, never silently changed.
- **A restricted document as a leak.** A name in a search hit, a chip, a count of a folder, a link on an issue, a sentence of the assistant: each is a way out. One rule reads every document (WP-10), and the property test compares every answer with the tree that has the hidden documents taken out.
- **Hostile files read for their text.** A PDF built to crash or hang its reader is read in the child process with the limits of the previews; on Windows it holds the rights of the server's account (M9-F161, accepted). WP-12 measures the text of the largest PDF the limits allow and writes the length down.
- **The virus check closes the door.** Fail closed means a daemon that stops holds every new file. The status page, a notice to administrators and a sentence on each waiting file say so; switching the check off lets the waiting files through only after an administrator confirms.
- **A second store with its own failures.** Network errors, a bucket that changed, a file that comes back different. The suite of the port runs against both stores, every file read back is checked against its SHA-256, and `bugaboo files move` checks each copy before the setting changes.
- **Size.** Eleven features in nineteen packages, five of them leftovers. The cuts of M11-Q14 are ready, and wave 0 takes the leftovers before the documents start.
