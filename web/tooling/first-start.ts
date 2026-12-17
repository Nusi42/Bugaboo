import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { shareFirstStart } from "../app/e2e/support/first-start.ts";
import { remove, startServer } from "../app/e2e/support/server.ts";
import { readPorts } from "./ports.ts";

/**
 * Starts the program once on an empty data folder before the browser tests and keeps what it made:
 * the server of every file of tests starts on a copy of it (architecture §11, *The servers of the
 * browser tests*). It is made anew for every run, so it is always from the program that is tested.
 * Returns what deletes it after the run.
 */
export default async function startOnce(): Promise<() => Promise<void>> {
  const folder = mkdtempSync(join(tmpdir(), "bugaboo-e2e-first-start-"));
  // No worker runs yet, so the port of the first one is free.
  const server = await startServer(readPorts().e2eWorkersFrom, "first-start", {}, false, folder);
  await server.stop();
  shareFirstStart(folder);
  return () => remove(folder);
}
