import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Button, buttonLook, IssueId, Link, partOf, part, StatusPill } from "@bugaboo/ui";

import { messageOf } from "../../../shared/errors.ts";
import { issueAddress } from "../../../shared/paths.ts";
import { unlinkIssue, type DocumentShown } from "../documents.ts";
import { BY_HAND } from "../../../shared/document-links.ts";

export interface RelatedRowProps {
  readonly item: DocumentShown;
  readonly related: Schema<"DocumentIssueItem">;
  readonly onProblem: (problem: string) => void;
}

/**
 * One related issue of a page or file (UX §4.8): its ID and status on the first line, its title on the second, how it
 * is linked as a quiet hint, and *Take away* for a link made by hand. What the reader may not see of it is left out.
 */
export function RelatedRow({ item, related, onProblem }: RelatedRowProps) {
  const { issue, kinds } = related;
  const byHand = kinds.includes(BY_HAND);
  return (
    <li {...partOf(part.documentRelated)}>
      <span {...partOf(part.documentRelatedLine)}>
        <Link href={issueAddress(issue.readable_id)}>
          <IssueId id={issue.readable_id} />
        </Link>
        {issue.status === undefined || issue.status === null ? null : (
          <StatusPill group={issue.status.status_group} label={issue.status.name} />
        )}
      </span>
      {issue.title === undefined || issue.title === null ? null : <span>{issue.title}</span>}
      <span {...partOf(part.documentRelatedLine)}>
        <span {...partOf(part.muted)}>
          {byHand
            ? t("documents.linked-by-hand")
            : t("documents.mentioned-in", { name: item.name })}
        </span>
        {item.may_change && byHand ? (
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
        ) : null}
      </span>
    </li>
  );
}
