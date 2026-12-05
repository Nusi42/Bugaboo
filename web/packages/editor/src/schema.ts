/**
 * The editor's nodes and marks: Tiptap's, held to the one list of `bb-markdown`
 * (`editor-schema.generated.ts`, ADR-0011 amendment 2026-12-04). Only what the renderer shows can
 * be in a page: the headings of its levels, its marks, its lists and checklists, tables whose cells
 * hold one line, images and issue chips. A test compares the schema Tiptap builds with the generated
 * list, so a Tiptap update that changes a node cannot pass unseen.
 */
import type { AnyExtension } from "@tiptap/core";
import { Code } from "@tiptap/extension-code";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Table, TableCell, TableHeader, TableRow } from "@tiptap/extension-table";
import { StarterKit } from "@tiptap/starter-kit";

import { HEADING_LEVELS, type MarkKind } from "./editor-schema.generated.ts";
import type { PageEditorLabels } from "./labels.ts";
import { ownExtensions, type OwnOptions } from "./own-nodes.ts";
import { specOf } from "./spec.ts";

/** The mark of code, which shuts out only itself. */
const CODE: MarkKind = "code";

/** What the extensions need besides the generated list. */
export interface SchemaOptions extends OwnOptions {
  /** The names of the boxes of a checklist. */
  readonly labels: Pick<PageEditorLabels, "itemDone" | "itemNotDone">;
}

/** The extensions of the editor: exactly the nodes and marks of the generated list. */
export function extensionsOf({
  conversion,
  imageHosts,
  labels,
  chips,
}: SchemaOptions): AnyExtension[] {
  const cell = specOf("tableCell");
  return [
    StarterKit.configure({
      heading: { levels: [...HEADING_LEVELS] },
      underline: false,
      code: false,
      trailingNode: false,
      link: {
        openOnClick: false,
        autolink: true,
        linkOnPaste: false,
        isAllowedUri: (address) => conversion.linkAllowed(address),
      },
    }),
    // Code in a line may be bold or a link too, as Markdown writes it: it shuts out only itself.
    Code.extend({ excludes: CODE }),
    TaskList,
    TaskItem.configure({
      nested: true,
      a11y: { checkboxLabel: (_node, checked) => (checked ? labels.itemDone : labels.itemNotDone) },
    }),
    Table.configure({ resizable: false }),
    TableRow.extend({ content: specOf("tableRow").content }),
    TableHeader.extend({ content: specOf("tableHeader").content }),
    TableCell.extend({ content: cell.content }),
    ...ownExtensions({ conversion, imageHosts, chips }),
  ];
}
