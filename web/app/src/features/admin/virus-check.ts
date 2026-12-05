import type { Schema } from "@bugaboo/api-client";
import { t, type MessageKey } from "@bugaboo/messages";

import { api } from "../../shared/api.ts";
import { formatDateTime } from "../../shared/format.ts";

/** The virus check of the organization, as its page reads it. */
export type VirusCheck = Schema<"VirusCheckBody">;
/** The files that wait for their virus check. */
export type WaitingFiles = Schema<"WaitingFilesBody">;
type CheckProblem = Schema<"VirusCheckProblem">;

/** Why the scanner gives no answer that counts, in words. */
const problemWords: Readonly<Record<CheckProblem, MessageKey>> = {
  "no-answer": "virus-check.problem.no-answer",
  "too-late": "virus-check.problem.too-late",
  "strange-answer": "virus-check.problem.strange-answer",
  "too-big": "virus-check.problem.too-big",
};

/** Why the scanner gives no answer that counts. */
export function problemText(problem: CheckProblem): string {
  return t(problemWords[problem]);
}

/**
 * What the page and the status page say about the files that wait: how many, and since when and why
 * the scanner gives no answer that counts, when it does not. `null` when no file waits.
 */
export function waitingWords(waiting: WaitingFiles): string | null {
  if (waiting.count === 0) {
    return null;
  }
  const { problem, failing_since: since } = waiting;
  const why =
    problem === undefined || problem === null || since === undefined || since === null
      ? t("virus-check.waiting-plain")
      : t("virus-check.waiting-why", { when: formatDateTime(since), why: problemText(problem) });
  return t("virus-check.waiting", { count: waiting.count, why });
}

/** The virus check of the organization. */
export function useVirusCheck() {
  return api.query.useQuery("get", "/api/v1/admin/virus-check");
}
