# ADR-0011: One Markdown renderer for server and browser

Status: **Accepted** · 2026-10-04 · changed (M3 WP-02: the writer replaces ammonia, see "Change")

## Context

Issue descriptions, comments and documents are Markdown written by people, so they're untrusted. The preview must match what others will see.

## Decision

`bb-markdown` uses **pulldown-cmark** to parse and **writes the HTML itself** from the parser's events, with one allow list: only the tags and attributes of its writer can be in the output, raw HTML in the text is turned into text, links get `rel="noopener noreferrer"` and open outside, only `http`, `https`, `mailto` and our own pages are links, and images come from our own origin or from a host an admin allows. Issue IDs and mentions come back as tokens (resolved later with permission checks), shown as chips. The same crate runs on the server and, via WebAssembly, in the browser for previews.

## Consequences

- One allow list (SSOT), in the writer; no client-side HTML rendering library.
- Nothing is parsed back and cleaned, so there is no gap between what the writer meant and what a sanitizer's HTML parser reads (mutation XSS has no place to start).
- The WebAssembly module stays small: the budget of the module is in `tools/checks/perf-bundle.toml` (architecture §8, PERF-04), and the search language has a module and a budget of its own (ADR-0005, amendment M5).
- The browser shows the HTML with one Trusted Types policy, `bugaboo-markdown`, in the one component `MarkdownView` (SEC-RICHTEXT).
- The document editor (Tiptap) stores Markdown; its schema is limited to what `bb-markdown` renders.

## Change (M3 WP-02)

The first plan was to sanitize with **ammonia** after pulldown-cmark's own HTML. Measured on the real module: ammonia brings an HTML parser (html5ever), the URL library with its tables for international domain names, and their data, about **250 KB more with Brotli**, so the module would be about four times the size of the parser alone, far over its budget, which the search language (M5) has to share. Writing the HTML from the events needs none of that, is easier to read as one allow list, and keeps the security property: the output holds only what the writer can write. The corpus test (SEC-13) and the property tests check the output for tags, attributes and addresses that the allow list does not have.

## Change (M3 WP-07)

A comment is shown to many readers, and what a token may become depends on the reader: an issue ID is a chip only for a reader who may see that issue, a mention only if the writer may name that person. The renderer stays pure and knows nothing of this. `Options.plain_tokens` lists the places (in `Rendered::tokens`) that stay plain text; the server renders once to find the tokens, decides, and renders again with the list. The places do not move, so the decision is made on the same list both times. The rendering is per reader and never stored.

## Alternatives considered

- **marked/markdown-it + DOMPurify in the browser:** a second renderer that could disagree with the server. Rejected.
- **pulldown-cmark + ammonia (the first plan):** a clean-up after the HTML is made; too big for WebAssembly (see "Change"). Rejected for the browser module, and one renderer must serve both.

## Enforced by

ARCH-PURE, ARCH-WASM, SEC-PATTERNS, SEC-RICHTEXT, PERF-BUNDLE (the budget of the module) (see `tools/checks/catalog.toml`).

## Amendment (2026-12-04, the page editor)

The maintainer took the recommendations of M11 ([the M11 plan](../milestones/M11/README.md)); a page of the documents ([ADR-0051](0051-documents.md), decision 3) is Markdown edited in Tiptap. Decided:

1. **The editor's schema is what `bb-markdown` renders**, and nothing more: paragraph, heading (levels 1 to 4), bold, italic, strike, inline code, code block, quote, list, numbered list, checklist, table, link (the allow list of the writer), image (from the organization's image hosts and the project's own files), horizontal line, and the issue chip. The one list of nodes is in Rust and is generated into the editor's schema, so the two cannot drift. Pasting HTML keeps only its text and these nodes.
2. **The conversion is Rust, both ways.** Markdown becomes the editor's document through `bb-markdown`'s parser (through `bb-wasm` in the browser), and the editor's document becomes Markdown through one writer in `bb-markdown`. No Markdown or HTML library is in the browser: a second parser could disagree with the renderer, which is what this record forbids. The editor is never set from an HTML string.
3. **A round trip changes nothing.** Markdown, then the editor's document, then Markdown again gives the same text in the one normal form the writer writes, for every text of the sanitizer corpus and for generated texts. A text the schema cannot hold whole (raw HTML, a footnote, a heading of level 5) opens as its Markdown in a plain text box, with a sentence that says why, and is saved as it is, never silently changed.
4. **Chips while typing.** An issue ID typed in the editor becomes a chip node at once, and shows its status and title when the server answers for the reader by the read of tokens of "Change (M3 WP-07)"; an ID the reader may not see stays plain text.

How it is built (the page editor, 2026-12-05): the conversion is `bb_markdown::editor`, which reads a text with the same pipeline the HTML is written from (`render::read`: the same events, tokens and allow list) and writes a document with one writer; the one list of nodes and marks is `bb_markdown::editor::schema`. The renderer learned checklists for it (`- [x]`, a box that cannot be clicked). The browser runs the conversion in a WebAssembly module of its own, `bb-wasm-editor`, fetched the first time a page is edited: the module of `bb-wasm` had no room left in its budget, and a list or a preview does not need the editor's reader and writer. A page whose normal form is not read back as the same document opens as text too, so the editor never changes a page on its first save; a page opened and changed back gives the very text it started from. Pasted or dropped content is read only as its plain text, as Markdown, through `bb-markdown`: the editor never reads HTML from the clipboard (the content security policy allows no second Trusted Types policy for it), so a part of a web page keeps its words and Markdown keeps its nodes.

Enforced by (additional): SEC-RICHTEXT (no `@tiptap/markdown`, `prosemirror-markdown`, `markdown-it` or `marked` in the browser's lockfile, no `setContent` with HTML, and the round trip of the sanitizer corpus through the editor's document gives the same Markdown), DOC-GENERATED (the generated schema, `cargo xtask gen editor-schema`), ARCH-WASM, PERF-BUNDLE (the module of the editor and the editor's own chunk, never on the first page); the tests `sec_13_the_corpus_goes_through_the_editor_and_comes_back_the_same` (`crates/bb-markdown/tests/render.rs`, beside the corpus test of the renderer), `doc_01_markdown_to_the_editor_and_back_changes_nothing` (property test), `sec_13_any_text_of_a_document_is_written_without_html` (property test) and `doc_01_a_text_the_editor_cannot_hold_opens_as_text_and_is_saved_as_it_is` (`crates/bb-markdown/tests/editor.rs`), `doc_01_the_editor_schema_is_the_generated_one` (`web/tooling/page-editor-schema.test.ts`), and the browser tests `doc_01_pasted_html_keeps_only_its_text_and_the_nodes_of_the_schema`, `doc_04_a_typed_issue_id_becomes_a_chip_only_for_an_issue_the_reader_sees` (with `expectStill` while it resolves) and `doc_01_a_page_changed_back_gives_the_text_it_started_from_byte_for_byte` (`web/app/e2e/page-editor.spec.ts`).
