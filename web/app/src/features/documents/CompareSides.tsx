import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { MarkedWords } from "../../shared/MarkedWords.tsx";
import { compareRows } from "../../shared/text-compare.ts";
import { FileFacts } from "./FileFacts.tsx";
import { isTextFile, useFileText } from "./file-text.ts";
import { savedText } from "./versions.ts";

type Content = Schema<"VersionContentItem">;

/** The head of one side: which version, who saved it and when. */
function SideHead({ content }: { readonly content: Content }) {
  return (
    <div {...partOf(part.stack)}>
      <span {...partOf(part.strong)}>
        {t("documents.versions.number", { number: content.version.number ?? 0 })}
      </span>
      <span {...partOf(part.filesMeta)}>{savedText(content.version)}</span>
      {content.version.note === undefined || content.version.note === null ? null : (
        <span {...partOf(part.filesMeta)}>
          {t("documents.versions.note", { note: content.version.note })}
        </span>
      )}
    </div>
  );
}

/** One paragraph of both versions, side by side, with the words the other lacks marked. */
function ParagraphRow({ mine, theirs }: { readonly mine: string; readonly theirs: string }) {
  return (
    <div {...partOf(part.textCompareRow)}>
      <div {...partOf(part.textCompareChoice)}>
        <MarkedWords text={mine} other={theirs} />
      </div>
      <div {...partOf(part.textCompareChoice)}>
        <MarkedWords text={theirs} other={mine} />
      </div>
    </div>
  );
}

/** The words of two versions of a page, paragraph by paragraph, the words that the other has not marked. */
function PageSides({ from, to }: { readonly from: string; readonly to: string }) {
  const rows = compareRows(from, to);
  const lines: ReactNode[] = [];
  for (const [place, row] of rows.entries()) {
    lines.push(<ParagraphRow key={place} mine={row.mine} theirs={row.theirs} />);
  }
  return rows.every((row) => row.same) ? (
    <p {...partOf(part.muted)}>{t("documents.compare.same-text")}</p>
  ) : (
    <div {...partOf(part.textCompare)}>{lines}</div>
  );
}

/** The two versions of a file next to each other, with their previews, names and sizes. */
function FileSides({ from, to }: { readonly from: Content; readonly to: Content }) {
  return (
    <div {...partOf(part.textCompareRow)}>
      {[from, to].map((content) =>
        content.file === undefined || content.file === null ? null : (
          <div key={content.version.number} {...partOf(part.textCompareChoice)}>
            <FileFacts file={content.file} showPreview={content.file.given} />
          </div>
        ),
      )}
    </div>
  );
}

/** Two text files: their facts, and their words compared like a page once they are read. */
function TextFileSides({ from, to }: { readonly from: Content; readonly to: Content }) {
  const before = useFileText(from.file);
  const after = useFileText(to.file);
  return (
    <div {...partOf(part.stack)}>
      <FileSides from={from} to={to} />
      {before.data === undefined || after.data === undefined ? null : (
        <PageSides from={before.data} to={after.data} />
      )}
    </div>
  );
}

/** What the two versions are, side by side: the words of a page or of a text file, or the files with their previews. */
export function Sides({ from, to }: { readonly from: Content; readonly to: Content }) {
  return (
    <div {...partOf(part.stack)}>
      <div {...partOf(part.textCompareRow)}>
        <SideHead content={from} />
        <SideHead content={to} />
      </div>
      {from.text !== undefined &&
      from.text !== null &&
      to.text !== undefined &&
      to.text !== null ? (
        <PageSides from={from.text} to={to.text} />
      ) : isTextFile(from.file) && isTextFile(to.file) ? (
        <TextFileSides from={from} to={to} />
      ) : (
        <FileSides from={from} to={to} />
      )}
    </div>
  );
}
