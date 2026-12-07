import { t } from "@bugaboo/messages";
import { Card, Link, partOf, part } from "@bugaboo/ui";

import { projectIssuesAddress } from "../../shared/paths.ts";

import {
  mayOpenProjectPage,
  projectPageAddress,
  projectPages,
} from "../../shared/project-pages.ts";
import { OwnFieldsOfProject } from "../fields/index.ts";
import { PinButton, pinKind } from "../pins/index.ts";
import { ProjectFacts } from "./ProjectFacts.tsx";
import { ProjectGate } from "./ProjectGate.tsx";
import { SubProjects } from "./SubProjects.tsx";
import type { OneProject } from "./use-projects.ts";

/** The page itself, once the project is known. */
function Overview({ project }: { readonly project: OneProject }) {
  return (
    <div {...partOf(part.stack)}>
      <Card heading={project.project.name} level={1}>
        <ProjectFacts project={project} />
        <Link href={projectIssuesAddress(project.project.short_name)}>
          {t("issues.of-project")}
        </Link>
        <Link href={projectPageAddress(projectPages.releases, project.project.short_name)}>
          {t(projectPages.releases.name)}
        </Link>
        {mayOpenProjectPage(projectPages.documents, project) ? (
          <Link href={projectPageAddress(projectPages.documents, project.project.short_name)}>
            {t(projectPages.documents.name)}
          </Link>
        ) : null}
        <PinButton kind={pinKind.project} target={project.project.id} />
      </Card>
      <OwnFieldsOfProject project={project} />
      <SubProjects project={project} />
    </div>
  );
}

/**
 * The overview of a project, `/p/WEB` (UX §2.1): its name, short name and where it is, its
 * sub-projects, and the way to its settings for those who may change them. An old short name opens
 * the project and the address is replaced by the current one. A project the person may not see is
 * not found, like one that does not exist.
 */
export function ProjectOverviewPage({ address }: { readonly address: string }) {
  return (
    <ProjectGate address={address} page={projectPages.overview}>
      {(project) => <Overview project={project} />}
    </ProjectGate>
  );
}
