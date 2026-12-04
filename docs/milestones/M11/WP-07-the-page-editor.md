# WP-07 — The page editor

**Wave 1 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (a new dependency, the sanitizer's boundary, a conversion that must not change text)
**Features:** DOC-01 (the rich editor of pages), DOC-04 (chips while typing), SEC-13 (one renderer). ADR-0011 and ADR-0009 amendments (WP-02).

## Goal

People write pages in a normal text editor with a toolbar (*Heading*, *Bold*, *List*, *Checklist*, *Table*, *Image*, *Code*) and Markdown shortcuts, as UX design §4.8 draws. What they write is stored as Markdown and rendered by `bb-markdown`, as every text people write. Opening a page and saving it without a change gives back the same Markdown, byte for byte.

## Where

- **Owns:** the conversion in `crates/bb-markdown/src/` (new module: Markdown to the editor's document, and the editor's document to Markdown, over the events `bb-markdown` already reads; one list of the nodes and marks both directions know), its bindings in `crates/bb-wasm/`, `web/packages/editor/` (new package: the Tiptap editor with that schema, the toolbar, the chip node, the keys), the register entries of Tiptap and the ProseMirror packages in `docs/third-party/`, the chunk of the editor (loaded on first use, PERF-04), SEC-RICHTEXT's list in `xtask/src/checks/` and its examples.
- **Does not touch:** the document routes (WP-06), the page screen around the editor (WP-15), the editor of issue descriptions (it stays the text box with preview of M3).

## What is decided

- **The schema is what `bb-markdown` renders.** Paragraph, heading (levels 1 to 4), bold, italic, strike, inline code, code block, quote, list, numbered list, checklist, table, link (the allow list of `bb-markdown/src/urls.rs`), image (only from the organization's image hosts and the project's own files), horizontal line, and the issue chip. Nothing else can be typed or pasted: pasting HTML keeps only its text and these nodes. The one list of nodes is in Rust and generated into the editor's schema (`editor-schema.generated.ts`, DOC-GENERATED), so the two cannot drift.
- **The conversion is Rust, both ways.** Markdown becomes the editor's document through `bb-markdown`'s parser (WebAssembly in the browser), and the editor's document becomes Markdown through one writer in Rust. No Markdown or HTML library in the browser (SEC-RICHTEXT): not Tiptap's `@tiptap/markdown`, not `prosemirror-markdown`, not `markdown-it`. The editor is never set from an HTML string.
- **The round trip changes nothing.** For every text of the sanitizer corpus and for generated texts, Markdown → document → Markdown gives the same text after the one normal form `bb-markdown` writes; a text that the schema cannot hold whole (raw HTML, a footnote, a heading of level 5) opens as Markdown text in a plain box, with a sentence that says why, and is saved as it is: never silently changed.
- **Chips while typing.** An issue ID typed in the editor becomes a chip node that shows the ID at once and its status and title when the server answers for the reader (the read of `bb-markdown`'s tokens that exists); a hidden or unknown ID stays plain text. Nothing moves while a chip resolves: its box has the width of its ID until it is drawn (`expectStill`).
- **Long text under its lock.** The editor sits on the controller of long text (`web/app/src/shared/editing/long-text.ts`): the lock on the first key, the heartbeat, the drafts, the three save states, *Compare and save*. It takes the text and gives the text; it knows no route.
- **Keys and screen readers.** Every toolbar button has its key and its name; Markdown shortcuts work; the toolbar is a toolbar of React Aria; the editor's content is a text box with its label (UX-04).
- **Size.** The editor's chunk is loaded only when a page is edited (PERF-04); its size is written down and held by PERF-BUNDLE.

## Tasks

1. Ask for the register entries (license, maintainers, alternatives) of `@tiptap/react`, `@tiptap/pm`, `@tiptap/starter-kit` or the smaller set of extensions the schema needs; add only those.
2. Write the acceptance tests below.
3. The conversion in `bb-markdown`, its bindings, the generated schema.
4. The editor package, the toolbar, the chip node, the keys.
5. SEC-RICHTEXT grows; ADR-0011 and ADR-0009 *Enforced by* lines.

## Acceptance tests (write first)

- `sec_13_the_corpus_goes_through_the_editor_and_comes_back_the_same` (Rust, every file of `crates/bb-markdown/tests/corpus`).
- `doc_01_markdown_to_the_editor_and_back_changes_nothing` (property test on generated texts of the schema).
- `doc_01_a_text_the_editor_cannot_hold_opens_as_text_and_is_saved_as_it_is`.
- `doc_01_pasted_html_keeps_only_its_text_and_the_nodes_of_the_schema` (browser test).
- `doc_04_a_typed_issue_id_becomes_a_chip_only_for_an_issue_the_reader_sees` (browser test with a fake answer) and `expectStill` while it resolves.
- `doc_01_the_editor_schema_is_the_generated_one` (DOC-GENERATED).
- TEST-A11Y: the toolbar and the text box by keys, in the four themes.
- PERF-BUNDLE: the editor is not in the first page's chunk.

## Checks

SEC-RICHTEXT (grown), DOC-GENERATED, DEP-REGISTER, DEP-LICENSES, DEP-SBOM, PERF-BUNDLE, TEST-A11Y, THEME-ONLY, TXT-LITERAL.

## Docs to update

ADR-0011 and ADR-0009 (amendments of WP-02, *Enforced by*), architecture §5 (the editor and the controller of long text), `docs/third-party/` entries.

## Review

Code review with the SSOT/DRY/ODR gate: one list of nodes for both directions, generated into the schema; no second parser; the controller of long text reused. Security review: a page made of hostile text (the corpus, a pasted page) reaches the server only as Markdown the renderer would accept, and the editor's view never takes HTML.

## Personal data

None new: the editor holds what the person types, kept as drafts by the rules that exist.

## Depends on

WP-02 merged (the amendments). Runs beside WP-06; WP-15 puts it on the page.
