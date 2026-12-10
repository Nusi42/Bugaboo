import { iconName, partOf, part } from "@bugaboo/ui";

import { projectAddress } from "../../shared/paths.ts";
import { usePinIsOpen } from "../pins/index.ts";
import { NavLink } from "../shell/index.ts";
import { isOpen } from "./tree-state.ts";
import { linesOf, useProjectList } from "./use-projects.ts";

/** The sidebar narrowed to icons: the projects at the top, each with its name in a tooltip. */
export function NarrowProjects({
  pathname,
  onNavigate,
}: {
  readonly pathname: string;
  readonly onNavigate?: (() => void) | undefined;
}) {
  const list = useProjectList({});
  // A pinned page that is open is marked as its pin, so the project is not marked beside it.
  const pinOpen = usePinIsOpen(pathname);
  const projects = linesOf(list.data?.pages);
  return (
    <ul {...partOf(part.list, { variants: ["tight"] })}>
      {projects.map((project) => (
        <li key={project.id}>
          <NavLink
            href={projectAddress(project.shortName)}
            icon={iconName.projects}
            label={project.name}
            narrow
            current={isOpen(project, pathname) && !pinOpen}
            {...(onNavigate === undefined ? {} : { onNavigate })}
          />
        </li>
      ))}
    </ul>
  );
}
