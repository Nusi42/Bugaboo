import { partOf, part } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { bodyEntryOf } from "./bodies.ts";
import { DocumentHead } from "./DocumentHead.tsx";
import type { DocumentShown } from "./documents.ts";

export interface DocumentMainProps {
  readonly item: DocumentShown;
  /** What stands at the end of the line of the name. */
  readonly actions?: ReactNode;
  /** What stands in place of the body: the editor of a page while it is edited. */
  readonly body?: ReactNode;
  /** Whether *Pin to sidebar* stands in the head; a document in the trash has none. */
  readonly pinnable?: boolean;
}

/** The middle of the documents (UX §4.8): the open folder, page or file under its head. */
export function DocumentMain({ item, actions, body, pinnable = true }: DocumentMainProps) {
  const entry = bodyEntryOf(item.kind);
  return (
    <article {...partOf(part.documentMain)}>
      <DocumentHead item={item} actions={actions} pinnable={pinnable} />
      {body ?? (entry === undefined ? null : <entry.view item={item} />)}
    </article>
  );
}
