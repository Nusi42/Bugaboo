import { dataOf, type ErrorCode, type Schema } from "@bugaboo/api-client";
import type { ChipAnswers, ChipFacts, ChipReader } from "@bugaboo/editor";

import { api } from "../../../shared/api.ts";
import { codeOf } from "../../../shared/errors.ts";

/** The answers that mean the reader does not see the issue: it stays plain text, as one that does not exist. */
const unseen: ReadonlySet<ErrorCode | undefined> = new Set<ErrorCode>([
  "resource.not-found",
  "access.forbidden",
]);

/** What a chip shows of an issue the reader sees, or nothing where they do not see its status. */
function factsOfIssue(issue: Pick<Schema<"IssueRef">, "status" | "title">): ChipFacts | null {
  const status = issue.status;
  return status === undefined || status === null
    ? null
    : { group: status.status_group, status: status.name, title: issue.title ?? "" };
}

/** What a chip shows of one issue, asked of the server for the reader. */
async function factsOf(id: string): Promise<ChipFacts | null> {
  try {
    const { issue } = dataOf(
      await api.client.GET("/api/v1/issues/{issue}", { params: { path: { issue: id } } }),
    );
    return factsOfIssue(issue);
  } catch (error) {
    if (unseen.has(codeOf(error))) {
      return null;
    }
    throw error;
  }
}

/**
 * Asks the server, for the reader, about the issue IDs typed into a page (DOC-04): each chip shows the status and title
 * of an issue the reader sees, and stays plain text for one they do not. A page that is read comes with its chips;
 * this is for the IDs typed while editing, which come a few at a time.
 */
export const readChips: ChipReader = async (ids) =>
  Object.fromEntries(await Promise.all(ids.map(async (id) => [id, await factsOf(id)] as const)));

/** The chips a page came with, as the editor takes them, so it draws them at once (UX §6.4). */
export function knownChips(issues: readonly Schema<"IssueRef">[]): ChipAnswers {
  return Object.fromEntries(issues.map((issue) => [issue.readable_id, factsOfIssue(issue)]));
}
