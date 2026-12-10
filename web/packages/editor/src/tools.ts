/**
 * The buttons of the toolbar and their keys (UX §4.8, UX-04): *Heading, Bold, List, Checklist,
 * Table, Image, Code*. Each is written once here: what it does, whether it is on where the cursor
 * stands, and its key, which the editor binds and the button names for screen readers.
 */
import { Extension, type Editor } from "@tiptap/core";

import { toolName, type ToolName } from "./tool-names.ts";

export { toolName, type ToolName };

/** The level of the heading the toolbar makes: the name of the page is its title above it. */
const TOOLBAR_HEADING_LEVEL = 2;
/** The table the toolbar adds: a head and two rows of three cells. */
const NEW_TABLE = { rows: 3, cols: 3, withHeaderRow: true } as const;

/** One button: its key (Tiptap's notation, `Mod` is Cmd on a Mac and Ctrl elsewhere). */
export interface Tool {
  readonly name: ToolName;
  readonly key: string;
  /** Does it; the image asks for its address first, so the screen does that one. */
  readonly run: (editor: Editor) => boolean;
  /** Whether it is on where the cursor stands; `undefined` for a button that only adds. */
  readonly isOn?: (editor: Editor) => boolean;
}

export const tools: readonly Tool[] = [
  {
    name: toolName.heading,
    key: "Mod-Alt-2",
    run: (editor) => editor.chain().focus().toggleHeading({ level: TOOLBAR_HEADING_LEVEL }).run(),
    isOn: (editor) => editor.isActive("heading"),
  },
  {
    name: toolName.bold,
    key: "Mod-b",
    run: (editor) => editor.chain().focus().toggleBold().run(),
    isOn: (editor) => editor.isActive("bold"),
  },
  {
    name: toolName.list,
    key: "Mod-Shift-8",
    run: (editor) => editor.chain().focus().toggleBulletList().run(),
    isOn: (editor) => editor.isActive("bulletList"),
  },
  {
    name: toolName.checklist,
    key: "Mod-Shift-9",
    run: (editor) => editor.chain().focus().toggleTaskList().run(),
    isOn: (editor) => editor.isActive("taskList"),
  },
  {
    name: toolName.table,
    key: "Mod-Alt-t",
    run: (editor) => editor.chain().focus().insertTable(NEW_TABLE).run(),
  },
  {
    name: toolName.image,
    key: "Mod-Alt-i",
    run: () => false,
  },
  {
    name: toolName.code,
    key: "Mod-Alt-c",
    run: (editor) => editor.chain().focus().toggleCodeBlock().run(),
    isOn: (editor) => editor.isActive("codeBlock"),
  },
];

/**
 * The buttons in the order they stand: the order of `toolName`, which the room a page that is read keeps for the
 * toolbar follows too, so the two are written once.
 */
export const toolsInOrder: readonly Tool[] = Object.values(toolName).flatMap((name) =>
  tools.filter((tool) => tool.name === name),
);

/** The words of a key for screen readers (`aria-keyshortcuts`): `Mod-b` is `Control+B Meta+B`. */
export function keyShortcuts(key: string): string {
  const parts = key.split("-").map((part) => {
    if (part === "Alt" || part === "Shift") {
      return part;
    }
    return part.length === 1 ? part.toUpperCase() : part;
  });
  const rest = parts.filter((part) => part !== "Mod").join("+");
  return parts.includes("Mod") ? `Control+${rest} Meta+${rest}` : rest;
}

/** Binds the keys of the toolbar; the image's key asks the screen for its window. */
export function toolKeys(openImage: () => void) {
  return Extension.create({
    name: "toolKeys",
    addKeyboardShortcuts() {
      return Object.fromEntries(
        tools.map((tool) => [
          tool.key,
          () => {
            if (tool.name === toolName.image) {
              openImage();
              return true;
            }
            return tool.run(this.editor);
          },
        ]),
      );
    },
  });
}
