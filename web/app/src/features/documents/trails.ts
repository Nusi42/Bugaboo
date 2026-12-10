import { t } from "@bugaboo/messages";
import type { LayoutMode } from "@bugaboo/ui";
import { useMemo } from "react";

import { documentAddress } from "../../shared/document-address.ts";
import { addressInProject, paths, projectAddress } from "../../shared/paths.ts";
import { useNarrowSidebarWhile, usePageTrail, type TrailStep } from "../shell/index.ts";
import type { DocumentShown } from "./documents.ts";

/**
 * Where the open document stands in the top bar (UX §3.1, §3.3): the project, its *Documents*, and the document, whose
 * name is the title in the bar of a phone; *Back* goes to the documents.
 */
export function useDocumentTrail(item: DocumentShown): void {
  const project = item.project;
  const steps = useMemo(
    (): readonly TrailStep[] => [
      { label: project.name, href: projectAddress(project.short_name) },
      {
        label: t("documents.nav"),
        href: addressInProject(paths.projectDocuments, project.short_name),
      },
      { label: item.name, href: documentAddress(project.short_name, item.id, item.name) },
    ],
    [project, item.id, item.name],
  );
  usePageTrail(steps);
}

/**
 * What the section does to the shell around it: on a computer the menu narrows to icons, so three columns have room,
 * as for an open issue (UX §3.1). While nothing is open, the trail of the project page names the documents.
 */
export function useAroundTheSection(layout: LayoutMode): void {
  useNarrowSidebarWhile(layout === "computer");
}

/** Where the trash stands in the top bar (UX §3.1, §4.8): the project, its *Documents*, and *Trash*, which a phone names. */
export function useTrashTrail(project: {
  readonly name: string;
  readonly short_name: string;
}): void {
  const steps = useMemo(
    (): readonly TrailStep[] => [
      { label: project.name, href: projectAddress(project.short_name) },
      {
        label: t("documents.nav"),
        href: addressInProject(paths.projectDocuments, project.short_name),
      },
      {
        label: t("documents.trash.nav"),
        href: addressInProject(paths.projectDocumentsTrash, project.short_name),
      },
    ],
    [project.name, project.short_name],
  );
  usePageTrail(steps);
}
