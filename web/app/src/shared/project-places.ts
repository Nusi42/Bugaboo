import { projectPages, settingsTabs } from "./project-pages.ts";
import type { Place } from "./place.ts";

/** The pages of a project: they name themselves (`usePageTrail`), so they are here only to be known. */
export const projectPlaces: readonly Place[] = [
  {
    path: projectPages.overview.path,
    name: projectPages.overview.name,
    icon: projectPages.overview.icon,
    parent: projectPages.overview.parent,
    listed: false,
  },
  // The issues and the releases of a project are work pages (UX §3.1).
  ...[projectPages.issues, projectPages.releases].map(({ path, name, icon, parent }) => ({
    path,
    name,
    icon,
    parent,
    page: "work" as const,
    listed: false,
  })),
  // The settings of a project are in the area of settings, like those of the organization.
  ...settingsTabs.map(({ path, name, icon, parent }) => ({
    path,
    name,
    icon,
    parent,
    area: "settings" as const,
    page: "settings" as const,
    listed: false,
  })),
];
