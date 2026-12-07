import { t } from "@bugaboo/messages";
import { Card } from "@bugaboo/ui";

import { usePermissions } from "../../shared/use-me.ts";
import { TimeDefaultsOfProject } from "../fields/index.ts";
import {
  documentsKind,
  OldRecords,
  ProjectAiSection,
  ProjectSettingsSection,
} from "../settings/index.ts";
import type { OneProject } from "./use-projects.ts";

/**
 * The cards of a project's settings that the people who may change the project see: its own
 * settings (*Issue IDs* and the rest of the registry) and the defaults of the fields of time
 * entries; and, for the people who change the settings of the organization, the project's documents past their keep
 * period with *Delete them* (documents are kept for each project).
 */
export function ProjectSettingsCards({ project }: { readonly project: OneProject }) {
  const administrator = usePermissions().includes("change-organization-settings");
  return (
    <>
      <Card heading={t("projects.issue-ids-title")}>
        <ProjectSettingsSection projectId={project.project.id} />
      </Card>
      <Card heading={t("ai-setup.project-title")} intro={t("ai-setup.project-intro")}>
        <ProjectAiSection project={project.project.short_name} projectId={project.project.id} />
      </Card>
      <TimeDefaultsOfProject project={project} />
      {administrator ? (
        <OldRecords kind={documentsKind} project={project.project.short_name} />
      ) : null}
    </>
  );
}
