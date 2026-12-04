import { projectsAskedMax } from "@bugaboo/api-client";
import { useQueries } from "@tanstack/react-query";

import { api } from "./api.ts";
import type { PermissionKey } from "./permissions.ts";

/** What the person may do in one project, by the project's ID. */
export type HeldByProject = ReadonlyMap<string, readonly PermissionKey[]>;

/** What separates the IDs of the projects in the address of the read. */
const projectsSeparator = ",";

/** The IDs in groups of at most as many as one read asks about, in order. */
export function groupsOf(ids: readonly string[]): readonly (readonly string[])[] {
  return Array.from({ length: Math.ceil(ids.length / projectsAskedMax) }, (_, at) =>
    ids.slice(at * projectsAskedMax, (at + 1) * projectsAskedMax),
  );
}

/**
 * What the person who is signed in may do in each of these projects that they see (PLAN-06): one
 * read for every screen that spans projects, such as the board of a saved search, asked again only
 * when another project comes into view, in groups of at most as many as the server takes. A project
 * they do not see is not in the answer.
 */
export function useOwnProjectPermissions(projects: readonly string[]): HeldByProject {
  const ids = [...new Set(projects)].toSorted();
  const reads = useQueries({
    queries: groupsOf(ids).map((group) =>
      api.query.queryOptions("get", "/api/v1/me/project-permissions", {
        params: { query: { projects: group.join(projectsSeparator) } },
      }),
    ),
  });
  const held = new Map<string, readonly PermissionKey[]>();
  for (const read of reads) {
    for (const { project, permissions } of read.data?.projects ?? []) {
      held.set(project, permissions);
    }
  }
  return held;
}
