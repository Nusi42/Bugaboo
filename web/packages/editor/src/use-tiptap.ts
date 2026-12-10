import { Editor, Extension, type JSONContent } from "@tiptap/core";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { part, partOf } from "@bugaboo/ui";

import { chipsWhileTyping } from "./chips-typing.ts";
import { clipboardEvents, clipboardMarkdown } from "./clipboard.ts";
import type { Node } from "./editor-schema.generated.ts";
import type { PageEditorLabels } from "./labels.ts";
import { extensionsOf, type SchemaOptions } from "./schema.ts";
import { toolKeys } from "./tools.ts";

/** The document as Tiptap takes it: the same JSON, in Tiptap's (mutable) type. */
function contentOf(node: Node): JSONContent {
  return {
    type: node.type,
    ...(node.attrs === undefined ? {} : { attrs: { ...node.attrs } }),
    ...(node.content === undefined ? {} : { content: node.content.map(contentOf) }),
    ...(node.marks === undefined
      ? {}
      : {
          marks: node.marks.map((mark) => ({
            type: mark.type,
            ...(mark.attrs === undefined ? {} : { attrs: { ...mark.attrs } }),
          })),
        }),
    ...(node.text === undefined ? {} : { text: node.text }),
  };
}

/** What the editor is made from. */
export interface TiptapOptions extends SchemaOptions {
  /** The words of the editor: the name of its text box and of the boxes of a checklist. */
  readonly labels: PageEditorLabels;
  readonly document: Node;
  readonly text: string;
  readonly openImage: () => void;
}

/** The editor, made once from the document, never from HTML (SEC-RICHTEXT). */
function made(
  options: TiptapOptions,
  element: HTMLElement | null,
  onText: (text: string) => void,
): Editor {
  const { conversion, document, text, imageHosts, labels, chips, openImage } = options;
  const started = conversion.markdown(document, imageHosts);
  const clipboard = { conversion, imageHosts };
  return new Editor({
    ...(element === null ? {} : { element }),
    extensions: [
      ...extensionsOf({ conversion, imageHosts, labels, chips }),
      toolKeys(openImage),
      Extension.create({
        name: "issueChips",
        addProseMirrorPlugins: () => [chipsWhileTyping(conversion)],
      }),
    ],
    content: contentOf(document),
    injectCSS: false,
    editorProps: {
      attributes: {
        ...partOf(part.markdownPreview),
        role: "textbox",
        "aria-multiline": "true",
        "aria-label": labels.text,
      },
      handleDOMEvents: clipboardEvents(clipboard),
      clipboardTextSerializer: clipboardMarkdown(clipboard),
    },
    // A page changed back to what it was gives the text it started from, byte for byte.
    onUpdate: ({ editor }: { readonly editor: Editor }) => {
      const written = conversion.markdown(editor.getJSON(), imageHosts);
      onText(written === started ? text : written);
    },
  });
}

/** The Tiptap editor in its element, made once; `onText` and `isDisabled` may change. */
export function useTiptap(
  options: TiptapOptions,
  onText: (text: string) => void,
  isDisabled: boolean,
) {
  const host = useRef<HTMLDivElement>(null);
  const latestOnText = useRef(onText);
  const [first] = useState(options);
  const [editor, setEditor] = useState<Editor | null>(null);
  useEffect(() => {
    latestOnText.current = onText;
  }, [onText]);
  // Made before the first paint, so the toolbar and the text are drawn with the editor at once: nothing moves while it
  // starts (UX §6.4).
  useLayoutEffect(() => {
    const created = made(first, host.current, (text) => {
      latestOnText.current(text);
    });
    setEditor(created);
    return () => {
      created.destroy();
    };
  }, [first]);
  useEffect(() => {
    editor?.setEditable(!isDisabled);
  }, [editor, isDisabled]);
  return { host, editor };
}
