import { dataOf, pageSizeMax, type Schema } from "@bugaboo/api-client";

import layout from "../../../tools/dev/sample.json" with { type: "json" };
import { pageReads } from "../../app/e2e/support/perf-reads.ts";
import { timed } from "../../app/e2e/support/perf.ts";
import { fieldList, pageSize } from "../../app/src/shared/paged.ts";
import { type Context, type Scenario } from "./scenarios.ts";

// The scenarios of the documents of the biggest project on the large dataset (DOC-01 to DOC-05,
// PERF-01): its fullest folder, the page that names its first issues, the versions of its page with
// many versions, the issue page of its first issue with the documents that name it, and the search of
// its documents. They are registered in the list of `scenarios.ts` with the other scenarios of the
// biggest project. Their data is made by the large dataset itself (`large.documents` of
// `tools/dev/sample.json`); each scenario asks what its screen asks, and fails when the data is not
// there instead of timing an empty answer.

const RUNS = 200;

const plan = layout.large.documents;

type Entry = Schema<"DocumentEntryItem">;
type Hit = Schema<"DocumentHitItem">;

/** The fields of a hit that the search screen shows (`use-document-search.ts`). */
const HIT_FIELDS = fieldList<Hit>(["id", "name", "kind", "found_in", "piece", "path", "project"]);

/** The address of an entry, which every list gives unless its fields leave it out. */
function idOf(entry: Entry): string {
  if (entry.id === undefined || entry.id === null) {
    throw new Error(`The entry ${entry.name ?? ""} came without its address.`);
  }
  return entry.id;
}

/** A page of the entries of a place of the project: the top, or a folder. */
async function entriesOf(
  context: Context,
  folder?: string,
  cursor?: string,
): Promise<Schema<"Page_DocumentEntryItem">> {
  return dataOf(
    await context.session.client.GET("/api/v1/projects/{project}/documents", {
      params: {
        path: { project: context.big },
        query: {
          ...(folder === undefined ? {} : { folder }),
          ...(cursor === undefined ? {} : { cursor }),
          limit: pageSizeMax,
        },
      },
    }),
  );
}

/** How many entries a folder holds, read a page at a time. */
async function countIn(
  context: Context,
  folder: string,
  cursor?: string,
  counted = 0,
): Promise<number> {
  const page = await entriesOf(context, folder, cursor);
  const total = counted + page.items.length;
  const next = page.next_cursor ?? undefined;
  return next === undefined ? total : countIn(context, folder, next, total);
}

/** What the scenarios look for in the biggest project, found once. */
interface Found {
  readonly fullest: string;
  readonly chips: string;
  readonly versions: string;
  readonly firstIssue: string;
}

let found: Promise<Found> | undefined;

/** A folder and how many entries it holds. */
interface Counted {
  readonly id: string;
  readonly count: number;
}

/** Nothing counted yet. */
const NONE: Counted = { id: "", count: 0 };

/** The fullest of `folders` and `best`, with how many entries it holds. */
async function fullestOf(
  context: Context,
  folders: readonly Entry[],
  best: Counted,
): Promise<Counted> {
  const [first, ...rest] = folders;
  if (first === undefined) {
    return best;
  }
  const id = idOf(first);
  const count = await countIn(context, id);
  return fullestOf(context, rest, count > best.count ? { id, count } : best);
}

/** The page of the top of the biggest project with this name. */
function pageNamed(top: readonly Entry[], name: string, context: Context): string {
  const page = top.find((entry) => entry.kind === "page" && entry.name === name);
  if (page === undefined) {
    throw new Error(
      `The project ${context.big} has no page ${name} at its top: add the documents to the dataset.`,
    );
  }
  return idOf(page);
}

/** Finds the fullest folder, the two pages and the first issue of the biggest project. */
async function find(context: Context): Promise<Found> {
  const top = (await entriesOf(context)).items;
  const fullest = await fullestOf(
    context,
    top.filter((entry) => entry.kind === "folder"),
    NONE,
  );
  if (fullest.count <= pageSizeMax) {
    throw new Error(
      `The fullest folder of ${context.big} holds ${String(fullest.count)} entries, not more than a page: add the documents to the dataset.`,
    );
  }
  const chips = pageNamed(top, plan.chipsPage, context);
  const page = dataOf(
    await context.session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: context.big, document: chips } },
    }),
  ).page;
  const firstIssue = page?.issues[0]?.readable_id;
  if (firstIssue === undefined) {
    throw new Error(`The page ${plan.chipsPage} of ${context.big} names no issue.`);
  }
  return {
    fullest: fullest.id,
    chips,
    versions: pageNamed(top, plan.versionsPage, context),
    firstIssue,
  };
}

/** What the scenarios look for, found by the first that asks. */
function foundIn(context: Context): Promise<Found> {
  found ??= find(context);
  return found;
}

/** Fails the run when a screen shows fewer than `least` of what it lists. */
function enoughShown(what: string, shown: number, least: number): void {
  if (shown < least) {
    throw new Error(
      `The ${what} shows ${String(shown)}, fewer than ${String(least)}: add the documents to the dataset.`,
    );
  }
}

/** The fullest folder of the biggest project, its first page as the folder screen asks it. */
async function folderPage(context: Context): Promise<number> {
  const { fullest } = await foundIn(context);
  const asked = await timed(() =>
    context.session.client.GET("/api/v1/projects/{project}/documents", {
      params: { path: { project: context.big }, query: { folder: fullest } },
    }),
  );
  const answer = asked.value;
  enoughShown("fullest folder", dataOf(answer).items.length, pageSize.usual);
  return asked.ms;
}

/** The page that names the first issues of the biggest project, each a chip with its line. */
async function chipsPage(context: Context): Promise<number> {
  const { chips } = await foundIn(context);
  const asked = await timed(() =>
    context.session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: context.big, document: chips } },
    }),
  );
  const answer = asked.value;
  enoughShown(`page ${plan.chipsPage}`, dataOf(answer).page?.issues.length ?? 0, plan.chipIssues);
  return asked.ms;
}

/** The page with many versions: the page and the first page of its versions, as its screen asks. */
async function versionsPage(context: Context): Promise<number> {
  const { versions } = await foundIn(context);
  const path = { project: context.big, document: versions };
  const asked = await timed(() =>
    Promise.all([
      context.session.client.GET("/api/v1/projects/{project}/documents/{document}", {
        params: { path },
      }),
      context.session.client.GET("/api/v1/projects/{project}/documents/{document}/versions", {
        params: { path, query: { limit: pageSize.short } },
      }),
    ]),
  );
  const [page, list] = asked.value;
  enoughShown(`page ${plan.versionsPage}`, dataOf(page).version, plan.versions);
  enoughShown(`versions of ${plan.versionsPage}`, dataOf(list).items.length, pageSize.short);
  return asked.ms;
}

/** The issue page of the first issue of the biggest project with the documents that name it. */
async function issueWithDocuments(context: Context): Promise<number> {
  const { firstIssue } = await foundIn(context);
  const reads = pageReads(context.session, firstIssue);
  const asked = await timed(() =>
    Promise.all([
      context.session.client.GET("/api/v1/issues/{issue}/documents", {
        params: { path: { issue: firstIssue } },
      }),
      ...reads.map(([, ask]) => ask()),
    ]),
  );
  const [documents] = asked.value;
  enoughShown(`documents of ${firstIssue}`, dataOf(documents).items.length, pageSize.usual);
  return asked.ms;
}

/** The search of the documents of the biggest project for a word in many of them. */
async function searchDocuments(context: Context): Promise<number> {
  const asked = await timed(() =>
    context.session.client.GET("/api/v1/search/documents", {
      params: { query: { q: plan.searchWord, fields: HIT_FIELDS, project: context.big } },
    }),
  );
  const answer = asked.value;
  enoughShown(`search for ${plan.searchWord}`, dataOf(answer).items.length, pageSize.short);
  return asked.ms;
}

export const documentScenarios: readonly Scenario[] = [
  {
    name: "document-folder-of-a-big-project",
    budget: "page",
    runs: RUNS,
    once: folderPage,
  },
  {
    name: "document-page-with-forty-chips",
    budget: "page",
    runs: RUNS,
    once: chipsPage,
  },
  {
    name: "document-versions",
    budget: "page",
    runs: RUNS,
    once: versionsPage,
  },
  {
    name: "issue-page-with-documents",
    budget: "page",
    runs: RUNS,
    once: issueWithDocuments,
  },
  {
    name: "document-search-biggest-project",
    budget: "search",
    runs: RUNS,
    once: searchDocuments,
  },
];
