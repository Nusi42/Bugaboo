import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import {
  Icon,
  iconName,
  iconSize,
  Link,
  partOf,
  part,
  ShowMoreOf,
  useHoldWhileReading,
} from "@bugaboo/ui";
import { useId } from "react";

import { documentAddress } from "../../shared/document-address.ts";
import { IssueReadProblem } from "../../shared/IssueReadProblem.tsx";
import type { IssueBlockProps } from "../issues/index.ts";
import { BY_HAND } from "../../shared/document-links.ts";
import { useIssueDocuments } from "./issue-documents.ts";

/** One document of the issue: its icon, its link, and how it is linked. */
function DocumentLine({ document }: { readonly document: Schema<"IssueDocumentItem"> }) {
  return (
    <li {...partOf(part.issueDocument)}>
      <Icon name={document.kind === "file" ? iconName.file : iconName.page} size={iconSize.small} />
      <Link href={documentAddress(document.project.short_name, document.id, document.name)}>
        {document.name}
      </Link>
      <span {...partOf(part.muted)}>
        {document.kinds.includes(BY_HAND)
          ? t("documents.issue-linked")
          : t("documents.issue-mentioned-in")}
      </span>
    </li>
  );
}

/**
 * *Documents* of an issue (DOC-04, UX §4.4): the pages that name it (*Mentioned in*) and the pages and files linked to
 * it by hand, after its related issues and files. Only documents the reader may open are listed, with no count of
 * others.
 */
export function IssueDocumentsBlock({ readableId }: Pick<IssueBlockProps, "readableId">) {
  const heading = useId();
  const { list, documents } = useIssueDocuments(readableId);
  useHoldWhileReading(list.isLoading);
  return (
    <section {...partOf(part.stack)} aria-labelledby={heading}>
      <h2 id={heading} {...partOf(part.issueSectionTitle)}>
        {t("documents.of-issue")}
      </h2>
      {list.isError ? <IssueReadProblem error={list.error} /> : null}
      <div>
        {documents.length === 0 ? (
          <p {...partOf(part.muted)}>{t("documents.of-issue-none")}</p>
        ) : (
          <ul
            {...partOf(part.list, { variants: ["tight"] })}
            aria-label={t("documents.of-issue-list")}
          >
            {documents.map((document) => (
              <DocumentLine key={document.id} document={document} />
            ))}
          </ul>
        )}
      </div>
      <ShowMoreOf label={t("documents.issue-more")} list={list} />
    </section>
  );
}
