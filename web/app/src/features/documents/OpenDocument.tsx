import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part, useLayout } from "@bugaboo/ui";
import { useState } from "react";

import { documentKeys } from "../../shared/document-keys.ts";
import { NotFoundPage, QueryGate } from "../shell/index.ts";
import { DocumentAround } from "./DocumentAround.tsx";
import { DocumentMain } from "./DocumentMain.tsx";
import { useDocument, type DocumentShown } from "./documents.ts";
import { useActionsOf, useNameInAddress, useTreeOpenAt } from "./open-hooks.ts";
import { useSection } from "./section.ts";

/** One open document in the middle, with what stands around it. */
function Opened({
  item,
  name,
}: {
  readonly item: DocumentShown;
  readonly name: string | undefined;
}) {
  useNameInAddress(item, name);
  useTreeOpenAt(item);
  const tablet = useLayout() === "tablet";
  const actions = useActionsOf(item);
  const [info, setInfo] = useState(false);
  return (
    <>
      <div {...partOf(part.documentsMain)}>
        <DocumentMain
          item={item}
          actions={
            tablet ? (
              <Button
                look={buttonLook.quiet}
                onPress={() => {
                  setInfo(true);
                }}
              >
                {t("documents.info")}
              </Button>
            ) : null
          }
        />
      </div>
      <DocumentAround item={item} actions={actions} info={info} onInfo={setInfo} />
    </>
  );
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
      {() => (read.data === undefined ? null : <Opened item={read.data} name={name} />)}
    </QueryGate>
  );
}
