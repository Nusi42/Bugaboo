import { describe, expect, it, vi } from "vitest";

import {
  arrange,
  busyKeys,
  countOf,
  markStale,
  collectResults,
  nothingFound,
  resultByKey,
  resultKey,
  shownOf,
  sourceTimeoutMs,
} from "./quick-search-collect.ts";
import { doNothing } from "../../shared/do-nothing.ts";
import { askerFor } from "../../shared/quick-search-testing.ts";
import { wayOf, type QuickSearchSource } from "./quick-search-sources.ts";

const asker = askerFor();

/** A source that answers with these titles, as a list or after a moment. */
function source(id: string, titles: readonly string[]): QuickSearchSource {
  return {
    id,
    heading: id,
    search: () => titles.map((title) => ({ id: title, title, path: `/${id}/${title}` })),
  };
}

/** A source that is broken: it throws, or its promise is refused. */
const throwing: QuickSearchSource = {
  id: "throwing",
  heading: "Throwing",
  search: () => {
    throw new Error("broken");
  },
};
const refusing: QuickSearchSource = {
  id: "refusing",
  heading: "Refusing",
  search: () => Promise.reject(new Error("refused")),
};

describe("cfg_08 quick search with sources that may fail", () => {
  it("shows what the working sources found when another one fails, and says so quietly", async () => {
    const found = await collectResults(
      [source("pages", ["Home"]), throwing, refusing, source("projects", ["Web"])],
      "w",
      asker,
    );
    expect(found.groups.map((group) => group.id)).toEqual(["pages", "projects"]);
    expect(found.failed).toBe(true);
  });

  it("does not say anything when every source works, and leaves out an empty one", async () => {
    const found = await collectResults([source("pages", ["Home"]), source("empty", [])], "", asker);
    expect(found.groups.map((group) => group.id)).toEqual(["pages"]);
    expect(found.failed).toBe(false);
  });

  it("names a result by its source, so two sources may use the same ID", async () => {
    const found = await collectResults(
      [source("pages", ["Web"]), source("projects", ["Web"])],
      "",
      asker,
    );
    const keys = found.groups.flatMap((group) => group.results.map((one) => resultKey(group, one)));
    expect(keys).toEqual(["pages:Web", "projects:Web"]);
  });
});

describe("cfg_08 the order of the groups", () => {
  const pages = source("pages", ["Home"]);
  const projects = source("projects", ["Web"]);
  const issues: QuickSearchSource = {
    ...source("issues", ["Login"]),
    firstFor: (query) => query.includes("-"),
  };
  const all = [pages, projects, issues];

  it("follows the order of the sources, whatever round a group came in", async () => {
    const near = await collectResults([pages], "log", asker);
    const far = await collectResults([issues, projects], "log", asker);
    expect(arrange(all, "log", near, far).groups.map((group) => group.id)).toEqual([
      "pages",
      "projects",
      "issues",
    ]);
  });

  it("puts issues first when the text looks like an ID", async () => {
    const near = await collectResults([pages], "web-1", asker);
    const far = await collectResults([projects, issues], "web-1", asker);
    expect(arrange(all, "web-1", near, far).groups.map((group) => group.id)).toEqual([
      "issues",
      "pages",
      "projects",
    ]);
  });

  it("says a source failed when it failed in any round", async () => {
    const near = await collectResults([throwing], "x", asker);
    const far = await collectResults([pages], "x", asker);
    expect(arrange(all, "x", near, far).failed).toBe(true);
  });

  it("finds a result by its name among all the groups", async () => {
    const found = await collectResults(all, "", asker);
    expect(resultByKey(found.groups, "projects:Web")?.title).toBe("Web");
    expect(resultByKey(found.groups, "projects:Nope")).toBeUndefined();
  });
});

describe("cfg_08 the rows of older words", () => {
  it("are marked busy while the server is asked again, and not once it has answered", async () => {
    const found = await collectResults([source("issues", ["Login"])], "log", asker);
    expect(markStale(found, true).groups.map((group) => group.busy)).toEqual([true]);
    expect(markStale(found, false)).toBe(found);
    expect(markStale({ groups: [], failed: false }, true).groups).toEqual([]);
  });

  it("cannot be chosen: the keys of a busy group are the ones to disable", async () => {
    const pages = await collectResults([source("pages", ["Home"])], "log", asker);
    const issues = await collectResults([source("issues", ["Login", "Logout"])], "log", asker);
    const waiting = issues.groups.map((group) => ({ ...group, busy: true }));
    expect(busyKeys([...pages.groups, ...waiting])).toEqual(["issues:Login", "issues:Logout"]);
    expect(busyKeys([...pages.groups, ...issues.groups])).toEqual([]);
  });
});

describe("cfg_08 a source that never answers", () => {
  it("is a failed source after a while, and the others are shown", async () => {
    vi.useFakeTimers();
    try {
      const never: QuickSearchSource = {
        id: "never",
        heading: "Never",
        search: () => new Promise<never>(doNothing),
      };
      let settled = false;
      const asking = collectResults([never, source("pages", ["Home"])], "x", asker).then(
        (answer) => {
          settled = true;
          return answer;
        },
      );
      // Not yet one millisecond before the bound, failed at the bound.
      await vi.advanceTimersByTimeAsync(sourceTimeoutMs - 1);
      expect(settled).toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      const found = await asking;
      expect(settled).toBe(true);
      expect(found.failed).toBe(true);
      expect(found.groups.map((group) => group.id)).toEqual(["pages"]);
    } finally {
      vi.useRealTimers();
    }
  });
});

/** A source whose results end with a way on (*Search all issues for*) and a way instead (*Create issue*). */
function withWays(titles: readonly string[]): QuickSearchSource {
  return {
    id: "issues",
    heading: "Issues",
    search: () => [
      ...titles.map((title) => ({ id: title, title, path: `/issues/${title}` })),
      { id: "all", title: "Search all issues", path: "/search", way: wayOf.on },
      { id: "create", title: "Create issue", path: "/new", way: wayOf.instead },
    ],
  };
}

describe("cfg_08 the ways on that end a group", () => {
  it("keeps the way on at the end of its group and leaves the way instead out when something was found", async () => {
    const found = shownOf(await collectResults([withWays(["Login"])], "log", asker));
    expect(found.groups[0]?.results.map((each) => each.id)).toEqual(["Login", "all"]);
    expect(found.groups.map((group) => countOf(group))).toEqual([1]);
    expect(nothingFound(found.groups)).toBe(false);
  });

  it("offers both ways when nothing else was found anywhere", async () => {
    const found = shownOf(
      await collectResults([withWays([]), source("pages", [])], "zzqxw", asker),
    );
    expect(found.groups.map((group) => group.results.map((each) => each.id))).toEqual([
      ["all", "create"],
    ]);
    expect(found.groups.map((group) => countOf(group))).toEqual([0]);
    expect(nothingFound(found.groups)).toBe(true);
  });

  it("leaves the way instead out when another source found something", async () => {
    const found = shownOf(
      await collectResults([withWays([]), source("pages", ["Login rules"])], "login", asker),
    );
    expect(found.groups.map((group) => group.results.map((each) => each.id))).toEqual([
      ["all"],
      ["Login rules"],
    ]);
  });
});
