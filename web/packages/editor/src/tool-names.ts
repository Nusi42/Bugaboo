import type { PageEditorLabels } from "./labels.ts";

/**
 * What the buttons of the toolbar do, in the order they stand (UX §4.8). A module of its own, with nothing of the
 * editor in it, so a page that is read can keep the room of the toolbar without loading the editor.
 */
export const toolName = {
  heading: "heading",
  bold: "bold",
  list: "list",
  checklist: "checklist",
  table: "table",
  image: "image",
  code: "code",
} as const satisfies Partial<Record<keyof PageEditorLabels, string>>;
export type ToolName = (typeof toolName)[keyof typeof toolName];
