/**
 * What is pasted or dropped into the editor, and what is copied out of it (SEC-RICHTEXT, ADR-0011
 * amendment 2026-12-04). Pasted HTML is never read: the editor takes the plain text of the
 * clipboard and reads it as Markdown with `bb-markdown`, so a pasted page keeps only its text and
 * the nodes of the schema, and the browser has no HTML parser of its own (the content security
 * policy allows no other Trusted Types policy either). A text the editor cannot hold goes in as
 * the text it is. What is copied is its Markdown, so a copy within the page comes back whole.
 */
import { Node as PmNode, Slice } from "@tiptap/pm/model";
import { TextSelection } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";

import { PASTED } from "./chips-typing.ts";
import type { Conversion } from "./conversion.ts";
import type { NodeKind } from "./editor-schema.generated.ts";

/** The kind of the plain text on the clipboard. */
const PLAIN_TEXT = "text/plain";

/** The kind of the document that a selection is wrapped in to be written as Markdown. */
const DOC: NodeKind = "doc";

/** Puts the text in where the selection is: as the nodes of its Markdown, or as plain text. */
function insertText(
  view: EditorView,
  text: string,
  conversion: Conversion,
  imageHosts: readonly string[],
): void {
  const opened = conversion.open(text, imageHosts);
  const transaction =
    "document" in opened
      ? view.state.tr.replaceSelection(
          Slice.maxOpen(PmNode.fromJSON(view.state.schema, opened.document).content),
        )
      : view.state.tr.insertText(text);
  view.dispatch(transaction.setMeta(PASTED, true).scrollIntoView());
}

/** What the clipboard and a drop from outside the editor are turned into. */
export interface ClipboardOptions {
  readonly conversion: Conversion;
  readonly imageHosts: readonly string[];
}

/** The DOM events the editor takes over: paste, and a drop from outside the editor. */
export function clipboardEvents({ conversion, imageHosts }: ClipboardOptions) {
  return {
    paste: (view: EditorView, event: ClipboardEvent): boolean => {
      const text = event.clipboardData?.getData(PLAIN_TEXT) ?? "";
      event.preventDefault();
      if (text !== "" && view.editable) {
        insertText(view, text, conversion, imageHosts);
      }
      return true;
    },
    drop: (view: EditorView, event: DragEvent): boolean => {
      // What is dragged inside the editor moves as nodes; only what comes from outside is read.
      if (view.dragging !== null) {
        return false;
      }
      event.preventDefault();
      const text = event.dataTransfer?.getData(PLAIN_TEXT) ?? "";
      const place = view.posAtCoords({ left: event.clientX, top: event.clientY });
      if (text !== "" && view.editable && place !== null) {
        view.dispatch(
          view.state.tr.setSelection(TextSelection.near(view.state.doc.resolve(place.pos))),
        );
        insertText(view, text, conversion, imageHosts);
      }
      return true;
    },
  };
}

/** The Markdown of what is copied, as the plain text of the clipboard. */
export function clipboardMarkdown({ conversion, imageHosts }: ClipboardOptions) {
  return (slice: Slice): string => {
    const content: unknown = slice.content.toJSON();
    return conversion.markdown({ type: DOC, content }, imageHosts);
  };
}
