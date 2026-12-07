import { t } from "@bugaboo/messages";
import { part, partOf, useHoldWhileReading } from "@bugaboo/ui";

import { howCurrent, placeCurrent } from "../../shared/places.ts";
import {
  mayOpenProjectPage,
  menuPages,
  projectPageAddress,
  projectPages,
} from "../../shared/project-pages.ts";
import { useOwnProjectPermissions } from "../../shared/use-own-permissions.ts";
import { NavLink } from "../shell/index.ts";
import type { ProjectLine } from "./use-projects.ts";

/**
 * The pages of the project that is open, under it in the sidebar (UX §3.1, ADR-0051): its overview, issues, releases and
 * documents, and its settings, each only for the person who may open it. They come with the read of what the person
 * holds in the project, inside the hold of the sidebar, so nothing of the menu moves when they do.
 */
export function ProjectPages({
  project,
  pathname,
  onNavigate,
}: {
  readonly project: ProjectLine;
  readonly pathname: string;
  readonly onNavigate?: (() => void) | undefined;
}) {
  const held = useOwnProjectPermissions([project.id]);
  const permissions = held.get(project.id);
  useHoldWhileReading(permissions === undefined);
  if (permissions === undefined) {
    return null;
  }
  const open = menuPages.filter((page) =>
    mayOpenProjectPage(page, { permissions, may_move: "nowhere" }),
  );
  return (
    <ul {...partOf(part.list, { variants: ["tight", "inset"] })}>
      {open.map((page) => {
        const address = projectPageAddress(page, project.shortName);
        return (
          <li key={page.path}>
            <NavLink
              href={address}
              icon={page.icon}
              label={page === projectPages.overview ? t("projects.overview-link") : t(page.name)}
              current={howCurrent(address, pathname) === placeCurrent.page}
              {...(onNavigate === undefined ? {} : { onNavigate })}
            />
          </li>
        );
      })}
    </ul>
  );
}
