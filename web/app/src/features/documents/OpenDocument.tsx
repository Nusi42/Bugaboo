import { partOf, part } from "@bugaboo/ui";

import { documentKeys } from "../../shared/document-keys.ts";
import { NotFoundPage, QueryGate } from "../shell/index.ts";
import { entryKind, useDocument, type DocumentShown } from "./documents.ts";
import { OpenedFrame } from "./OpenedFrame.tsx";
import { useNameInAddress, useTreeOpenAt } from "./open-hooks.ts";
import { useDocumentTrail } from "./trails.ts";
import { PageOpened } from "./page/PageOpened.tsx";
import { TrashedOpened } from "./TrashedOpened.tsx";
import { useSection } from "./section.ts";

/** One open document: a page is read and edited; a folder and a file show the body of their kind; one in the trash says so. */
function Opened({
  item,
  name,
}: {
  readonly item: DocumentShown;
  readonly name: string | undefined;
}) {
  useNameInAddress(item, name);
  useTreeOpenAt(item);
  useDocumentTrail(item);
  if (item.in_trash) {
    return <TrashedOpened item={item} />;
  }
  return item.kind === entryKind.page ? <PageOpened item={item} /> : <OpenedFrame item={item} />;
}

export interface OpenDocumentProps {
  /** The address of the document. */
  readonly id: string;
  /** The name in the address, which only reads well. */
  readonly name: string | undefined;
}

/**
 * The folder, page or file the address names (UX §4.8). One the reader may not see, a restricted one included, is
 * *Not found*, exactly like one that does not exist (ADR-0051, decision 7).
 */
export function OpenDocument({ id, name }: OpenDocumentProps) {
  const section = useSection();
  const read = useDocument(section.project, id);
  return (
    <QueryGate
      error={read.error}
      data={read.data}
      read={documentKeys.one(section.project, id)}
      notFound={
        <div {...partOf(part.documentsMain)}>
          <NotFoundPage />
        </div>
      }
      loading={<div {...partOf(part.documentsMain)} />}
    >
      {() =>
        read.data === undefined ? null : (
          // A document of its own, with an editor of its own: the editor of one page never saves into another.
          <Opened key={read.data.id} item={read.data} name={name} />
        )
      }
    </QueryGate>
  );
}
