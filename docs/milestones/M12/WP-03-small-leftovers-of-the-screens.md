# WP-03 — Small leftovers of the screens

**Wave 0 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Sonnet (nine fixes, each decided here)
**Features:** PLAN-06, QRY-08, DOC-01, DOC-07, PLAN-01, CFG-05 (fixes). Follow-ups M10-F120, F221, F232, F235, F237, F239, F240, F244, M8-F237.

## Goal

Nine points left over from the views and the documents are finished. Each decision is written here.

## What is decided

- **M10-F120, totals in a board column.** Under the name of the column stands one line with the sum of each length that the cards show (*Estimated time*, *Time left*, *Time spent*), in the order of the cards' fields, read by `useGroupTotals`. No card field with a length: no line, and no room kept for one. The line has its room before its numbers arrive. The same on a phone.
- **M10-F221 and F235, the sidebar that is cut.** The sidebar ends on a whole row where its list is longer than the window: a soft fade at the bottom edge shows that more is below, as the boxes of a dashboard do (one way, from the theme's tokens), and the open project is brought into view when a page opens, never while the person scrolls.
- **M10-F232, a project under a folded parent.** The nearest project that is drawn is marked as the one that holds the page, with the words *Contains the open project* for screen readers. The tree does not unfold by itself.
- **M10-F237, the row of a locked file.** The name keeps one line and is shortened in the middle, so its ending stays; the badge in the tree is the lock symbol alone, with the holder in its name for screen readers and in its hint. The file's page shows the whole badge as today.
- **M10-F239, *Save* in the note *… asks you to finish*.** It opens the window of the change note, as *Save* of the editor does (the same component).
- **M10-F240, the gap above a page on a phone.** Find where the room comes from and remove it.
- **M10-F244, `settingKeys`.** The generator reads every file that declares settings of the registry; places that write such a key as a text use the constant.
- **M8-F237, a goal named *Other*.** The groups of a project's own list name the goal, as the search page does. If the answer of the server leaves it out on purpose, because the reader may not see the goal, it stays *Other*; write the test for both.

## Where

- **Owns:** `web/app/src/features/board/**`, `features/shell/**` (the sidebar), `features/documents/**` (the tree row, the page on a phone), the note of the edit lock, `xtask/src/gen/api/web_constants.rs`, the groups of a search (`bb-store`, `bb-app`) for M8-F237 only.
- **Does not touch:** the browser tests of others and the test harness (WP-02).
- **The first page is just under its budget** (PERF-BUNDLE, M10-F223): added code loads later, and the budget is not raised.

## Tasks

1. The acceptance tests, then one commit for each point.
2. Pictures of every changed screen in the four themes, on a computer and a phone, looked at before the push and named in the report.

## Acceptance tests (write first)

- `qry_08_a_board_column_shows_its_totals` (computer and phone, `expectStill` while they arrive).
- `cfg_05 the sidebar shows that more is below and keeps the open project in view` (1536 × 864).
- `cfg_05 a folded parent is marked when it holds the open project`.
- `doc_07 the row of a locked file keeps the end of its name`.
- `doc_07 save in the note of a lock asks for the change note`.
- `doc_01 a page on a phone starts under its heading` (measures the gap).
- A test of the generator: every key of the registry is in `settingKeys`.
- `plan_01 a project list grouped by part of names the goal`, and the case of a goal the reader may not see.

## Checks

`cargo xtask check staged`, PERF-BUNDLE, THEME-ONLY, STY-TOKENS, TEST-A11Y, TEST-VISUAL, TXT-LITERAL, TXT-TERMS, SEC-MATRIX (M8-F237).

## Docs to update

The user docs of the board; the UX design where a sentence above changes it; the follow-up rows.

## Review

Code review with the SSOT/DRY/ODR gate, and a UX review of the pictures. M8-F237 also gets a look at what the answer tells of a hidden goal.

## Personal data

None.

## Depends on

Nothing. Runs beside WP-02.
