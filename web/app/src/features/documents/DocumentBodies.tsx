import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Icon, iconName, iconSize, Link, partOf, part } from "@bugaboo/ui";
import { useRef } from "react";

import { documentAddress } from "../../shared/document-address.ts";
import type { DocumentBodyProps } from "./bodies.ts";
import { useFolder } from "./documents.ts";
import { useReportHeadings } from "./headings.ts";
import { ReadingText } from "./ReadingText.tsx";
import { useSection } from "./section.ts";

/** No chip: a page without issues, or one that is not a page. */
const noIssues: readonly Schema<"IssueRef">[] = [];

/** A page as the server rendered it: the chips show the status of the issues the reader sees. */
export function PageReading({ item }: DocumentBodyProps) {
  const body = useRef<HTMLDivElement>(null);
  const text = item.page?.text ?? "";
  const html = item.page?.html;
  useReportHeadings(body, item.id, text);
  return (
    <div ref={body} {...partOf(part.documentPageText)}>
      {html === undefined || text === "" ? (
        <p {...partOf(part.muted)}>{t("documents.empty-text")}</p>
      ) : (
        <ReadingText html={html} issues={item.page?.issues ?? noIssues} />
      )}
    </div>
  );
}

/** What an open folder holds, as links: the tree beside it shows the same, this is the way on a phone. */
export function FolderView({ item }: DocumentBodyProps) {
  const section = useSection();
  const { entries } = useFolder(section.project, item.id);
  return entries.length === 0 ? (
    <p {...partOf(part.muted)}>{t("documents.folder-empty")}</p>
  ) : (
    <ul {...partOf(part.list)}>
      {entries.map((entry) => (
        <li key={entry.id}>
          <Link href={documentAddress(section.project, entry.id, entry.name)}>{entry.name}</Link>
        </li>
      ))}
    </ul>
  );
}

/** A file: its download, until the part that shows files puts its preview here. */
export function FileDownload({ item }: DocumentBodyProps) {
  const file = item.file;
  return file === undefined || file === null ? null : (
    <p>
      <Icon name={iconName.file} size={iconSize.small} />
      <Link href={file.download_url} external>
        {t("documents.file-download")}
      </Link>
    </p>
  );
}
