import { toolName } from "@bugaboo/editor/tool-names";
import { buttonLook, part, partOf } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { pageEditorLabels } from "./editor-labels.ts";

/** The words of the buttons of the toolbar, in the order they stand. */
const toolNames = Object.values(toolName);

/**
 * The page as it is read, under the room of the toolbar of its editor (UX §4.8, §6.4): the room holds the words of the
 * buttons unseen, so it wraps into as many lines as the toolbar does, and the text stands where the editor will put
 * it, at every width and size of text.
 */
export function UnderToolbarRoom({
  name,
  children,
}: {
  readonly name: string;
  readonly children: ReactNode;
}) {
  const labels = pageEditorLabels(name);
  return (
    <div {...partOf(part.documentPageStack)}>
      <div {...partOf(part.markdownToolbar, { variants: ["page", "room"] })} aria-hidden={true}>
        {toolNames.map((tool) => (
          <span key={tool} {...partOf(part.button, { variants: [buttonLook.quiet] })}>
            {labels[tool]}
          </span>
        ))}
      </div>
      {children}
    </div>
  );
}
