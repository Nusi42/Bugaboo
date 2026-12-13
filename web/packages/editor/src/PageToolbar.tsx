import type { Editor } from "@tiptap/core";
import { useSyncExternalStore } from "react";
import { Button, Toolbar, ToggleButton } from "react-aria-components";
import { buttonLook, part, partOf } from "@bugaboo/ui";

import type { PageEditorLabels } from "./labels.ts";
import { keyShortcuts, toolName, toolsInOrder, type Tool } from "./tools.ts";

/** The editor's state, a new one with every transaction: the buttons follow it. */
function useEditorState(editor: Editor): Editor["state"] {
  return useSyncExternalStore(
    (changed) => {
      editor.on("transaction", changed);
      return () => {
        editor.off("transaction", changed);
      };
    },
    () => editor.state,
  );
}

/** A button of the toolbar is a quiet word button; the theme marks the one that is pressed. */
const toolPart = partOf(part.button, { variants: [buttonLook.quiet] });

/** The attribute that names the key of a button for screen readers. */
const KEY_SHORTCUTS = "aria-keyshortcuts";

/**
 * Names the key of a button on its element: React Aria's buttons pass no `aria-keyshortcuts` on,
 * so it is put on the element they draw.
 */
function withKeys(key: string): (element: HTMLElement | null) => void {
  return (element: HTMLElement | null) => {
    element?.setAttribute(KEY_SHORTCUTS, keyShortcuts(key));
  };
}

export interface PageToolbarProps {
  readonly editor: Editor;
  readonly labels: PageEditorLabels;
  /** Opens the window that adds an image. */
  readonly onImage: () => void;
  /** The page is being saved: no change until the answer is there. */
  readonly isDisabled: boolean;
}

/**
 * The row of word buttons above the text (UX §4.8): a toolbar of React Aria, reached by Tab and
 * walked with the arrow keys; every button has its name and its key, and is pressed where the
 * cursor stands in what it makes.
 */
export function PageToolbar({ editor, labels, onImage, isDisabled }: PageToolbarProps) {
  useEditorState(editor);
  const press = (tool: Tool) => {
    if (tool.name === toolName.image) {
      onImage();
    } else {
      tool.run(editor);
    }
  };
  return (
    <Toolbar aria-label={labels.toolbar} {...partOf(part.markdownToolbar, { variants: ["page"] })}>
      {toolsInOrder.map((tool) =>
        tool.isOn === undefined ? (
          <Button
            key={tool.name}
            {...toolPart}
            ref={withKeys(tool.key)}
            isDisabled={isDisabled}
            onPress={() => {
              press(tool);
            }}
          >
            {labels[tool.name]}
          </Button>
        ) : (
          <ToggleButton
            key={tool.name}
            {...toolPart}
            ref={withKeys(tool.key)}
            isSelected={tool.isOn(editor)}
            isDisabled={isDisabled}
            onChange={() => {
              press(tool);
            }}
          >
            {labels[tool.name]}
          </ToggleButton>
        ),
      )}
    </Toolbar>
  );
}
