import { ApiError, type ErrorCode, type Problem } from "@bugaboo/api-client";
import type { Search } from "@bugaboo/wasm-search";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { askerFor } from "../../shared/quick-search-testing.ts";

/**
 * The search language is the module of Rust, whose tests start it (`web/tooling`); here the
 * printer only says what it was given, so this source is tested without the module.
 */
const print = vi.fn<(search: Search) => string>(() => 'title contains "login"');
/** The Issue IDs the mocked module knows how to read: it is the module that holds the rule (ADR-0021). */
const knownIds: Readonly<Record<string, string>> = {
  "WEB-12": "WEB-12",
  "web-12": "WEB-12",
  "WEB-404": "WEB-404",
  "web-1": "WEB-1",
};
vi.mock("@bugaboo/wasm-search", () => ({
  loadSearchLanguage: () =>
    Promise.resolve({
      print,
      openLastWord: (text: string) => text,
      issueIdOf: (words: string) => knownIds[words.trim()],
    }),
}));

const get = vi.fn<(path: string, options: unknown) => Promise<{ data?: unknown }>>();
vi.mock("../../shared/api.ts", () => ({
  api: { client: { GET: (path: string, options: unknown) => get(path, options) } },
}));

/** *Create issue …* opens the form of a new issue, which lives in the shell; here it is only called. */
const openNewIssue = vi.fn<(project?: string, title?: string) => void>();
vi.mock("./new-issue-state.ts", () => ({ openNewIssue }));

const { issuesSource } = await import("./quick-search.ts");

const asker = askerFor();

/** What the source found for the words, without the ways on that end its group (tested on their own below). */
async function foundFor(words: string) {
  return (await issuesSource.search(words, asker)).filter((result) => result.way === undefined);
}

/** What the server sends with a refusal that has this code. */
function refusal(code: ErrorCode, status: number): ApiError {
  const problem: Problem = {
    type: code,
    title: "x",
    status,
    code,
    message_key: "error.server.unavailable",
    params: {},
  };
  return new ApiError(status, problem);
}

const ISSUE = "/api/v1/issues/{issue}";
const SEARCH = "/api/v1/search/issues";

/**
 * The answers of the server by the route that was asked. An answer that is an error is what the
 * client does with a refusal: it throws, it does not return an empty answer.
 */
function answers(byRoute: Readonly<Record<string, unknown>>): void {
  get.mockImplementation((path) => {
    const answer = byRoute[path];
    return answer instanceof Error ? Promise.reject(answer) : Promise.resolve({ data: answer });
  });
}

beforeEach(() => {
  get.mockReset();
  print.mockClear();
});

describe("cfg_08 an ID opens the issue", () => {
  it("cfg_08_an_id_opens_the_issue: asks for the issue of the ID and goes to its page", async () => {
    answers({
      [ISSUE]: { issue: { readable_id: "WEB-12", title: "Login fails" } },
      [SEARCH]: { items: [] },
    });
    const found = await foundFor("WEB-12");
    expect(found).toEqual([
      { id: "WEB-12", title: "Login fails", issueId: "WEB-12", path: "/issues/WEB-12" },
    ]);
    expect(get).toHaveBeenCalledWith(ISSUE, { params: { path: { issue: "WEB-12" } } });
  });

  it("shows nothing for an ID of an issue that is hidden or missing: the two look the same", async () => {
    answers({ [ISSUE]: refusal("resource.not-found", 404), [SEARCH]: { items: [] } });
    expect(await foundFor("WEB-404")).toEqual([]);
  });

  it("keeps the issues of the words when the text is no ID the server knows (e-mail)", async () => {
    answers({
      [ISSUE]: refusal("resource.not-found", 404),
      [SEARCH]: { items: [{ readable_id: "WEB-3", title: "E-mail bounces" }] },
    });
    expect((await foundFor("e-mail")).map((one) => one.id)).toEqual(["WEB-3"]);
  });

  it("is a broken source when the server fails, not when it finds nothing", async () => {
    answers({ [ISSUE]: refusal("server.internal", 500), [SEARCH]: { items: [] } });
    await expect(issuesSource.search("web-1", asker)).rejects.toBeInstanceOf(ApiError);
  });

  it("does not repeat the issue of the ID among the issues of the words", async () => {
    const same = { readable_id: "WEB-12", title: "WEB-12 fix" };
    answers({ [ISSUE]: { issue: same }, [SEARCH]: { items: [same] } });
    expect(await foundFor("web-12")).toHaveLength(1);
  });

  it("comes first for a text the module reads as an ID, and not for words", async () => {
    answers({ [ISSUE]: { issue: { readable_id: "WEB-12", title: "x" } }, [SEARCH]: { items: [] } });
    // The module is loaded by the first search; the order of the groups asks it after that.
    await foundFor("web-12");
    expect(issuesSource.firstFor?.("web-12")).toBe(true);
    expect(issuesSource.firstFor?.("login page")).toBe(false);
  });
});

/** The fields the lean request asks for, so a row can look as one of the list. */
const WITH_LOOK = "id,readable_id,title,status,priority,issue_type,project";

/** The request for the words "login": the title only, the lean fields, ten at most. */
const ASKED = { params: { query: { q: 'title contains "login"', fields: WITH_LOOK, limit: 10 } } };

const FULL = {
  id: "i5",
  readable_id: "WEB-5",
  title: "Login slow",
  status: { id: "s1", name: "In review", status_group: "in-progress" },
  priority: "critical",
  issue_type: { id: "t1", name: "Bug", icon: "bug" },
};

describe("quick search shows an issue as a row of the list", () => {
  it("carries the group of the status and the priority that tint and edge the row", async () => {
    answers({ [SEARCH]: { items: [FULL] } });
    const [found] = await foundFor("login");
    expect(found?.issue).toMatchObject({ group: "in-progress", priority: "critical" });
    expect(found?.issue?.lead).toBeDefined();
    expect(found?.issue?.end).toBeDefined();
  });

  it("carries the same for the issue found by its ID", async () => {
    answers({ [ISSUE]: { issue: FULL }, [SEARCH]: { items: [] } });
    const [found] = await foundFor("WEB-12");
    expect(found?.issue).toMatchObject({ group: "in-progress", priority: "critical" });
  });

  it("is a plain line, still found, where the answer lacks the status", async () => {
    answers({ [SEARCH]: { items: [{ readable_id: "WEB-6", title: "No status" }] } });
    const [found] = await foundFor("login");
    expect(found?.id).toBe("WEB-6");
    expect(found?.issue).toBeUndefined();
  });
});

describe("cfg_08 words find issues by title", () => {
  it("cfg_08_words_find_issues_by_title: searches the title only, ten issues at most, and lists them", async () => {
    answers({
      [SEARCH]: {
        items: [
          { readable_id: "WEB-1", title: "Login fails" },
          { readable_id: "WEB-2" },
          { readable_id: "API-7", title: "Login slow" },
        ],
      },
    });
    const found = await foundFor("login");
    expect(found.map((one) => one.path)).toEqual(["/issues/WEB-1", "/issues/API-7"]);
    expect(get).toHaveBeenCalledOnce();
    expect(get).toHaveBeenCalledWith(SEARCH, ASKED);
    expect(print.mock.calls[0]?.[0]).toMatchObject({
      filter: {
        field: { word: "title" },
        test: { type: "contains", text: { text: "login" } },
      },
    });
  });

  it("finds nothing, and is not broken, for a text the checker of the language refuses", async () => {
    answers({ [SEARCH]: refusal("search.invalid", 400) });
    expect(await foundFor("many words")).toEqual([]);
  });

  it("is a broken source for any other refusal of the search, such as an unknown field", async () => {
    answers({ [SEARCH]: refusal("request.unknown-field", 400) });
    await expect(issuesSource.search("login", asker)).rejects.toBeInstanceOf(ApiError);
  });

  it("is a broken source when an ID is refused with a 400, which the ID route never does", async () => {
    answers({ [ISSUE]: refusal("request.unknown-field", 400), [SEARCH]: { items: [] } });
    await expect(issuesSource.search("web-1", asker)).rejects.toBeInstanceOf(ApiError);
  });

  it("asks nothing for an empty box", async () => {
    expect(await foundFor("  ")).toEqual([]);
    expect(get).not.toHaveBeenCalled();
  });
});

describe("cfg_08 the ways on at the end of the issues", () => {
  it("ends the group with Search all issues and offers Create issue, both with the words typed", async () => {
    get.mockResolvedValueOnce({ data: { items: [] } });
    const found = await issuesSource.search("  printer jam ", asker);
    expect(found.map((one) => [one.id, one.way, one.title])).toEqual([
      ["search-all", "on", "Search all issues for “printer jam”"],
      ["create-issue", "instead", "Create issue “printer jam”"],
    ]);
    // The Search page opens with the words box filled: its condition, as the language prints it.
    expect(found[0]?.path).toBe(
      `/search?${new URLSearchParams({ s: 'title contains "login"' }).toString()}`,
    );
    found[1]?.run?.();
    expect(openNewIssue).toHaveBeenCalledWith(undefined, "printer jam");
  });

  it("offers no way on before a word is typed", async () => {
    expect(await issuesSource.search("  ", asker)).toEqual([]);
  });
});
