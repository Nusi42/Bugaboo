import { describe, expect, it } from "vitest";

import { t } from "@bugaboo/messages";

import { announcement, noteOf } from "./quick-search-announce.ts";
import { wayOf } from "./quick-search-sources.ts";
import type { QuickFound } from "./use-quick-results.ts";

/** What quick search found: so many results in one group, and whether it is still waiting or a source failed. */
function found(count: number, rest: Partial<QuickFound> = {}): QuickFound {
  const results = Array.from({ length: count }, (_, index) => ({
    id: String(index),
    title: `Result ${String(index)}`,
    path: "/",
  }));
  return {
    groups: count === 0 ? [] : [{ id: "g", heading: "G", results }],
    failed: false,
    waiting: false,
    quiet: true,
    ...rest,
  };
}

describe("cfg_08 what a screen reader says about the results", () => {
  it("says how many results there are", () => {
    expect(announcement(found(1))).toEqual(["1 result"]);
    expect(announcement(found(3))).toEqual(["3 results"]);
  });

  it("says Nothing found, in the words of the list, when there are none", () => {
    expect(announcement(found(0))).toEqual([t("search.nothing")]);
  });

  it("says that some results could not be loaded", () => {
    expect(announcement(found(2, { failed: true }))).toEqual([
      "2 results",
      "Some results could not be loaded.",
    ]);
  });

  it("says nothing while the server has yet to answer", () => {
    expect(announcement(found(0, { waiting: true }))).toEqual([]);
  });
});

describe("cfg_08 the line that teaches over the results", () => {
  const onlyWays: QuickFound = {
    groups: [
      {
        id: "issues",
        heading: "Issues",
        results: [{ id: "all", title: "Search all issues", path: "/search", way: wayOf.on }],
      },
    ],
    failed: false,
    waiting: false,
    quiet: true,
  };

  it("says what Quick search finds before anything is typed", () => {
    expect(noteOf(found(2), " ")).toBe(t("search.hint"));
  });

  it("says where it looked when only the ways on are left, and nothing when something was found", () => {
    expect(noteOf(onlyWays, "zzqxw")).toBe(t("search.nothing"));
    expect(announcement(onlyWays)).toEqual([t("search.nothing")]);
    expect(noteOf(found(2), "login")).toBeUndefined();
    expect(noteOf({ ...onlyWays, waiting: true }, "zzqxw")).toBeUndefined();
  });
});
