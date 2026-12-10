import { t } from "@bugaboo/messages";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo } from "react";

import { withProjectShortName } from "../../shared/project-address.ts";
import {
  documentsStep,
  projectPageAddress,
  projectPages,
  type ProjectPage,
} from "../../shared/project-pages.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import type { TrailStep } from "../shell/index.ts";
import { useProjectTrail } from "./project-trail.ts";
import { settingsStartAddress, useSettingsMenu } from "./use-settings-menu.ts";
import { useProject } from "./use-projects.ts";

/**
 * The trail steps of a page of a project, after the project itself: the tab of a page of the settings, below *Project
 * settings*; the documents by the words of their heading, so the bar of a phone says what a computer says, and their trash below
 * them.
 */
function stepsOf(
  page: ProjectPage,
  shortName: string,
  name: string,
  { hasMenu, onMenu }: { readonly hasMenu: boolean; readonly onMenu: boolean },
): readonly TrailStep[] | undefined {
  if (page === projectPages.documents) {
    return [{ label: page.title(name), href: projectPageAddress(page, shortName) }];
  }
  if (page === projectPages.documentsTrash) {
    return [
      documentsStep(shortName),
      { label: t(page.name), href: projectPageAddress(page, shortName) },
    ];
  }
  if (page.tab === null) {
    return undefined;
  }
  const settings = {
    label: t(projectPages.settings.name),
    // On a phone *Project settings* is the menu, a screen of its own, where there is a menu.
    href: settingsStartAddress(shortName, hasMenu),
  };
  const section = { label: t(page.tab), href: projectPageAddress(page, shortName) };
  // On a phone every section, the first too, is a step of its own below the menu, so the bar names it.
  if (page === projectPages.settings) {
    return hasMenu && !onMenu ? [settings, section] : [settings];
  }
  return [settings, section];
}

/**
 * What every page of a project does: asks for the project by the address, names the tab and the
 * trail of *where you are*, and replaces an address that names an old short name by the current
 * one (the old address keeps working, M2-Q4).
 */
export function useProjectPage(address: string, page: ProjectPage) {
  const project = useProject(address);
  const navigate = useNavigate();
  const location = useLocation();
  const where = `${location.pathname}${location.searchStr}${location.hash === "" ? "" : `#${location.hash}`}`;
  const found = project.data;
  // What stands in for a project that is still loading names no address to go to.
  const current = project.isPlaceholderData ? undefined : found?.project.short_name;
  const name = found?.project.name ?? "";
  usePageTitle(page.title(name));
  const { hasMenu, onMenu } = useSettingsMenu(found);
  const last = useMemo(
    () => stepsOf(page, current ?? address, name, { hasMenu, onMenu }),
    [page, current, address, name, hasMenu, onMenu],
  );
  useProjectTrail(found, last);
  useEffect(() => {
    if (current !== undefined && current !== address) {
      // The rest of the address stays: a document, a tab and the search part are still the ones asked for.
      void navigate({ href: withProjectShortName(where, current), replace: true });
    }
  }, [current, address, where, navigate]);
  return project;
}
