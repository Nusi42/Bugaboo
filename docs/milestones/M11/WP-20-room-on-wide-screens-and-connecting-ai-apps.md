# WP-20 — Room on wide screens and an easy way to connect AI apps

**Wave 0 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (a new rule of page widths across the app, a low window, a new page of *My settings*, a question of the server to settle)
**Features:** UX-01 (the layout of a computer, nothing moves under the cursor), PLAN-01 (the timeline), PLAN-06 (the board), CFG-03 (dashboards), QRY-06 (saved searches in every *Show as*), TIME-04 (the timesheet), SEC-04 (the matrix of field permissions), CFG-08 (Quick search), AI-20, AI-22, AI-23, AI-24 (connecting an AI app, an access key on `/mcp`, *Connected apps*). Asked for by the maintainer on 2026-12-04 ("yes build as recommended"), from the UX review of wide screens of that day. Independent of the documents: it starts at once and needs no answer of M11.

## Goal

On a Windows computer (1920x1080 at 100, 125 and 150 %, 2560x1440 at 100 and 150 %) the work pages use the screen instead of a column of 960 in the middle. A low window (1280x720, a laptop at 150 %) shows more rows. The phone and the tablet do not change: everything here starts at `bp-computer` (1280). A person finds in the app how to connect Claude Code, Claude Desktop or another AI app, with the address and the text to copy.

## Cause

Every page is drawn in the mixin `page-column` (`max-width: $size-page`, 960 in `design/theme.kdl`), as UX design §3.1 says: "extra width goes to the space around it". Only the timesheet (`sheet-page`), the relation map (`map-page`) and the focus view leave it. On 1920 the list, the board, the timeline and the settings keep 700 to 1000 pixels empty; the board hides its fourth column, the matrices of the settings scroll sideways.

For AI apps everything exists on the server (`/mcp`, the sign-in of apps with its metadata, `/connect`, *Connected apps*, the switches of the organization and of a project), but the app names none of it: the address of `/mcp` and the word Claude appear on no screen, the switch *Let AI apps sign in* is hidden under *Set up the assistant*, and only `userDocs/ai/ai-apps.md` has the command for Claude Code.

## Where

- **Owns:** UX design §3.1 (rewritten), §4.2, §4.6, §4.7, §4.10, §4.13 (a new topic of *My settings*), §5.1, §6.5; the size tokens and the parts of the page kinds in `design/theme.kdl`; the frame of the settings (`web/app/src/features/settings/`), the pages that declare the work page (list, search, saved searches in every *Show as*, dashboards, *Home*, notifications, releases); the board, the timeline, the issue page and the side panel where their widths change; the timesheet grid; the new topic *Connect an AI app* of *My settings* and the topic *AI apps* of *Organization settings › Connections*; the links from *Access keys*, the AI guide and `/connect`; the entries of Quick search and help; the keys of `messages/en.json` these need; `userDocs/ai/ai-apps.md`, `userDocs/access-keys/connected-apps.md`, the install pages (the certificate for apps); the glossary rows of the new words; the tests below.
- **Server, only if needed:** the cause of the 401 of an access key on `/mcp` (`crates/bb-mcp/src/server.rs`, `crates/bb-app/src/auth/oauth_admin.rs`, `mcp_identity`), and a read of what the new page shows (the public address, whether the certificate is one Bugaboo made itself and where it is), if no route answers it yet: an addition to API v1, nothing tightened.
- **Does not touch:** documents; the phone and the tablet; the sign-in of apps (OAuth) and what an app may do.

## What is decided

The UX review of 2026-12-04 proposed it and the maintainer took it as recommended:

- **R1, three kinds of page** (UX §3.1 rewritten). A **work page** is as wide as `size-page-work` (1680): the list, search and saved searches in every *Show as*, dashboards, *Home*, notifications, releases. A **settings page** is as wide as `size-page-settings` (1280), its forms at most `size-form-column` (720), its tables and matrices the whole width. A **reading page** stays at `size-page` (960), its text at most `size-reading`. A page says its kind with a part from its first frame (`work-page`, as `sheet-page` and `map-page` do), and `app-layout.inner:has(work-page)` takes the mixin `page-column-work`. No column widens after a read (`expectStill`).
- **R2, the gutter.** `size-page-gutter` is `clamp($space-4, 2vw, $space-6)` on a computer and 16 on a phone.
- **R3, the board.** A column is at least `size-board-column` (264) and at most the new `size-board-column-most` (360); the columns share the width evenly; the board scrolls sideways only when a column would be narrower than its least.
- **R4, the timeline.** The chart takes the work page; `size-timeline-side` grows to 360 when its box is wider than 1440.
- **R5, a low window.** A new breakpoint `bp-window-low` (800), beside `size-low-window` (680). Below it on a computer the legend stands behind a button *Legend*, the count and the time line of a list are one line, and the head of a pane starts folded (UX §6.5).
- **R6, the issue.** From a main width of 1440 the Details are `size-details-wide` (400), and the text and the Details stand in the middle.
- **R7, the side panel** is `size-panel-wide` (520) from a window of 1600.
- **R8, settings.** The matrices (field permissions, roles, workflows) fit without sideways scroll from 1536; *People* is a table on a computer.
- **R9, the timesheet.** The day columns keep their width (about 96); the issue column is `minmax(112, 2fr)`, activity and cost centre `minmax(96, 1fr)`; the grid keeps the room of the floating note free.
- **R10, dashboards.** From a grid width of 1400 a new box starts 4 of 12 columns wide; boxes already placed keep their place.
- **R11, the doc and the tokens agree.** Where UX §3.1 and `theme.kdl` differ (the sidebar 240 against 264, the issue list 320 against 300, and the narrow sidebar 64 against 72), the value the shipped app uses stays and the doc is put right.
- **Reading width.** The AI guide (`/help/ai`) and the help texts are held to `size-reading`.
- **Widths are tokens only** (coding standards §4): every new width, breakpoint and clamp is a token of `theme.kdl`, written once; UX §3.1 names the tokens.

For AI apps:

- **M1, *My settings › Connect an AI app*.** The address `<public address>/mcp` with *Copy*; tabs *Claude Code*, *Claude Desktop* and *Other apps*, each with text to copy, from one source that the user docs cite too; when the server uses a certificate it made itself, where the certificate is, the line that tells Node to trust it (`NODE_EXTRA_CA_CERTS`, on Windows with `setx`) and *Download the certificate*; when AI apps are off, a notice, and for an administrator a button to the switch; the connected apps with *Take back* under it.
- **M2, *Organization settings › Connections › AI apps*.** The switch *Let AI apps sign in* and the allowed web addresses get their own topic, out of *Set up the assistant*; one component for the switch, used on both pages.
- **M3** Quick search and help find "MCP", "Claude", "AI app" and "connect". **M4** `/connect` opened by itself links the new page instead of ending in an error. **M5** *Access keys* links it. **M6** the AI guide links the user docs. **M7** switching AI apps on offers *Connect an app now*.
- **The recipe for Claude Desktop** is written only as far as it is verified against the current documentation of Claude Desktop; what cannot be verified is reported, not guessed.
- **An access key on `/mcp`.** The review got 401 with an access key. The builder finds out whether the server or the docs are wrong, puts right whichever it is, and proves it with a test.

A choice that is the maintainer's and is not settled above stops the package and is asked, with a recommendation.

## Tasks

1. Write the acceptance tests below.
2. The tokens and UX §3.1 first, as one source (R1, R2, R11).
3. The page kinds and the frame of the settings (R1, R8); the gutter (R2).
4. The board, the timeline, the low window, the issue, the side panel, the timesheet, dashboards (R3 to R7, R9, R10), one change each.
5. The access key on `/mcp`: the cause, the fix, its test.
6. *Connect an AI app*, the topic *AI apps*, and the links M3 to M7.
7. User docs; the reference pictures of the computer taken again on purpose, the phone's unchanged; pictures at the six sizes of the review in daylight and midnight, looked at against UX design §1.1 before the push.

## Acceptance tests (write first)

- e2e `ux_wide work pages use the room`: the card of the list is at least 1600 wide at 1920, at most `size-page-work` at 2560; field permissions show every role of the sample without sideways scroll at 1536.
- e2e `ux_wide the board shows every column` at 1920, 1707 and 1536.
- e2e `ux_wide the timeline chart is at least 1000 wide at 1920`.
- e2e `ux_wide a low window shows the legend behind its button and the lines over the list as one` at 1280x720: *New issue* and *Legend* on the line of the heading, the count at the end of the line of *Show as*, and at least eight issues whole in the list (six before). Eight, not ten: with the search bar, the options and the head of the columns over the list, ten would need the bar or the options to give way, which the head that folds already does as the list scrolls.
- e2e `ux_01 a work page never widens after it is read` (`expectStill` from the first frame: list, board, timeline, dashboard).
- e2e `ux_wide reading text stays readable at 2560` (the lines of the AI guide are at most `size-reading`).
- The phone does not change: its reference pictures stay as they are.
- Theme test: the new tokens exist; `bp-window-low` > `size-low-window`; `size-board-column` <= `size-board-column-most`; `size-page` < `size-page-settings` < `size-page-work`.
- e2e `ai_22 quick search finds Connect an AI app`: "MCP" opens it; the page shows `<public address>/mcp` and the command for Claude Code; *Copy* works.
- e2e `ai_22 the note on the certificate shows only when the server made its own`.
- e2e `ai_22 with AI apps off the page says so`, with the button to the switch for an administrator only.
- e2e `ai_22 the AI apps switch has its own topic`: one setting, the same on both pages.
- `crates/bb-server` (both databases): a test of the access key on `/mcp` that fails before the fix, if the server was wrong.
- By hand: Claude Code against a server with its own certificate reaches the page *Allow* and lists the tools.

## Checks

`cargo xtask check all`, THEME-ONLY, TXT-LITERAL, TXT-TERMS, TEST-VISUAL, TEST-A11Y, LINT-DRY, SEC-MATRIX (if a route is added), ARCH-API-FREEZE (an addition only); the browser specs of the touched screens on a computer and a phone, and `--project=visual`.

## Docs to update

UX design §3.1, §4.2, §4.6, §4.7, §4.10, §4.13 (new), §5.1, §6.5; the user docs `userDocs/ai/ai-apps.md`, `userDocs/access-keys/connected-apps.md` and the install pages (the certificate for apps); the glossary rows of the new words (*Connect an AI app*, the kinds of page).

## Review

UX review of the pictures at the six sizes in daylight and midnight: no empty side wider than the gutter plus (main − `size-page-work`) / 2 on the list, the board, the timeline, a dashboard, search and the settings at the five computer sizes; nothing hidden for lack of room that need not be; at 1280x720 at least eight issues whole in a list and the first row of cards of the board in the upper half; the phone unchanged; a new administrator connects Claude Code following only the app. Code review with the SSOT/DRY/ODR gate: widths only as tokens, one switch component, one source of the address and the commands. Security review of the new page: it shows the address and the path of the certificate, never a key or a token.

## Personal data

None new: the page shows the server's address and the connected apps the person already sees.

## Depends on

Nothing. Runs beside the other packages of wave 0.
