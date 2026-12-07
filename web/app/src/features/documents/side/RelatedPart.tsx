import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, ListGrid, partOf, part, ShowMoreOf } from "@bugaboo/ui";
import { useState } from "react";

import { useSection } from "../section.ts";
import type { SidePartProps } from "../side-registry.ts";
import { useRelatedIssues } from "./links.ts";
import { RelatedRow } from "./RelatedRow.tsx";
import { LinkIssueWindow } from "./LinkIssueWindow.tsx";

/**
 * *Related issues* of a page or file (DOC-04, UX §4.8): the issues its newest version names (*Mentioned in*) and those
 * linked by hand, only those the reader may see and with no count of others; *Link an issue* finds one by its ID or
 * words of its title.
 */
export function RelatedPart({ item }: SidePartProps) {
  const section = useSection();
  const [problem, setProblem] = useState<string | undefined>();
  const { list, related } = useRelatedIssues(item);
  return (
    <>
      {problem === undefined ? null : <Alert tone={alertTone.danger}>{problem}</Alert>}
      {related.length === 0 && !list.isPending ? (
        <p {...partOf(part.muted)}>{t("documents.related-none")}</p>
      ) : null}
      {related.length === 0 ? null : (
        <ListGrid label={t("documents.related-issues")}>
          {related.map((each) => (
            <RelatedRow key={each.issue.id} item={item} related={each} onProblem={setProblem} />
          ))}
        </ListGrid>
      )}
      <ShowMoreOf label={t("documents.more-related")} list={list} />
      {item.may_change ? (
        <Button
          onPress={() => {
            section.show((close) => <LinkIssueWindow item={item} onClose={close} />);
          }}
        >
          {t("documents.link-issue")}
        </Button>
      ) : null}
    </>
  );
}
