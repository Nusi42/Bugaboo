import { writeFileSync } from "node:fs";

import { type Instance } from "../../app/e2e/support/server.ts";

/** Writes what the server said to `file`; a file that cannot be written is only told about. */
function keepLog(server: Pick<Instance, "output">, file: string): void {
  try {
    writeFileSync(file, server.output());
  } catch (error) {
    process.stderr.write(`The log of the server was not kept: ${String(error)}\n`);
  }
}

/**
 * Stops the server and writes the end of what it said to `file`, also when it did not stop as it
 * should. A log that cannot be written never hides how the run or the stop went.
 */
export async function stopAndKeepLog(
  server: Pick<Instance, "output" | "stop">,
  file: string,
): Promise<void> {
  try {
    await server.stop();
  } finally {
    keepLog(server, file);
  }
}
