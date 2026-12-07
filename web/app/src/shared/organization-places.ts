import { iconName } from "@bugaboo/ui/icons";

import { fieldPlaces } from "./field-places.ts";
import { labelPlaces } from "./label-places.ts";
import { workPlaces } from "./work-places.ts";
import { paths } from "./paths.ts";
import type { Place } from "./place.ts";
import { relationPlaces } from "./relation-places.ts";

/** The topics of *Organization settings*, and the screens reached from them. */
const organizationTopics: readonly Place[] = [
  {
    path: paths.people,
    name: "nav.people",
    icon: iconName.people,
    parent: paths.organizationSettings,
    anyOf: ["manage-people", "manage-invitations", "change-organization-settings"],
    group: "nav.group.people",
    listed: true,
  },
  {
    // A person's page is reached from the list of people.
    path: paths.person,
    name: "nav.people",
    icon: iconName.people,
    parent: paths.people,
    anyOf: ["manage-people"],
    listed: false,
  },
  {
    // The work times of a person are reached from their page, by a holder of the permission.
    path: paths.personWorkTimes,
    name: "nav.work-times",
    icon: iconName.clock,
    parent: paths.person,
    anyOf: ["enter-work-times-for-others"],
    listed: false,
  },
  {
    path: paths.groups,
    name: "nav.groups",
    icon: iconName.groups,
    parent: paths.organizationSettings,
    anyOf: ["manage-groups"],
    group: "nav.group.people",
    listed: true,
  },
  {
    // A group's page is reached from the list of groups, like the page of a person or a role.
    path: paths.group,
    name: "nav.groups",
    icon: iconName.groups,
    parent: paths.groups,
    anyOf: ["manage-groups"],
    listed: false,
  },
  {
    path: paths.roles,
    name: "nav.roles",
    icon: iconName.roles,
    parent: paths.organizationSettings,
    anyOf: ["manage-roles", "decide-roles"],
    group: "nav.group.people",
    listed: true,
  },
  {
    // A role's page is reached from the list of roles.
    path: paths.role,
    name: "nav.roles",
    icon: iconName.roles,
    parent: paths.roles,
    anyOf: ["manage-roles"],
    listed: false,
  },
  {
    path: paths.signInRules,
    name: "nav.sign-in-rules",
    icon: iconName.security,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.people",
    listed: true,
  },
  {
    path: paths.fieldPermissions,
    name: "nav.field-permissions",
    icon: iconName["field-permissions"],
    parent: paths.organizationSettings,
    anyOf: ["decide-what-roles-see"],
    group: "nav.group.people",
    listed: true,
  },
  {
    path: paths.peopleVisibility,
    name: "nav.people-visibility",
    icon: iconName["people-visibility"],
    parent: paths.organizationSettings,
    anyOf: ["decide-what-roles-see"],
    group: "nav.group.people",
    listed: true,
  },
  {
    path: paths.checkAccess,
    name: "nav.check-access",
    icon: iconName["check-access"],
    parent: paths.organizationSettings,
    anyOf: ["check-access"],
    group: "nav.group.people",
    listed: true,
  },
  {
    path: paths.themes,
    name: "nav.themes",
    icon: iconName.palette,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.look-org",
    listed: true,
  },
  {
    // The theme editor of a theme for everyone is reached from the list of themes.
    path: paths.theme,
    name: "nav.themes",
    icon: iconName.palette,
    parent: paths.themes,
    anyOf: ["change-organization-settings"],
    listed: false,
  },
  {
    path: paths.projects,
    name: "nav.projects",
    icon: iconName.projects,
    parent: paths.organizationSettings,
    anyOf: ["create-projects"],
    group: "nav.group.work",
    listed: true,
  },
  {
    path: paths.issueTypes,
    name: "nav.issue-types",
    icon: iconName["issue-types"],
    parent: paths.organizationSettings,
    anyOf: ["manage-issue-types"],
    group: "nav.group.work",
    listed: true,
  },
  ...fieldPlaces,
  ...relationPlaces,
  ...labelPlaces,
  ...workPlaces,
  {
    path: paths.mailServer,
    name: "nav.mail-server",
    icon: iconName.mail,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.connections",
    listed: true,
  },
  {
    // *AI apps*: whether AI apps may sign in and the web addresses they may come back to (AI-22).
    path: paths.aiApps,
    name: "nav.ai-apps",
    icon: iconName["connected-apps"],
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.connections",
    listed: true,
  },
  {
    path: paths.ai,
    name: "nav.ai",
    icon: iconName.assistant,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.connections",
    listed: true,
  },
  {
    path: paths.organizationAgents,
    name: "nav.organization-agents",
    icon: iconName.agent,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.connections",
    listed: true,
  },
  {
    // *Ready-made pages* (DOC-06, ADR-0051, decision 9): the pages a new page of the documents starts from.
    path: paths.readyMadePages,
    name: "nav.ready-made-pages",
    icon: iconName.page,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.work",
    listed: true,
  },
  {
    path: paths.readyMadePage,
    name: "nav.ready-made-pages",
    icon: iconName.page,
    parent: paths.readyMadePages,
    listed: false,
  },
  {
    // *Keep and delete rules* (PRIV-05, ADR-0045): the periods, what a change would delete, and *Delete them*.
    path: paths.keepRules,
    name: "nav.keep-rules",
    icon: iconName.lock,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.privacy",
    listed: true,
  },
  {
    // *Data exports* (PRIV-03, ADR-0044, decision 4): who made which file of whose data, and why.
    path: paths.dataExports,
    name: "nav.data-exports",
    icon: iconName.list,
    parent: paths.organizationSettings,
    anyOf: ["download-someones-data"],
    group: "nav.group.privacy",
    listed: true,
  },
  {
    path: paths.organizationSecurity,
    name: "nav.organization-security",
    icon: iconName.security,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.system",
    listed: true,
  },
  {
    // *Virus check* (ATT-05, ADR-0052): the address of the ClamAV scanner and the files that wait.
    path: paths.virusCheck,
    name: "nav.virus-check",
    icon: iconName.check,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.system",
    listed: true,
  },
  {
    // *File storage* (ATT-06, ADR-0052): which store holds the files, and *Check now*.
    path: paths.fileStorage,
    name: "nav.file-storage",
    icon: iconName["file-storage"],
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.system",
    listed: true,
  },
  {
    path: paths.backups,
    name: "nav.backups",
    icon: iconName.backups,
    parent: paths.organizationSettings,
    anyOf: ["change-organization-settings"],
    group: "nav.group.system",
    listed: true,
  },
  {
    path: paths.status,
    name: "nav.status",
    icon: iconName.status,
    parent: paths.organizationSettings,
    anyOf: ["see-status"],
    group: "nav.group.system",
    listed: true,
  },
];

/**
 * *Organization settings* opens for a person who may open at least one of its topics, so it asks
 * for the permissions of its topics and no others (one rule, not a second list to keep in step).
 */
const organizationSettings: Place = {
  path: paths.organizationSettings,
  area: "settings",
  page: "settings",
  name: "nav.organization-settings",
  icon: iconName.organization,
  parent: paths.home,
  anyOf: [
    ...new Set(
      organizationTopics
        .filter((topic) => topic.parent === paths.organizationSettings)
        .flatMap((topic) => topic.anyOf ?? []),
    ),
  ],
  listed: true,
};

/** *Organization settings* and its topics. */
export const organizationPlaces: readonly Place[] = [organizationSettings, ...organizationTopics];
