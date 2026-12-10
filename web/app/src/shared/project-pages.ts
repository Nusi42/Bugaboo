import type { MessageKey } from "@bugaboo/messages";
import { t } from "@bugaboo/messages";
import { iconName, type IconName } from "@bugaboo/ui/icons";

import { addressInProject, paths, type Path } from "./paths.ts";
import type { Schema } from "@bugaboo/api-client";

import type { PermissionKey } from "./permissions.ts";

/** One page of a project: where it is, what it is called, who may open it and how it is titled. */
export interface ProjectPage {
  readonly path: Extract<Path, `/p/${string}`>;
  /** The screen's name in menus and in the trail of *where you are*. */
  readonly name: MessageKey;
  readonly icon: IconName;
  /** The screen this one belongs under. */
  readonly parent: Path;
  /** The name on the tab when the page is a tab of the project settings; none for the overview. */
  readonly tab: MessageKey | null;
  /** The permission in the project that opens the page, if one decides it alone. */
  readonly needs: PermissionKey | null;
  /** The title of the browser tab; the name of the project is empty while it loads. */
  readonly title: (project: string) => string;
}

/**
 * The pages of a project, written once: the overview and the tabs of its settings. The routes, the
 * menus, the tabs, the trail, the titles and the rule who may open a page all read this table
 *, also for the order of the tabs (SSOT).
 */
export const projectPages = {
  overview: {
    path: paths.project,
    name: "nav.projects",
    icon: iconName.projects,
    parent: paths.home,
    tab: null,
    needs: null,
    title: (project) => (project === "" ? t("nav.projects") : project),
  },
  issues: {
    path: paths.projectIssues,
    name: "issues.title",
    icon: iconName.issues,
    parent: paths.project,
    tab: null,
    needs: null,
    title: (project) => (project === "" ? t("issues.title") : t("issues.page-title", { project })),
  },
  documentsTrash: {
    path: paths.projectDocumentsTrash,
    name: "documents.trash.nav",
    icon: iconName.documents,
    parent: paths.projectDocuments,
    tab: null,
    needs: "see-documents",
    title: (project) =>
      project === "" ? t("documents.trash.nav") : t("documents.trash.page-title", { project }),
  },
  releases: {
    path: paths.projectReleases,
    name: "releases.nav",
    icon: iconName.release,
    parent: paths.project,
    tab: null,
    needs: null,
    title: (project) => (project === "" ? t("releases.nav") : t("releases.title", { project })),
  },
  documents: {
    path: paths.projectDocuments,
    name: "documents.nav",
    icon: iconName.documents,
    parent: paths.project,
    tab: null,
    needs: "see-documents",
    title: (project) =>
      project === "" ? t("documents.nav") : t("documents.page-title", { project }),
  },
  settings: {
    path: paths.projectSettings,
    name: "projects.settings-link",
    icon: iconName.settings,
    parent: paths.project,
    tab: "projects.tab-general",
    // Opens for a person who may change the project or move it: `mayOpenProjectPage` says so.
    needs: null,
    title: (name) => t("projects.settings-title", { name }),
  },
  roles: {
    path: paths.projectRoles,
    name: "roles.project-link",
    icon: iconName.roles,
    parent: paths.projectSettings,
    tab: "roles.project-link",
    needs: "decide-roles",
    title: (name) => t("assignments.title-project", { name }),
  },
  members: {
    path: paths.projectMembers,
    name: "nav.project-members",
    icon: iconName.people,
    parent: paths.projectSettings,
    tab: "nav.project-members",
    needs: "decide-roles",
    title: (project) => t("project-members.title", { project }),
  },
  fields: {
    path: paths.projectFields,
    name: "nav.field-permissions",
    icon: iconName["field-permissions"],
    parent: paths.projectSettings,
    tab: "nav.field-permissions",
    needs: "decide-what-roles-see",
    title: (project) => t("field-permissions.project-title", { project }),
  },
  layouts: {
    path: paths.projectLayouts,
    name: "layouts.nav",
    icon: iconName.panel,
    parent: paths.projectSettings,
    tab: "layouts.nav",
    needs: "manage-issue-types",
    title: (project) => t("layouts.project-title", { project }),
  },
  issueTypes: {
    path: paths.projectIssueTypes,
    name: "nav.issue-types",
    icon: iconName["issue-types"],
    parent: paths.projectSettings,
    tab: "nav.issue-types",
    needs: "manage-issue-types",
    title: (project) => t("issue-types.project-title", { project }),
  },
  labels: {
    path: paths.projectLabels,
    name: "nav.labels",
    icon: iconName.labels,
    parent: paths.projectSettings,
    tab: "nav.labels",
    needs: "manage-labels",
    title: (project) => t("labels.project-title", { project }),
  },
  workflows: {
    path: paths.projectWorkflows,
    name: "workflows.nav",
    icon: iconName.status,
    parent: paths.projectSettings,
    tab: "workflows.nav",
    needs: "manage-workflows",
    title: (project) => t("workflows.project-title", { project }),
  },
  people: {
    path: paths.projectPeople,
    name: "nav.people-visibility",
    icon: iconName["people-visibility"],
    parent: paths.projectSettings,
    tab: "nav.people-visibility",
    needs: "decide-what-roles-see",
    title: (project) => t("people-visibility.project-title", { project }),
  },
  check: {
    path: paths.projectCheckAccess,
    name: "nav.check-access",
    icon: iconName["check-access"],
    parent: paths.projectSettings,
    tab: "nav.check-access",
    needs: "check-access",
    title: (project) => t("check-access.project-title", { project }),
  },
} as const satisfies Readonly<Record<string, ProjectPage>>;

/** The pages of a project that stand under it in the sidebar (UX §3.1), in the order they are drawn. */
export const menuPages: readonly ProjectPage[] = [
  projectPages.overview,
  projectPages.issues,
  projectPages.releases,
  projectPages.documents,
  projectPages.settings,
];

/** The tabs of the settings of a project, in the order they are drawn. */
export const settingsTabs: readonly ProjectPage[] = [
  projectPages.settings,
  projectPages.roles,
  projectPages.members,
  projectPages.fields,
  projectPages.layouts,
  projectPages.issueTypes,
  projectPages.labels,
  projectPages.workflows,
  projectPages.people,
  projectPages.check,
];

/** The address of a page of a project, with the short name filled in. */
export function projectPageAddress(page: ProjectPage, shortName: string): string {
  return addressInProject(page.path, shortName);
}

/** The step of the top bar that names the documents of a project, above an open document and the trash: the one place it is made. */
export function documentsStep(shortName: string): {
  readonly label: string;
  readonly href: string;
} {
  return {
    label: t(projectPages.documents.name),
    href: projectPageAddress(projectPages.documents, shortName),
  };
}

/** What a person holds in a project that decides which of its pages open. */
export interface HeldInProject {
  readonly permissions: readonly PermissionKey[];
  readonly may_move: Schema<"ProjectDetailBody">["may_move"];
}

/** Whether the person may change the name and short name of the project. */
export function mayChangeProject(held: HeldInProject): boolean {
  return held.permissions.includes("change-project-settings");
}

/** Whether the person may move the project somewhere. */
export function mayMoveProject(held: HeldInProject): boolean {
  return held.may_move !== "nowhere";
}

/**
 * Whether what a person holds in a project opens a page of it. The settings open for a person who
 * may change the project or move it; every other page by the one permission it names.
 */
export function mayOpenProjectPage(page: ProjectPage, held: HeldInProject): boolean {
  if (page === projectPages.settings) {
    return mayChangeProject(held) || mayMoveProject(held);
  }
  return mayOpenByPermissions(page, held.permissions);
}

/**
 * Whether the permissions a person holds in a project open a page of it, where the project may be moved to is
 * not known (the menu of the sidebar): the settings by *Change project settings*, every other page by the one
 * permission it names.
 */
export function mayOpenByPermissions(
  page: ProjectPage,
  permissions: readonly PermissionKey[],
): boolean {
  if (page === projectPages.settings) {
    return permissions.includes("change-project-settings");
  }
  return page.needs === null || permissions.includes(page.needs);
}
