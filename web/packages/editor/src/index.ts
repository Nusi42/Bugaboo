/**
 * The page editor (DOC-01, ADR-0009 and ADR-0011 amendments 2026-12-04): a chunk of its own, which
 * the screen of a page loads with `import()` the first time a page is edited (PERF-04).
 */
export { PageEditor, type PageEditorProps } from "./PageEditor.tsx";
export type { PageEditorLabels } from "./labels.ts";
export type { ChipAnswers, ChipFacts, ChipReader } from "./chips.ts";
export type { Unheld } from "./editor-schema.generated.ts";
