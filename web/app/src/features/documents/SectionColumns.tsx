import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";

import type { OneProject } from "../projects/index.ts";
import { DocumentTree } from "./DocumentTree.tsx";
import { SearchInProject } from "./search/SearchInProject.tsx";
import { TreeHead } from "./TreeHead.tsx";

/** The middle while nothing is open: the name of the documents and where to begin. */
export function NothingOpen({ project }: { readonly project: OneProject }) {
  return (
    <div {...partOf(part.documentsMain)}>
      <h1 {...partOf(part.documentHeadName)}>
        {t("documents.page-title", { project: project.project.name })}
      </h1>
      <p {...partOf(part.muted)}>{t("documents.choose")}</p>
    </div>
  );
}

/** The column of the tree, with what stands above it. */
export function TreeColumn() {
  return (
    <div {...partOf(part.documentsTree)}>
      <SearchInProject />
      <TreeHead />
      <DocumentTree />
    </div>
  );
}
