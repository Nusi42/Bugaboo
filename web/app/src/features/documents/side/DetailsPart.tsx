import { t } from "@bugaboo/messages";
import { Alert, alertTone, partOf, part } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "../../../shared/errors.ts";
import { OwnFieldsOfDocument } from "../../fields/index.ts";
import { changeDocument } from "../documents.ts";
import { entryOfItem } from "../row-actions.ts";
import type { SidePartProps } from "../side-registry.ts";

/** *Details* of a page or file (CF-08, UX §4.8): its own fields, as on an issue. */
export function DetailsPart({ item }: SidePartProps) {
  const [problem, setProblem] = useState<string | undefined>();
  return (
    <>
      {problem === undefined ? null : <Alert tone={alertTone.danger}>{problem}</Alert>}
      <OwnFieldsOfDocument
        project={item.project.short_name}
        values={item.own_fields}
        version={item.version}
        mayChange={item.may_change}
        empty={<p {...partOf(part.muted)}>{t("documents.details-none")}</p>}
        onCommit={(field, value) => {
          changeDocument(item.project.short_name, entryOfItem(item), {
            fields: { [field.id]: value },
          }).then(
            () => {
              setProblem(undefined);
            },
            (error: unknown) => {
              setProblem(messageOf(error));
            },
          );
        }}
      />
    </>
  );
}
