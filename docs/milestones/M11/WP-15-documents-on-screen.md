# WP-15 — Documents on screen: the section, pages and the editor

**Wave 3 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (the editor on a page under a lock, a tree that drags, a layout of three columns that must not move)
**Features:** DOC-01 (owner); DOC-04 and DOC-06 (screens), CF-08 and ISS-07 (documents, screens). UX design §4.8, §4.4, §3.1, §3.3 and the frames of WP-02.

## Goal

A project's *Documents* look as UX design §4.8 draws them: on the left the folders, pages and files, moved by drag or *Move to …*; in the middle the page or a file's preview; on the right the page's contents, its related issues and its versions, each of which can be hidden. A page is read as rendered and edited in place with the editor of WP-07, under its edit lock. *New page* starts from a ready-made page. The issue page shows its *Documents*. On a phone the folder list is the first screen and a page opens full screen.

## Where

- **Owns:** `web/app/src/features/documents/**` (new, a lazy chunk: the tree, the page, the side panel, *New page*, *New folder*, rename, *Move to …*, *Follow*, own fields in the side panel, *Related issues* and *Link an issue*), the issue page's *Documents* block (`web/app/src/features/issues/`), `web/app/src/features/settings/` *Ready-made pages* (the list and its editor), the entry *Documents* of a project (`web/app/src/shared/paths.ts`, the project's pages), the parts of the tree, page and panel in `design/theme.kdl`, `userDocs/documents/` (new: pages, folders, ready-made pages, links).
- **Does not touch:** files, versions, locks, the trash and *Restricted* (WP-16), search, pins and the sidebar (WP-17), the editor's insides (WP-07).

## What is decided

- **The three columns** of UX design §4.8 on a computer, with the side panel's three parts hidden or shown by the person (kept in the browser, per person); on a tablet the side panel folds behind an info button; on a phone the folder list, then a page full screen with its info behind the button (§3.3).
- **Reading and editing are one page:** the page shows the rendered HTML of the server; the first key in it (or *Edit*) opens the editor of WP-07 in the same place with the same width, so nothing moves under the cursor (`expectStill`); *… is editing*, *Ask … to finish*, *Edit anyway*, the three save states and *Compare and save* are those of the issue page, from the shared controller. *Save* asks for an optional change note.
- **The tree:** folders first, then pages and files, by name; a drag moves a document or a folder (its typed way *Move to …* in the menu of each row, both named in `drag-kinds.ts`); a drop where the person may not move it fades with its reason. The tree reads one folder at a time and keeps what it read while the person works.
- ***New page*** offers the ready-made pages of the organization and *Empty page*; the title is asked first. *Ready-made pages* in *Organization settings* lists them, with the same editor for their text.
- **Links:** *Related issues* lists the page's *Mentioned in* and links by hand with the issue's status; *Link an issue* finds an issue by ID or title. The issue page's *Documents* block lists the issue's documents, after related issues and files (UX design §4.4).
- **Own fields and *Follow*** stand in the side panel, as on an issue.
- **The address** is `/p/<project>/docs/<id>/<name>` (M11-Q4); a stale name in an address is corrected without a new entry in the history of the browser.

## Tasks

1. Write the acceptance tests below.
2. The section, the tree and its drag, the page and the side panel, on computer, tablet and phone.
3. The editor in place; the save with its note.
4. *New page*, *Ready-made pages*; *Related issues*, *Link an issue*, the issue's *Documents*; own fields and *Follow*.
5. User docs; pictures of every screen in the four themes, computer and phone, looked at against UX design §1.1 and §7 before the push.

## Acceptance tests (write first)

- e2e `doc_01 a page is made in a folder from a ready-made page and saved with a note` (computer and phone).
- e2e `doc_01 a document is moved by drag and by move to` and a drop that is not allowed fades with its reason.
- e2e `doc_01 opening the editor moves nothing` (`expectStill` on the page, the side panel and the tree).
- e2e `doc_07 a second person sees who is editing a page and asks them to finish` (two contexts).
- e2e `doc_04 a chip shows the status and an issue lists the page under documents`.
- e2e `doc_06 an administrator changes a ready-made page and a new page starts from it`.
- e2e `iss_07 following a page`; e2e `cf_08 an own field set on a page`.
- e2e `doc_01 the phone shows the folders first and the page full screen`.
- TEST-A11Y: the tree by keys (*Move to …* for every drag), the editor's toolbar, the side panel, in the four themes.

## Checks

THEME-ONLY, STY-TOKENS, TXT-LITERAL, TXT-TERMS, TEST-A11Y, PERF-BUNDLE (the documents chunk out of the first page), ARCH-WEB-API, the e2e tests of the touched screens.

## Docs to update

User docs: documents, pages, ready-made pages, links; UX design if a frame needs a correction found in the build (with the lead).

## Review

Code review with the SSOT/DRY/ODR gate: the controller of long text, the drag helpers and `drag-kinds.ts` reused; one tree component. A UX review of the pictures in the four themes on computer and phone, and of frame samples while the editor opens and a chip resolves.

## Personal data

None new beyond the server's.

## Depends on

WP-07 merged (the editor), WP-10 and WP-11 merged (permissions, links, ready-made pages). WP-16 and WP-17 add to the same section.
