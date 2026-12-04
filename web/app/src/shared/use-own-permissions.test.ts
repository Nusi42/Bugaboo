import { projectsAskedMax } from "@bugaboo/api-client";
import { describe, expect, it } from "vitest";

import { groupsOf } from "./use-own-permissions.ts";

describe("the projects of one read of the person's permissions (PLAN-06)", () => {
  it("plan_06_asks_in_groups_of_at_most_what_the_server_takes", () => {
    const ids = Array.from({ length: projectsAskedMax * 2 + 1 }, (_, at) => `p${String(at)}`);
    const groups = groupsOf(ids);
    expect(groups.map((group) => group.length)).toEqual([projectsAskedMax, projectsAskedMax, 1]);
    expect(groups.flat()).toEqual(ids);
    expect(groupsOf([])).toEqual([]);
  });
});
