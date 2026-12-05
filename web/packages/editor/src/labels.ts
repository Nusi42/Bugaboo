import type { Unheld } from "./editor-schema.generated.ts";

/** The words of the page editor, already in the language of the person (the screen gives them). */
export interface PageEditorLabels {
  /** The name of the text box of the page, for screen readers. */
  readonly text: string;
  /** The name of the group of buttons above it. */
  readonly toolbar: string;
  readonly heading: string;
  readonly bold: string;
  readonly list: string;
  readonly checklist: string;
  readonly table: string;
  readonly image: string;
  readonly code: string;
  /** The name of the box of an item of a checklist, done or not. */
  readonly itemDone: string;
  readonly itemNotDone: string;
  /** The window that adds an image: its title, its two boxes and its button. */
  readonly imageTitle: string;
  readonly imageAddress: string;
  readonly imageDescription: string;
  readonly imageAdd: string;
  /** Said when the address of an image is one the page would not show. */
  readonly imageRefused: string;
  readonly cancel: string;
  /** The sentence above the plain box of a page the editor cannot hold, for each reason. */
  readonly unheld: Readonly<Record<Unheld, string>>;
}
