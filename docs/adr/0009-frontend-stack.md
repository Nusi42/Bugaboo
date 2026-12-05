# ADR-0009: Browser app: React 19, Vite, TanStack, React Aria

Status: **Accepted** · 2026-10-04

## Context

The UI must be slick, accessible (WCAG 2.2 AA), fast on phones, and buildable by agents with clear patterns.

## Decision

- **React 19** with function components and hooks; **Vite** for building and splitting.
- **TanStack Router** for type-safe routes and typed URL search parameters (searches and presentations live in the URL).
- **TanStack Query** as the only store for server data; long lists are drawn with the `Virtualizer` of React Aria Components (amendment M5).
- **React Aria Components** as the base of every interactive component (focus, keyboard, screen readers, touch).
- **Tiptap** (ProseMirror) for the document editor; **d3-force** for the relation map layout *(amended: the map has a layout of our own; see the amendment of 2026-11-24)*; timeline, calendar and charts are our own components on shared primitives.

## Consequences

- No global client state library: URL + query cache + local component state cover the needs.
- Heavy features are lazy-loaded to meet the 250 KB initial budget, and so are their texts: each feature brings its own part of the message catalog (ADR-0028).

## Alternatives considered

- **Next.js / server rendering:** adds a Node server to install and complicates the CSP. Rejected.
- **Headless UI kits without accessibility depth:** more work to reach WCAG. Rejected.

## Amendment M5: one way to draw long lists

Decision M5-Q11: long lists draw only the rows that can be seen with the `Virtualizer` of React Aria Components, which the people list already uses (M2-F84), not with TanStack Virtual: one library for every long list, and the keyboard and screen-reader behaviour of React Aria come with it. `@tanstack/react-virtual` is not added.

## Amendment (2026-11-24, the relation map's own layout)

The maintainer took the recommendation of M10-Q10 of [the M10 plan](../milestones/M10/README.md). A force layout keeps moving while it settles, which breaks *Nothing moves under the cursor* (UX design §6.4), and gives a different picture each time, which a visual test cannot compare. Decided:

1. **d3-force is not added.** The relation map is laid out by a component of our own, on the shared primitives, like the timeline, the calendar and the charts.
2. **Columns by steps away.** The starting issue stands on the left; to its right stands one column for each step away, whatever the kind or the direction of the relation that reaches an issue (the line and its word tell those). Inside a column the issues stand in one fixed order: by kind of relation, then by Issue ID. So the same answer always gives the same picture. When more issues are connected than a map holds, the steps nearer the start are kept whole and the last step keeps its issues first by their internal ID, which says nothing about them, and the answer says that there are more; the same answer, and so the same picture, comes every time. The map of a search, which has no start, lays each group of connected results out from its first result in the order of the search, in the same columns. This is the one home of the map's layout and of that cut; the UX design and the plan point here.
3. **Nothing moves by itself.** The picture is drawn once from the answer; it changes only when the person changes the steps, the *Kinds shown* or the start (*Start from here* makes another issue the start).

Enforced by (additional): DEP-UNUSED and DEP-REGISTER (no layout library is added); the unit test `iss_16_the_same_answer_gives_the_same_picture` (`web/app/src/features/relation-map/layout.test.ts`: the same answer gives the same places to the pixel, each column in the order of the answer); THEME-ONLY (the places only through `variableOf` on the tokens `map-x`, `map-y`, `map-width`, `map-height` and `map-zoom`, marked `run-time="true"`); the browser test `iss_16_pointing_highlights_the_chain_and_moves_nothing` (`expectStill`: pointing changes colors only); review (UX design §6.4: the map is measured for movement like every new screen).

## Enforced by

ARCH-WEB-FEATURES, PERF-BUNDLE, TEST-A11Y, LINT-TS (see `tools/checks/catalog.toml`).

## Amendment (2026-12-04, the page editor)

Tiptap stays the editor of pages ([ADR-0051](0051-documents.md), decision 3), with the ProseMirror packages it needs and no more: its Markdown extension is not added, because the conversion to and from Markdown is `bb-markdown`'s, in Rust ([ADR-0011](0011-markdown.md), amendment 2026-12-04). The editor is a chunk of its own, loaded the first time a page is edited, so the first load and every other screen stay as they are; its size is written down and held. Each package it brings gets its register entry in the change that adds it. Its toolbar is a toolbar of React Aria, every button with its key and its name.

The packages (2026-12-05): `@tiptap/core`, `@tiptap/pm`, `@tiptap/starter-kit`, `@tiptap/extension-list` (checklists), `@tiptap/extension-table` and `@tiptap/extension-code` (code that may be bold or a link), in `@bugaboo/editor`; no `@tiptap/react`: the editor is made in an effect of its React component, and its toolbar is a `Toolbar` of React Aria whose buttons name their keys (`aria-keyshortcuts`). The chunk of the editor has its line in `tools/checks/perf-bundle.toml` (`lazy_budget_bytes`), which also holds it off the first page.

Enforced by (additional): DEP-REGISTER, DEP-LICENSES, PERF-BUNDLE (the chunk of the editor), SEC-RICHTEXT (no Markdown library in the browser), TEST-A11Y (the toolbar and the keys of the editor: the browser test `ux_04_the_toolbar_and_the_text_box_work_by_keys_in_the_four_themes`).
