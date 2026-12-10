import { t } from "@bugaboo/messages";
import { part, partOf, useHoldWhileReading } from "@bugaboo/ui";

import { howCurrent, placeCurrent } from "../../shared/places.ts";
import {
  mayOpenByPermissions,
  menuPages,
  projectPageAddress,
  projectPages,
  type ProjectPage,
} from "../../shared/project-pages.ts";
import { useOwnProjectPermissions } from "../../shared/use-own-permissions.ts";
import { usePinIsOpen } from "../pins/index.ts";
import { NavLink } from "../shell/index.ts";
import type { ProjectLine } from "./use-projects.ts";

/**
 * Whether the page of the project is the item marked in the sidebar. The overview is current at its own address only,
 * as Home is: every page of the project is under it. A pinned page that is open is marked as the pin, not as *Documents*.
 */
function isCurrent(
  page: ProjectPage,
  address: string,
  pathname: string,
  pinOpen: boolean,
): boolean {
  if (page === projectPages.overview) {
    return pathname === address;
  }
  return (
    howCurrent(address, pathname) === placeCurrent.page &&
    !(page === projectPages.documents && pinOpen)
  );
}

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
  const pinOpen = usePinIsOpen(pathname);
  useHoldWhileReading(permissions === undefined);
  if (permissions === undefined) {
    return null;
  }
  const open = menuPages.filter((page) => mayOpenByPermissions(page, permissions));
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
              current={isCurrent(page, address, pathname, pinOpen)}
              {...(onNavigate === undefined ? {} : { onNavigate })}
            />
          </li>
        );
      })}
    </ul>
  );
}
