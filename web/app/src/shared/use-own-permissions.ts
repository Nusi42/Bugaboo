import { useQuery } from "@tanstack/react-query";

import { api } from "./api.ts";
import type { PermissionKey } from "./permissions.ts";

/** What the person may do in one project, by the project's ID. */
export type HeldByProject = ReadonlyMap<string, readonly PermissionKey[]>;

/** What separates the IDs of the projects in the address of the read. */
const projectsSeparator = ",";

/**
 * What the person who is signed in may do in each of these projects that they see (PLAN-06): one
 * read for every screen that spans projects, such as the board of a saved search, asked again only
 * when another project comes into view. A project they do not see is not in the answer.
 */
export function useOwnProjectPermissions(projects: readonly string[]): HeldByProject {
  const ids = [...new Set(projects)].toSorted();
  const read = useQuery({
    ...api.query.queryOptions("get", "/api/v1/me/project-permissions", {
      params: { query: { projects: ids.join(projectsSeparator) } },
    }),
    enabled: ids.length > 0,
  });
  const held = new Map<string, readonly PermissionKey[]>();
  for (const { project, permissions } of read.data?.projects ?? []) {
    held.set(project, permissions);
  }
  return held;
}
