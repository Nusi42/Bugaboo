import { setTimeout as sleep } from "node:timers/promises";

import { exchange } from "./session-transport.ts";

/** How long a server gets to start before the test gives up. */
export const START_LIMIT_MS = 30_000;
/** The first pause between two questions; it doubles each time up to `LONGEST_PAUSE_MS`. */
export const FIRST_PAUSE_MS = 50;
export const LONGEST_PAUSE_MS = 1000;
/** The route of the server that answers when it can serve (M1 `/health/live`). */
export const LIVE_PATH = "/health/live";

/** What the wait needs to know about the program it waits for. */
export interface Waited {
  readonly exited: () => boolean;
  readonly output: () => string;
}

/** One question to the server: nothing when it answered that it is alive, else what came instead. */
export type Ask = () => Promise<string | undefined>;

/**
 * What an error says. A name with two addresses (`localhost`) fails with one error for each, and
 * the error around them says nothing itself.
 */
function wordsOf(error: unknown): string {
  if (error instanceof AggregateError) {
    return error.errors.map(wordsOf).join("; ");
  }
  if (error instanceof Error) {
    return error.cause === undefined ? error.message : wordsOf(error.cause);
  }
  return String(error);
}

/**
 * Asks the server over HTTPS whether it is alive, with the certificate it made itself. The question
 * goes through the pool of connections of the server (`session-transport.ts`), so the connection of
 * the answer is the one the sessions of the tests go on with: a question that is answered leaves
 * nothing closed behind (a closed connection stays in TIME_WAIT for two minutes, and every file of
 * tests starts a server), and one that is refused leaves nothing. `https: false` is for the unit
 * test, which has no certificate.
 */
export function askLive(port: number, https = true): Ask {
  const origin = `${https ? "https" : "http"}://localhost:${String(port)}`;
  return () =>
    exchange({ url: `${origin}${LIVE_PATH}`, method: "GET", headers: {}, body: "" }, origin).then(
      (answer) => (answer.status === 200 ? undefined : `status ${String(answer.status)}`),
      wordsOf,
    );
}

/**
 * Waits until the server answers, with a longer pause after each question that is not answered
 * (never a question every few milliseconds, which would use up the ports of the computer, WP-03 of
 * M4). Gives up when the program ends, or when it takes longer than `limitMs`; then it says what
 * came of the last question, so that a computer without free ports is told from a slow start.
 */
export async function waitUntilReady(
  ask: Ask,
  server: Waited,
  limitMs = START_LIMIT_MS,
): Promise<void> {
  const started = Date.now();
  const askAgain = async (pause: number, last: string): Promise<void> => {
    if (server.exited()) {
      throw new Error(`The server stopped while starting:\n${server.output()}`);
    }
    if (Date.now() - started > limitMs) {
      const said = server.output();
      throw new Error(
        `The server did not answer within ${String(limitMs)} ms. The last question: ${last}. ` +
          (said === "" ? "The program said nothing yet." : `The program said:\n${said}`),
      );
    }
    const instead = await ask();
    if (instead !== undefined) {
      await sleep(pause);
      await askAgain(Math.min(pause * 2, LONGEST_PAUSE_MS), instead);
    }
  };
  await askAgain(FIRST_PAUSE_MS, "there was none");
}
