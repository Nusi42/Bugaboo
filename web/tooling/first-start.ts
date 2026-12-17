import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { shareFirstStart } from "../app/e2e/support/first-start.ts";
import { remove, startServer } from "../app/e2e/support/server.ts";
import { readPorts } from "./ports.ts";

/** The file, in the data folder of the first start, that keeps what the program said when it was late. */
const FIRST_START_LOG = "first-start.log";

/**
 * Starts the program once on an empty data folder before the browser tests and keeps what it made:
 * the server of every file of tests starts on a copy of it (architecture §11, *The servers of the
 * browser tests*). It is made anew for every run, so it is always from the program that is tested.
 * Returns what deletes it after the run.
 */
export default async function startOnce(): Promise<() => Promise<void>> {
  const folder = mkdtempSync(join(tmpdir(), "bugaboo-e2e-first-start-"));
  // No worker runs yet, so the port of the first one is free.
  const server = await startServer(
    readPorts().e2eWorkersFrom,
    "first-start",
    {},
    false,
    folder,
  ).catch((error: unknown) => {
    // Told apart from a late server of a file of tests: no test ran, and what the program said
    // stays in the data folder it left.
    const log = join(folder, FIRST_START_LOG);
    writeFileSync(log, error instanceof Error ? error.message : String(error));
    throw new Error(
      `The first start for the browser tests, on an empty data folder before any test, did not ` +
        `get ready, so no test ran. What the program said is in ${log}.`,
      { cause: error },
    );
  });
  await server.stop();
  shareFirstStart(folder);
  return () => remove(folder);
}
