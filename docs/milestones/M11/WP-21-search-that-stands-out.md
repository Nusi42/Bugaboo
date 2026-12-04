# WP-21 — Search that stands out

**Wave 0 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (a new meaning color for the ten rules, a new box in every search bar, new theme rules, many screens)
**Features:** CFG-08 (Quick search), QRY-01 and QRY-02 (Advanced and Simple search, the words box), QRY-06 (saved searches in the sidebar, *Show as*), THM-01 and THM-06 (the new tokens in four themes, more contrast and forced colors), UX-01 (nothing moves under the cursor), UX-04 (keyboard, screen reader, contrast), UX-05 (the keys of Quick search). Asked for by the maintainer on 2026-12-04 ("build all as recommended"), from the UX review of search of that day, with the two changes of the UX design it needs: the color `found` in R4 and the words box in §4.3. Independent of the documents: it starts at once and needs no answer of M11.

## Goal

Quick search and the Search page stand out and teach. Quick search looks like a place to type, not a form: one big box, results that say what kind of thing they are and where it lives, the letters that matched marked, a window that keeps its height while typing, a footer with its keys, and a way on when nothing is found. Every search bar starts with a box for words, so finding issues by their words needs no knowledge of the search language. The filters, Advanced search, its mistakes and the empty results look like what they are.

## Cause

Measured by the review (pictures `qs-*`, `sp-*`, `pl-*` in four themes, 1920 at 100 %, 1536x864 at 125 %, a phone):

- **Q1** Quick search looks like a form: a 13 px label, a 36 px field, a *Close* link, the placeholder cut off.
- **Q2** results are grey boxes that look alike (gap `$space-2`), with no project, no marked words and no count; on a phone a title wraps to three lines.
- **Q3** a result that is no issue has no icon and no kind; the empty window lists about thirty settings pages.
- **Q4** the focus is only the ring; nothing says what Enter does.
- **Q5** the window changes height while typing (§6.4): at 1920 it is 1016 px for nothing, 585 for "login", 174 for "high" and 151 for "zzqxw".
- **Q6** "Nothing found. Try another word." only; Quick search looks at IDs and titles and does not say so.
- **Q7** the window has no edge in the dark themes: against the dimmed page it stands at 1.44:1 in Dusk and 1.18:1 in Midnight (12.08 in Daylight, 10.65 in Paper; scrim at `opacity-scrim` 0.9).
- **Q8** no footer with the keys, no row *Search all issues for …*.
- **S1** no words box on the Search page or in the filter bars.
- **S2** filter buttons and other buttons look alike; four or five rows stand before the results.
- **S3** the box of Advanced search is plain; a suggestion looks like another field.
- **S4** *Did you mean* is text, not a button (§6.1); a mistake in the address leaves the page empty; the blue note of the last search pushes the list down 64 px while typing (§4.3).
- **S5** "No issues match" teaches nothing.
- **V1** every saved search in the sidebar has the same icon.
- **V2** *Show as* is a select drawn as a link; its focus ring nearly touches the label (R3).
- **V3** at 1536x864 the heading *Saved searches* shows with its items below the fold.
- **F1** *Add filter* does not put the focus in *Find a field*.
- **F2** more than 25 plain field names, no groups, no icons, a window of full height.

## Where

- **Owns:** UX design R4, §4.3, §6.2, §7.1 and §7.4 (the shadow of a dialog); the tokens, parts and contrast rules of Quick search, the words box, the search bar, *Show as* and *Add filter* in `design/theme.kdl` and the four theme files; Quick search (`web/app/src/features/shell/Quick*`, `quick-search-*`, `use-quick-results.ts`) and the sources of the features that add to it (issues, projects); the search bar, Simple and Advanced search, *Add filter* and the field chooser, the Search page and the saved-search page (`web/app/src/features/search/`); the saved searches of the sidebar; the empty and failed states of a list of a search; the helpers of the search tree (`web/app/src/shared/search-tree.ts`); the parts and components of `@bugaboo/ui` these need (the mark of found letters, the key box); the keys of `messages/en.json`; the user docs of searching (`userDocs/`); the glossary rows of new words; the tests below.
- **Theme checks, only if needed:** a rule kind of the contrast check (`xtask`) for a line against the dimmed page, added by "Adding a rule" (architecture §10).
- **Does not touch:** documents (WP-17 adds them to Quick search); the server's search; the widths of pages, the list head and the room of *Show as* (WP-20, at the same time: the theme changes of this package stay in parts of their own, and the later one rebases).

## What is decided

The UX review of 2026-12-04 proposed it and the maintainer took it as recommended. Every size, color and shadow is a token of `design/` (coding standards §4).

- **D1, the head of Quick search.** The box is the head: no label to see (its accessible name stays), no frame, a `$border-subtle` line under it; `size-palette-field` 48 (52 on touch), text `$fs-lg`. *Close* becomes an Esc key box (`key-box` small). The window is `size-palette` 640 wide (was 560). Placeholder "Find issues, pages and actions". A footer (`quick-search.foot`: `$bg-surface`, a line on top, 36 high, `$fs-sm` muted) says "↑↓ Move · Enter Open · Esc Close" and links *Open the Search page*; it is hidden on a phone and from screen readers (`aria-hidden`, the keys are said by the list itself).
- **D2, the rows.** A 16 px icon, the name, and where it lives at the end in `$fs-sm` muted: an issue its project, a project its key, a saved search its *Show as* icon and who made it, a page the icon and name of its area and section, an action its icon and key. Rows `$size-control` high with a gap of `$space-1`. A group heading in `$fs-xs` with its count. On a phone a title keeps to one line and ends in "…".
- **D3, found letters (R4).** The letters of a result that match what was typed are marked (`mark`) with the new color pair `found` / `found-fg`: Daylight `#fde68a`, Paper `#f5dc8a`, Dusk `#5e4c14`, Midnight `#4d3d00`. Contrast rules: `found-fg` on `found` at least 4.5:1 (7:1 with more contrast); `found` at least 25 (delta E) from `tint-ns`, `tint-ip`, `tint-done`, `bg-raised` and `bg-selected`, so it is never read as a state; forced colors use `Mark` / `MarkText`; never bold (STY-BOLD). `found` is the one color that means "matches what you typed", wherever words are found (Quick search, the words box's results, *Search documents* later). R4 says so.
- **D4, one height.** The list of results has a fixed height, `size-palette-list` = `min(480px, calc($size-viewport - 240px))`, also when empty, and scrolls inside with `edge-shadow`. The window never changes height while typing (§6.4, `expectStill`).
- **D5, an edge in the dark themes.** A new color `edge-floating` for the edge of `floating-box`: Dusk `#6b7385`, Midnight `#5a6272`, the light themes `$border`. A contrast rule holds it at 3:1 against the dimmed page in every theme. `shadow-dialog`: light themes `0 0 0 1px #16181d14, 0 12px 32px -4px #16181d3d, 0 32px 64px -16px #16181d33` (Paper with its ink `#3c2d19`); Dusk `inset 0 1px 0 0 #ffffff14, 0 16px 48px 0 #000000b3`; Midnight `inset 0 1px 0 0 #ffffff1a, 0 16px 48px 0 #000000`. `r-dialog` 12. The scrim and the light borders do not change.
- **D6, the words box (§4.3).** A box for words (`SearchField`) stands first in every filter bar and on the Search page, on a phone above *Filters*. It writes, after the typing pause, one condition `title contains "…" or description contains "…"`, which Advanced search reads and writes like any other (no second syntax: the printer of the search language writes it, the box finds it in the tree). Placeholder "Find words" at every size, so no box cuts it; screen readers hear the whole sentence "Find words in titles and descriptions" as the description of the box. Emptying the box takes the condition away.
- **D7, the bar.** A `search-bar` part (`$bg-surface`, `$border-subtle`, `$r-card`, padding `$space-3`) holds the words box, the filter buttons, *Add filter* and *Any of*; the view options and the legend stand in one quieter row under it. A filter button is filled with `$bg-selected`, without a border, its field name muted. On a saved search *Share*, *E-mail me this search* and *Create a standing rule* go into one *More* menu (R6).
- **D8, states that teach.** The empty Quick search shows *Recent*, saved searches, actions and a hint; pages only after typing. *Recent* is the read of *Recently opened* (ADR-0050, decision 6), which WP-17 builds on the server: this package leaves its place in the order of groups, and WP-17 adds it as a source of Quick search (agreed 2026-12-04); no second store of what a person opened is made here. Nothing found explains where Quick search looks (IDs and titles of issues, projects, saved searches, pages and actions) and offers *Search all issues for "…"* (the Search page with the words condition of D6) and *Create issue "…"* (*New issue* with the title filled). *Search all issues for "…"* always ends the group of issues. *Did you mean* becomes a button *Use "priority"* that fixes the text and runs it. The blue note of the last search waits while the person types at the end of the text: it comes when the box is left or the cursor moves away from the end. A mistake in the address shows its note, with *Help*. No match shows the conditions as buttons with ✕. *Ask in your own words* joins the no-match state, when the assistant is on, once QRY-09 is built; it is not built yet, so it is not part of this package (agreed 2026-12-04).
- **D9, the focused row** shows an Enter key box at its end (`aria-hidden`); it keeps `ring-inside`.
- **D10, *Show as* and the sidebar.** A saved search in the sidebar shows the icon of its *Show as*. *Show as* becomes a group of five radio buttons on a computer (36 high, the chosen one `$bg-selected` with `$accent-fg`), with `$space-2` between its label and the group; arrows move the choice; a phone keeps its select.
- **D11, *Add filter*.** The focus is in *Find a field* as the window opens, so letters typed at once narrow the list. The fields stand in two groups, *Most used* and *All fields*, each with the icon of its kind. The window is as high as its list, at most `size-palette-list`.

A choice that is the maintainer's and is not settled above stops the package and is asked, with a recommendation.

## Tasks

1. Write the acceptance tests below.
2. The UX design (R4, §4.3, §6.2, §7.1, §7.4) and the glossary rows, as one source with the tokens.
3. The tokens and the contrast rules (D3, D5) in `design/`, with their theme tests.
4. Quick search: the head and footer (D1), the rows (D2), the marks (D3), one height (D4), the focused row (D9), nothing found (D8), one change each.
5. The words box (D6) and the bar (D7).
6. Advanced search: *Did you mean* as a button, the note that waits, the mistake in the address, no match (D8).
7. *Show as* and the sidebar (D10); *Add filter* (D11).
8. User docs; the reference pictures of the changed screens taken again on purpose; pictures of Quick search and the Search page in four themes on a computer (1536x864 at 125 %) and a phone, looked at against UX design §1.1 before the push.

## Acceptance tests (write first)

- Theme test (STY-CONTRAST): `found-fg` on `found` at least 4.5:1, 7:1 with more contrast; `found` at least 25 (delta E) from `tint-ns`, `tint-ip`, `tint-done`, `bg-raised` and `bg-selected`; `edge-floating` at least 3:1 against the dimmed page; in all four themes.
- e2e `cfg_08 quick search keeps its height while typing` (`expectStill` on the window; "l", "lo", "login", "WEB-142", "zzqxw"; computer and phone).
- e2e `cfg_08 a result shows its kind, place and matched words` (an issue's project, a saved search's *Show as* icon, `mark` around "login", the count in the heading).
- e2e `cfg_08 nothing found offers a way on` (*Search all issues for* opens `/search` with the words condition; *Create issue* opens *New issue* with the title filled).
- e2e `cfg_08 keyboard focus shows Enter`; axe passes in four themes.
- e2e `qry_02 the words box on the Search page and a project's list` (narrows after the pause; round trip with Advanced search; on a phone above *Filters*).
- e2e `qry_01 did you mean is a button that fixes and runs`.
- e2e `ux_01 the note of the last search waits while typing at the end` (`expectStill` on the list).
- e2e `qry_02 add filter takes letters at once` ("tit" leaves only *Title*).
- e2e `qry_06 show as is a group of five on a computer` (radio buttons, arrows, the ring never touches the label).
- Unit tests: the words condition is found in a tree, written and taken away (`search-tree.ts`); the marked parts of a title for every word typed; the order of groups with *Search all issues for* last among issues.
- Visual reference pictures: Quick search empty, with results, with nothing found and with the focus; the Search page with filters, Advanced search, a mistake and no match; *Add filter*; four themes, computer and phone.

## Checks

`cargo xtask check all`, STY-CONTRAST, THEME-ONLY, STY-BOLD, STY-TOKENS, TXT-LITERAL, TXT-TERMS, TEST-VISUAL, TEST-A11Y, LINT-DRY; the browser specs of the touched screens on a computer and a phone, and `--project=visual`.

## Docs to update

UX design R4, §4.3, §6.2, §7.1, §7.4; the user docs of Quick search and of searching (`userDocs/`); the glossary rows of new words (the words box, *Recent* in Quick search if it needs one).

## Review

UX review of the pictures in four themes on a computer and a phone: Quick search against the old in Daylight and Midnight, seen by the maintainer; the window's edge in the dark themes; the marked letters never read as a state; nothing moves while typing. Code review with the SSOT/DRY/ODR gate: the words condition written only by the printer, one key box, one mark component, tokens only. Security review: none needed beyond the usual (no new route; Quick search and the words box read through the routes that exist).

## Personal data

None new: no new stored field; *Recent* is WP-17's *Recently opened*.

## Depends on

Nothing. Runs beside the other packages of wave 0; rebases over WP-20's changes of `design/theme.kdl`, the list head and *Show as*.
