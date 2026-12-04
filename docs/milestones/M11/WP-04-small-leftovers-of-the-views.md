# WP-04 — Small leftovers of the views

**Wave 0 · Folder / branch:** `bugaboo.win4` / `WIN4` · **Model:** Sonnet (six fixes, each with its files, its decision and its test named here)
**Features:** PLAN-06 (the board), ISS-08 (releases), PLAN-09 (the calendar), CFG-03 (dashboards). Follow-ups M10-F91, F95, F103, F106, F127, F131.

## Goal

Six points of the views of M10 that were planned for M11 are finished. None needs an answer of the maintainer: each decision is written below, from the rules and the UX design.

## Where

- **Owns:** `web/app/src/features/board/**` (F91, F95), `web/app/src/features/releases/**` and the release routes' answers if they need the version (F103), `web/app/src/shared/drop-of.ts`, `web/app/src/shared/edge-scroll.ts` and the Playwright projects (F106), `web/packages/ui/src/Chart.tsx` and the chart parts of `design/theme.kdl` (F127), `web/app/src/features/dashboards/**` (F131), the message keys and user docs these need.
- **Does not touch:** the board's server read (WP-03), the timeline's warnings (WP-05), documents.

## What is decided

- **F91, *Only this project* on the board.** The board of a project gets the switch *Only this project* in its *Customize* (UX design §4.6), which sends `only_this_project`; the search text then says `project is KEY` (ADR-0034, amendment 2026-11-24). Its state is kept with the saved search as the other options are.
- **F95, *Show more* in the query cache.** The cards that *Show more* adds are kept in the query cache under the cell's key, so a read again (after a move, *Refresh*, the window's focus) keeps what was shown and reads the cells again as one page each; nothing moves under the cursor (`expectStill`).
- **F103, *Undo* for each change of a release.** Saving the name and the *Release date*, *Mark as released*, *Retire the release* and *Back to Planned* each offer *Undo*, which makes the opposite change with the version the answer gave; a change that someone else made since is refused with *Keep Ben's change / Use mine*, as everywhere. If an answer of the release routes lacks the version, it gains it (an optional member).
- **F106, one edge scroll for every drag.** A drag that rests near the top or bottom edge of a scroll box scrolls it by the one helper `edge-scroll.ts`, for every screen that drags (the calendar's month, the board, the dashboard, the timeline), instead of the browser's own; a desktop WebKit project runs the drag test of the month (1280 × 800).
- **F127, bars in their colours.** A bar of a chart grouped by *Status group* or *Priority* takes the colour of its group or priority from the theme's tokens (the colours of UX design §7.2, R4 and R5, whose fills are checked for contrast in the four themes); every other bar keeps `chart-bar`. The name and the value stay beside each bar, so no meaning rests on colour (UX-04). Own choice colours are not used for bars: their contrast is not checked.
- **F131, a box held at its span.** A box of a dashboard keeps the height its first read gave it while the dashboard is shown. A later read that holds more does not grow it, and the box does not scroll on its own either (one way to scroll, UX design §6.5): it shows what fits and ends with *Show all*, which opens the search it reads, so the boxes under it never move; measured with `expectStill` after a read again on the dashboard and on *Home*.

## Tasks

1. Write the acceptance tests below.
2. The six fixes, one commit each.
3. User docs of the board, releases and dashboards where the screens change; pictures of the changed screens in the four themes, computer and phone, looked at before the push. The reference pictures of TEST-VISUAL that change are made again (`cargo xtask visual update`) and reviewed like code.

## Acceptance tests (write first)

- `plan_06 only this project narrows the board of a project` (e2e, computer and phone).
- `plan_06 cards shown by show more stay after a read again` (e2e, `expectStill`).
- `iss_08 every change of a release offers undo` (e2e, one case each, and one with a change by someone else in between).
- `plan_09 a drag resting at the edge scrolls the month in webkit` (the desktop WebKit project) and the same test in Chromium.
- `cfg_03 bars by status group and priority take their colours` (component test of `Chart.tsx` in the four themes; the table for screen readers unchanged).
- `cfg_03 a box keeps its span after a read again` (e2e, dashboard and *Home*, `expectStill`).

## Checks

`cargo xtask check staged`, THEME-ONLY, STY-TOKENS, TEST-A11Y, TEST-VISUAL, TXT-LITERAL, ARCH-API-FREEZE (an optional member only).

## Docs to update

User docs of the board, releases and dashboards; the follow-up rows of M10 named above.

## Review

Code review with the SSOT/DRY/ODR gate: one edge scroll, the colours from the theme's tokens only, the undo through the routes that exist. A UX review of the pictures in the four themes, computer and phone.

## Personal data

None.

## Depends on

Nothing. Runs beside WP-01, WP-03 and WP-05; if WP-03 changes the board read, the later one rebases.
