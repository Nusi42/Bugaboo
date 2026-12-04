# WP-16 — Files, versions, locks, the trash and restrictions on screen

**Wave 3 · Folder / branch:** `bugaboo.win4` / `WIN4` · **Model:** Sonnet (screens on routes that exist, their frames and words fixed by WP-02)
**Features:** DOC-02, DOC-03, DOC-07, DOC-08 and ATT-05 (screens). UX design §4.8 and the frames of WP-02.

## Goal

A file in *Documents* shows its preview, *Upload new version* and *Lock for editing* with its badge. The versions panel of a page or file lists its versions; any two can be compared, and an old one restored or, with the permission, deleted. A file waiting for its virus check or held back says so. Deleted documents are in the project's trash. A folder or document can be restricted to groups.

## Where

- **Owns:** in `web/app/src/features/documents/`: the file view (preview, *Download*, *Upload new version*), the badge and menu of a file lock (*Lock for editing*, *Unlock*, *Keep it locked*), the versions panel, the compare view of pages (marked words, as *Show changes*) and of files (side by side), *Restore*, *Delete this version* with its question, the trash of documents (a project page), the window *Restricted* (groups, *Keep from AI*), the states *Waiting for its check* and *Held back* on a document's file (with the parts of WP-08 for attachments), the project setting of the keep period of documents (`Project settings`); the parts of these in `design/theme.kdl`; `userDocs/documents/` (files, versions, locks, trash, restricted).
- **Does not touch:** the tree, the page and the editor (WP-15), search and the sidebar (WP-17).

## What is decided

- The frames and words are those of WP-02's frames; the rules are the routes' (WP-06, WP-08, WP-10, WP-13): the screen shows a choice only when the person may make it, and never writes a rule of the server again.
- ***Compare***: pick two versions in the panel (by keys too); the view is a window that does not move the page under it.
- ***Delete this version*** asks first, names the version and says that it cannot be undone and that the security log keeps the fact, not the content.
- **A file lock's badge** says who and since when (as *Who sees people* allows) and how long it holds at most; the holder sees *Unlock* and, on an upload, *Keep it locked*; a person with *Delete documents* sees *Unlock* on another's lock with a question that says the holder will be told.
- ***Restricted*** shows the groups and *Keep from AI*; it is offered only to a person who decides roles in the project. A restricted folder carries a quiet mark in the tree for those who see it.
- **The trash** lists documents and folders deleted from the project, with who and when and *Restore*, as the trash of issues; one inside the keep period that the purge skips is not shown differently.

## Tasks

1. Write the acceptance tests below.
2. The file view and its lock; the versions panel, compare, restore, delete a version.
3. The states of the virus check on a file.
4. The trash and the keep period setting.
5. The window *Restricted*.
6. User docs; pictures of every screen in the four themes, computer and phone, looked at before the push.

## Acceptance tests (write first)

- e2e `doc_02 two versions of a page are compared and an old one restored` and `doc_02 two versions of a file are compared side by side`.
- e2e `doc_02 a version is deleted with manage versions after a question`.
- e2e `doc_07 a locked file shows its holder and only the holder uploads a new version` (two contexts).
- e2e `doc_08 a deleted folder is restored from the trash`.
- e2e `doc_03 a restricted folder is set for a group and gone for a person outside it` (two contexts).
- e2e `att_05 a document file waits for its check and then shows its preview` and `att_05 a held back file cannot be downloaded`.
- TEST-A11Y: compare and the versions panel by keys; the badge's words for screen readers; in the four themes.
- `expectStill` on the page while the versions panel loads and a compare opens.

## Checks

THEME-ONLY, STY-TOKENS, TXT-LITERAL, TXT-TERMS, TEST-A11Y, ARCH-WEB-API, the e2e tests of the touched screens.

## Docs to update

User docs: files, versions, locks, trash, restricted documents.

## Review

Code review with the SSOT/DRY/ODR gate: the comparison of *Show changes* and the trash of issues reused; the choices from the person's permissions, not computed again. A UX review of the pictures in the four themes on computer and phone.

## Personal data

None new beyond the server's; people in the badge and the versions follow *Who sees people*.

## Depends on

WP-13 merged (versions, locks, keeping), WP-08 and WP-10 merged; the section and tree of WP-15 (works from its frames, rebases onto it).
