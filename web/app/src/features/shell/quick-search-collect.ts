import {
  wayOf,
  type QuickResult,
  type QuickSearchAsker,
  type QuickSearchSource,
} from "./quick-search-sources.ts";

/** The results of one source under its heading. */
export interface ResultGroup {
  /** The ID of the source; with the ID of a result it names the result among all of them. */
  readonly id: string;
  readonly heading: string;
  readonly results: readonly QuickResult[];
  /** The server has yet to answer for the words now typed: these rows are of older words. */
  readonly busy?: boolean;
  /** The empty window offers this group (the source's `offeredEmpty`). */
  readonly offeredEmpty?: boolean;
  /** What this group holds are places to start on (the source's `startsOn`). */
  readonly startsOn?: boolean;
}

/**
 * What the server found for older words while it is asked again: every group keeps its place and is
 * marked busy, so its rows cannot be chosen; once the answer is in, nothing is marked.
 */
export function markStale(found: Collected, waiting: boolean): Collected {
  return waiting
    ? { ...found, groups: found.groups.map((group) => ({ ...group, busy: true })) }
    : found;
}

/** The names of the results that cannot be chosen: the rows of a group that is still busy. */
export function busyKeys(groups: readonly ResultGroup[]): readonly string[] {
  return groups
    .filter((group) => group.busy === true)
    .flatMap((group) => group.results.map((result) => resultKey(group, result)));
}

/** What the sources found, and whether one of them could not answer. */
export interface Collected {
  readonly groups: readonly ResultGroup[];
  /** At least one source failed; the others are shown all the same. */
  readonly failed: boolean;
}

/** The name of a result among the results of every source: two sources may use the same ID. */
export function resultKey(group: ResultGroup, result: QuickResult): string {
  return `${group.id}:${result.id}`;
}

/** The result with this name among the results of every group, if there is one. */
export function resultByKey(
  groups: readonly ResultGroup[],
  key: string | number,
): QuickResult | undefined {
  for (const group of groups) {
    for (const result of group.results) {
      if (resultKey(group, result) === key) {
        return result;
      }
    }
  }
  return undefined;
}

/**
 * How long a source may take before it counts as failed. The server gives up on a search after 2
 * seconds (M5-Q10, `search.too-slow`); four times that also covers the first load of the search
 * language module, and a request that has not been answered after it has lost its connection. The
 * list must not stay busy for good because of it.
 */
export const sourceTimeoutMs = 8000;

/** What a source says when it took longer than [`sourceTimeoutMs`]. */
class TookTooLong extends Error {}

/** The answer of a source, or a failure when it takes longer than [`sourceTimeoutMs`]. */
async function withinTime(
  ask: () => readonly QuickResult[] | Promise<readonly QuickResult[]>,
): Promise<readonly QuickResult[]> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      reject(new TookTooLong());
    }, sourceTimeoutMs);
  });
  try {
    return await Promise.race([Promise.resolve(ask()), late]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Asks every source. A source that fails (or answers with something that is not a list) leaves its
 * own results out and nothing else: one broken source must not take quick search down.
 */
export async function collectResults(
  sources: readonly QuickSearchSource[],
  query: string,
  asker: QuickSearchAsker,
): Promise<Collected> {
  const answers = await Promise.allSettled(
    sources.map(async (source): Promise<ResultGroup> => ({
      id: source.id,
      heading: source.heading,
      results: await withinTime(() => source.search(query, asker)),
      ...(source.offeredEmpty === true ? { offeredEmpty: true } : {}),
      ...(source.startsOn === true ? { startsOn: true } : {}),
    })),
  );
  const groups: ResultGroup[] = [];
  let failed = false;
  for (const answer of answers) {
    if (answer.status === "fulfilled" && answer.value.results.length > 0) {
      groups.push(answer.value);
    } else if (answer.status === "rejected") {
      failed = true;
    }
  }
  return { groups, failed };
}

/**
 * The results of several rounds of asking as one list, in the order of the sources, except that a
 * source that asks to come first for this text (issues, for a text that looks like an issue ID)
 * does. A source that answered in none of the rounds has no group.
 */
export function arrange(
  sources: readonly QuickSearchSource[],
  query: string,
  ...rounds: readonly Collected[]
): Collected {
  const rank = (id: string): number => {
    const index = sources.findIndex((source) => source.id === id);
    return sources[index]?.firstFor?.(query) === true ? index - sources.length : index;
  };
  const groups = rounds.flatMap((round) => round.groups);
  return {
    groups: groups.toSorted((a, b) => rank(a.id) - rank(b.id)),
    failed: rounds.some((round) => round.failed),
  };
}

/** How many things a group found: its ways on are not counted. */
export function countOf(group: ResultGroup): number {
  return group.results.filter((result) => result.way === undefined).length;
}

/** Whether nothing at all was found, only ways on. */
export function nothingFound(groups: readonly ResultGroup[]): boolean {
  return groups.every((group) => countOf(group) === 0);
}

/**
 * What is shown of what the sources found: the ways instead (*Create issue …*) only when nothing at
 * all was found, and a group left with nothing to show goes.
 */
export function shownOf(found: Collected): Collected {
  const none = nothingFound(found.groups);
  const groups = found.groups.flatMap((group): ResultGroup[] => {
    const results = group.results.filter((result) => none || result.way !== wayOf.instead);
    return results.length > 0 ? [{ ...group, results }] : [];
  });
  return { ...found, groups };
}

/** The groups the window shows for these words: before a word is typed, only the ones it offers then (UX §6.2). */
export function groupsFor(groups: readonly ResultGroup[], query: string): readonly ResultGroup[] {
  return query.trim() === "" ? groups.filter((group) => group.offeredEmpty === true) : groups;
}
