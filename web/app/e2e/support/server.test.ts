import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";

import { launch } from "./server.ts";

/** Starts a Node program given as text, the way the server is started. */
const program = (text: string) => launch(process.execPath, ["-e", text], {});

/** Waits until `met` holds. */
async function until(met: () => boolean): Promise<void> {
  if (!met()) {
    await sleep(20);
    await until(met);
  }
}

/** How long the program that holds the pipe lives, far longer than anybody may wait for it. */
const HOLDER_LIVES_MS = 12_000;

/** Starts a program that inherits the output and stays, says its process ID, and stays too. */
const WITH_A_HOLDER = `
  const { spawn } = require("node:child_process");
  const stay = "setTimeout(() => {}, ${String(HOLDER_LIVES_MS)})";
  const stdio = ["ignore", "inherit", "inherit"];
  const holder = spawn(process.execPath, ["-e", stay], { stdio, detached: true });
  console.log("holder " + holder.pid);
  setTimeout(() => {}, ${String(HOLDER_LIVES_MS)});
`;

/**
 * Ends once the program it started runs and has said so; that one says the last line a moment
 * after the end, through the pipe that is left behind.
 */
const WITH_A_LAST_WORD = `
  const { spawn } = require("node:child_process");
  const late = \`
    process.once("disconnect", () => setTimeout(() => console.log("the last line"), 300));
    process.send("running");
  \`;
  const stdio = ["ignore", "inherit", "inherit", "ipc"];
  const speaker = spawn(process.execPath, ["-e", late], { stdio, detached: true });
  speaker.once("message", () => process.exit());
`;

/** Starts a program that stays, ends it, says so, and has nothing left to do. */
const A_CALLER = `
  const { launch } = await import(${JSON.stringify(new URL("server.ts", import.meta.url).href)});
  const started = launch(process.execPath, ["-e", "setTimeout(() => {}, ${String(HOLDER_LIVES_MS)})"], {});
  await started.end();
  console.log("ended");
`;

/** How long a caller may stay after the end: far less than the five seconds before the end by force. */
const CALLER_STAYS_MS = 2000;

describe("the end of a started program", () => {
  it("comes in time when a program it started still holds its output", async () => {
    const started = program(WITH_A_HOLDER);
    await until(() => /holder \d+\n/u.test(started.output()));
    const holder = Number(/holder (\d+)/u.exec(started.output())?.[1]);
    const before = performance.now();
    try {
      await started.end();
      expect(performance.now() - before).toBeLessThan(HOLDER_LIVES_MS / 2);
      expect(started.exited()).toBe(true);
    } finally {
      process.kill(holder);
    }
  }, 30_000);

  it("leaves nothing out of what is said last", async () => {
    const started = program(WITH_A_LAST_WORD);
    await until(started.exited);
    await started.end();
    expect(started.output()).toContain("the last line");
  });

  it("does not hold the program that asked for it", async () => {
    const caller = program(A_CALLER);
    await until(() => /ended|Error/u.test(caller.output()));
    const ended = performance.now();
    await until(caller.exited);
    expect(performance.now() - ended).toBeLessThan(CALLER_STAYS_MS);
    expect(caller.output()).toBe("ended\n");
  }, 30_000);
});
