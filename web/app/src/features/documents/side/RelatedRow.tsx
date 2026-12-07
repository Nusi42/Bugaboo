import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Button, buttonLook } from "@bugaboo/ui";

import { messageOf } from "../../../shared/errors.ts";
import { IssueRefRow } from "../../relations/index.ts";
import { unlinkIssue, type DocumentShown } from "../documents.ts";
import { BY_HAND } from "./links.ts";

export interface RelatedRowProps {
  readonly item: DocumentShown;
  readonly related: Schema<"DocumentIssueItem">;
  readonly onProblem: (problem: string) => void;
}

/** One related issue of a page or file: how it is linked, and *Take away* for a link made by hand. */
export function RelatedRow({ item, related, onProblem }: RelatedRowProps) {
  const { issue, kinds } = related;
  const byHand = kinds.includes(BY_HAND);
  return (
    <li>
      <IssueRefRow
        issue={issue}
        meaning={byHand ? t("documents.linked-by-hand") : t("documents.mentioned-in")}
        action={
          item.may_change && byHand ? (
            <Button
              look={buttonLook.quiet}
              aria-label={t("documents.unlink", { issue: issue.readable_id })}
              onPress={() => {
                unlinkIssue(item, issue.readable_id).catch((error: unknown) => {
                  onProblem(messageOf(error));
                });
              }}
            >
              {t("documents.unlink-short")}
            </Button>
          ) : null
        }
      />
    </li>
  );
}
