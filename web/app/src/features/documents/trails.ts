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

/** The top of the documents in the top bar, while nothing is open: the project and *… documents*. */
function useDocumentsTrail(
  project: { readonly name: string; readonly short_name: string },
  on: boolean,
): void {
  const steps = useMemo(
    (): readonly TrailStep[] | undefined =>
      on
        ? [
            { label: project.name, href: projectAddress(project.short_name) },
            {
              label: t("documents.heading", { project: project.name }),
              href: addressInProject(paths.projectDocuments, project.short_name),
            },
          ]
        : undefined,
    [project.name, project.short_name, on],
  );
  usePageTrail(steps);
}

/**
 * What the section does to the shell around it: on a computer the menu narrows to icons, so three columns have room,
 * as for an open issue (UX §3.1), and while nothing is open the top bar names the documents.
 */
export function useAroundTheSection(
  project: { readonly name: string; readonly short_name: string },
  layout: LayoutMode,
  nothingOpen: boolean,
): void {
  useNarrowSidebarWhile(layout === "computer");
  useDocumentsTrail(project, nothingOpen);
}
