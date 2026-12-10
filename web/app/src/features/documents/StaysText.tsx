import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { documentsKind, keepRulesOptions, periodText } from "../settings/index.ts";

/** How long the trash keeps what it holds, and, where the documents are kept longer than that, what that means for them. */
export function StaysText() {
  const rules = useQuery(keepRulesOptions());
  const trash = rules.data?.rules.find((each) => each.kind === "document-trash");
  const documents = rules.data?.rules.find((each) => each.kind === documentsKind);
  const longer = documents !== undefined && documents.period.count > 0 && trash !== undefined;
  return (
    <>
      {trash === undefined ? null : (
        <p {...partOf(part.muted)}>
          {t("documents.trash.stays", { period: periodText(trash.period) })}
        </p>
      )}
      {longer ? (
        <p {...partOf(part.muted)}>
          {t("documents.trash.kept", { period: periodText(documents.period) })}
        </p>
      ) : null}
    </>
  );
}
