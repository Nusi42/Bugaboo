import { t } from "@bugaboo/messages";
import { partOf, part, useLayout } from "@bugaboo/ui";
import { useMemo, useState } from "react";

import { projectPages } from "../../shared/project-pages.ts";
import { ProjectGate, type OneProject } from "../projects/index.ts";
import { DocumentTree } from "./DocumentTree.tsx";
import { OpenDocument } from "./OpenDocument.tsx";
import { registerDocumentParts } from "./register-parts.ts";
import type { WindowOf } from "./row-actions.ts";
import { SectionContext, type Section } from "./section.ts";

registerDocumentParts();

/** The middle while nothing is open: the name of the documents and where to begin. */
function NothingOpen({ project }: { readonly project: OneProject }) {
  return (
    <div {...partOf(part.documentsMain)}>
      <h1 {...partOf(part.documentHeadName)}>
        {t("documents.heading", { project: project.project.name })}
      </h1>
      <p {...partOf(part.muted)}>{t("documents.choose")}</p>
    </div>
  );
}

/** The column of the tree, with what stands above it. */
function TreeColumn() {
  return (
    <div {...partOf(part.documentsTree)}>
      <DocumentTree />
    </div>
  );
}

interface SectionProps {
  readonly project: OneProject;
  readonly document: string | undefined;
  readonly name: string | undefined;
}

/**
 * The documents of a project in three columns on a computer (UX §4.8, §3.1): the tree, the open folder, page or file,
 * and its side; on a tablet the side is behind *Info*; on a phone the tree is the first screen and a document opens
 * full screen (§3.3). Each column scrolls on its own, so the others stay where they are.
 */
function DocumentsSection({ project, document, name }: SectionProps) {
  const layout = useLayout();
  const [windowOf, setWindowOf] = useState<WindowOf | null>(null);
  const shortName = project.project.short_name;
  const section = useMemo<Section>(
    () => ({
      project: shortName,
      permissions: project.permissions,
      current: document,
      show: (window) => {
        setWindowOf(() => window);
      },
    }),
    [shortName, project.permissions, document],
  );
  const phone = layout === "phone";
  return (
    <SectionContext value={section}>
      <div {...partOf(part.documents, { variants: [layout] })}>
        {phone && document !== undefined ? null : <TreeColumn />}
        {document === undefined ? (
          phone ? null : (
            <NothingOpen project={project} />
          )
        ) : (
          <OpenDocument id={document} name={name} />
        )}
      </div>
      {windowOf?.(() => {
        setWindowOf(null);
      })}
    </SectionContext>
  );
}

export interface DocumentsPageProps {
  /** The project as the address names it: a short name (also an old one) or an ID. */
  readonly address: string;
  /** The address of the open folder or document; none at the top. */
  readonly document: string | undefined;
  /** The name after it in the address, which only reads well. */
  readonly name: string | undefined;
}

/**
 * *Documents* of a project, `/p/WEB/docs` and `/p/WEB/docs/<id>/<name>` (DOC-01, UX §4.8, ADR-0051). A project the
 * person may not see is not found, like one that does not exist.
 */
export function DocumentsPage({ address, document, name }: DocumentsPageProps) {
  return (
    <ProjectGate address={address} page={projectPages.documents}>
      {(project) => <DocumentsSection project={project} document={document} name={name} />}
    </ProjectGate>
  );
}
