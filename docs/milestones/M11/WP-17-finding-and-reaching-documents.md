# WP-17 — Finding and reaching documents: search, pins, the sidebar, *Home*

**Wave 3 · Folder / branch:** `bugaboo.win5` / `WIN5` · **Model:** Sonnet (screens on routes that exist, with the frames of WP-02; one small server change named below)
**Features:** DOC-05 (screen), CFG-05 (documents join the pins), CFG-03 (the fixed blocks of *Home*). UX design §3.1, §3.3, §4.1, §4.8, §6.2 and the frames of WP-02. Follow-ups M10-F80, F81, F84, F102, F122.

## Goal

People find and reach documents quickly: *Search documents* in a project and across projects, documents in Quick search, documents pinned to the sidebar, a project's pages (*Documents*, *Releases* and the others) under the project in the sidebar, and *Home* with its two fixed blocks *Mentions* and *Recently opened* above the person's boxes.

## Where

- **Owns:** *Search documents* (`web/app/src/features/documents/search/`), documents in Quick search (`web/app/src/features/shell/quick-search-*`), the pin kinds *page*, *file* and *folder* (`crates/bb-core/src/pin.rs`, the pins' rule of sight through WP-10's rule; no migration, the kind is a value), *Pin to sidebar* on a document and a folder, the project's pages in the sidebar (`Sidebar.tsx`, `sidebar-sections.ts`), dragging a pin and its typed way (`drag-kinds.ts`), pins in the narrow sidebar with their menu, *Pinned* folding to the room left, the blocks *Mentions* and *Recently opened* of *Home* (`web/app/src/features/home/`, the read of recently opened issues and documents for the person), `userDocs/` for search, pins and *Home*.
- **Does not touch:** the search read (WP-12), the dashboards' boxes.

## What is decided

- ***Search documents*** stands at the top of a project's *Documents* and on its own page for every project; a hit shows the document's name, its folder path as far as the reader sees it, where the words were found and the piece of text; pages of hits with *Show more*, no total.
- **Quick search** lists documents in their own group, after the issues, by name (UX design §6.2). The answers that come at once (*Recent*, the pages and settings, saved searches, actions) stand first and the issues follow them, so a group that lands later never pushes down one above it. *Recently opened* is also a source of Quick search: the group *Recent*, which the empty window offers before saved searches (WP-21 left its place).
- **Pins of documents** (ADR-0050, decision 12; CFG-05): a page, a file or a folder may be pinned; a pin to a document the person no longer sees is left out without a word, as for the other kinds.
- **A pin is moved by drag** (M10-F80) in the wide sidebar and the phone's *More*, with *Move up* and *Move down* as its typed way; in the narrow sidebar each pin has its menu too (M10-F81).
- ***Pinned* folds to the room left** (M10-F84): the number of pins shown is worked out from the sidebar's height in each frame of a resize, never from a fixed number, and the 600 px window still fits (M5-F150).
- **The pages of a project in the sidebar** (M10-F102): under an opened project its *Overview*, *Documents*, *Releases* and the other pages of UX design §3.1 that the person may open.
- ***Home*'s fixed blocks** (M10-F122; ADR-0050, decision 6): *Mentions* (unread first, from the notifications that exist, mentions in comments and pages) and *Recently opened* (the last ten issues and documents the person opened, kept per person on the server, at most `RECENTLY_OPENED_MOST`, deleted with the person; a document or issue the person no longer sees is left out). They stand above the boxes and cannot be removed.

## Tasks

1. Write the acceptance tests below.
2. *Search documents* and Quick search.
3. The pin kinds of documents (server and screen); dragging pins; the narrow sidebar's menu; the fold.
4. The pages of a project in the sidebar.
5. *Home*'s two blocks (the read of *Recently opened* on the server: a small table or the person's events, decided with the lead before building; if a table, the lead gives out the migration number).
6. User docs; pictures in the four themes, computer and phone, looked at before the push.

## Acceptance tests (write first)

- e2e `doc_05 a word inside a pdf is found in search documents` and `doc_05 ben does not find what a restricted folder holds`.
- e2e `doc_05 quick search finds a document by its name`.
- `cfg_05_a_pin_of_a_document_the_person_no_longer_sees_is_left_out` (server, both databases).
- e2e `cfg_05 pins are moved by drag and by move up` and the narrow sidebar's menu.
- e2e `cfg_05 pinned folds to the room left in a window 600 px high` (with `expectStill` while the window is resized).
- e2e `ux_01 the pages of an opened project stand in the sidebar`.
- e2e `cfg_03 home shows mentions and recently opened above the boxes`; `priv_04_removal_deletes_the_persons_recently_opened` (server).
- TEST-A11Y: the pins' drag in `drag-kinds.ts`; search by keys.

## Checks

THEME-ONLY, TXT-LITERAL, TXT-TERMS, TEST-A11Y, SEC-MATRIX (the pins and *Recently opened*), DATA-MARKS (if a table), ARCH-NO-COUNTERS, the e2e tests of the touched screens.

## Docs to update

User docs: searching documents, pins, the sidebar, *Home*; ADR-0050 (decision 12 names documents; decision 6 the two blocks as built); the follow-up rows of M10 named above.

## Review

Code review with the SSOT/DRY/ODR gate: one rule of sight for pins of every kind; one helper for drags. Security review of the pins of documents and *Recently opened* (nothing of a hidden document). A UX review of the pictures in the four themes on computer and phone.

## Personal data

*Recently opened* is the person's own list (marked, deleted at *Remove a person*, not in anybody else's answer); pins as in M10.

## Depends on

WP-12 merged (search), WP-10 merged (sight of documents), the section of WP-15 (rebases onto it).
