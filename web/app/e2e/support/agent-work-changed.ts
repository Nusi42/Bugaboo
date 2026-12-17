import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

import type { Page } from "@playwright/test";

import { databaseFile, stored } from "./runs.ts";
import type { Instance } from "./server.ts";

/** Counts the version of a piece of work up, as if somebody else answered it meanwhile. */
function changeWork(server: Instance, work: string): void {
  const database = new DatabaseSync(join(server.dataDir, databaseFile));
  try {
    database.exec("PRAGMA busy_timeout = 30000");
    database.prepare("UPDATE issue_work SET version = version + 1 WHERE id = ?").run(stored(work));
  } finally {
    database.close();
  }
}

/**
 * Changes the work once the first answer of the page is on its way to the server, which then
 * refuses it. A change made earlier would not do: while the page loads it may read the work again by
 * itself, and the answer would stand on the changed work. `readAgain` settles when the page has a
 * read of the work that started after the change.
 */
export async function changeWorkUnderTheAnswer(
  page: Page,
  server: Instance,
  work: string,
  issue: string,
): Promise<{ readonly readAgain: Promise<void> }> {
  const read = Promise.withResolvers<void>();
  await page.route(
    "**/api/v1/agent-work/*/answer",
    async (route) => {
      changeWork(server, work);
      const again = page.waitForRequest(`**/api/v1/issues/${issue}/agent-work`);
      await route.continue();
      const answer = await (await again).response();
      await answer?.finished();
      read.resolve();
    },
    { times: 1 },
  );
  return { readAgain: read.promise };
}
