import { once } from "node:events";
import { createServer, type Server } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";

import { afterEach, describe, expect, it } from "vitest";

import { askLive, LIVE_PATH, waitUntilReady, type Ask } from "../app/e2e/support/ready.ts";
import { closePool, exchange } from "../app/e2e/support/session-transport.ts";

const running: Server[] = [];
/** The origins whose pools of connections a test used. */
const pooled: string[] = [];

afterEach(() => {
  for (const origin of pooled.splice(0)) {
    closePool(origin);
  }
  for (const server of running.splice(0)) {
    server.close();
    server.closeAllConnections();
  }
});

/** A port nobody listens on right now. */
async function freePort(): Promise<number> {
  const probe = createServer();
  probe.listen(0, "127.0.0.1");
  await once(probe, "listening");
  const address = probe.address();
  probe.close();
  await once(probe, "close");
  if (address === null || typeof address === "string") {
    throw new Error("The probe has no port.");
  }
  return address.port;
}

/** A server that starts to answer `late` milliseconds from now; counts the connections it gets. */
async function answersLate(late: number): Promise<{ port: number; connections: () => number }> {
  const port = await freePort();
  let connections = 0;
  const server = createServer((_request, response) => {
    response.statusCode = 200;
    response.end("ok");
  });
  server.on("connection", () => {
    connections += 1;
  });
  running.push(server);
  void sleep(late).then(() => server.listen(port, "127.0.0.1"));
  return { port, connections: () => connections };
}

/** The pauses between the times, in milliseconds. */
function gapsOf(times: readonly number[]): number[] {
  return times.slice(1).map((time, at) => time - (times[at] ?? time));
}

/** The question `ask`, counted. */
function counted(ask: Ask): { ask: Ask; asked: () => number } {
  let asked = 0;
  return {
    ask: () => {
      asked += 1;
      return ask();
    },
    asked: () => asked,
  };
}

const alive = { exited: () => false, output: () => "" };

describe("test_01 the wait for a server does not storm it with connections (M4 WP-03)", () => {
  it("asks only a handful of times before a server that answers late, and connects once", async () => {
    const late = await answersLate(900);
    const question = counted(askLive(late.port, false));
    await waitUntilReady(question.ask, alive);
    // 50, 100, 200, 400 ms of pauses: about six questions in 900 ms, not nine (every 100 ms) or
    // eighteen (every 50 ms).
    expect(question.asked()).toBeLessThanOrEqual(7);
    expect(late.connections()).toBe(1);
  });

  it("keeps the connection of the answer for the requests of the tests after it", async () => {
    const late = await answersLate(300);
    await waitUntilReady(askLive(late.port, false), alive);
    // The sessions of the tests talk through the same pool, so the question leaves nothing behind
    // that is closed (a closed connection stays in TIME_WAIT for two minutes).
    const origin = `http://localhost:${String(late.port)}`;
    pooled.push(origin);
    const answer = await exchange(
      { url: `${origin}${LIVE_PATH}`, method: "GET", headers: {}, body: "" },
      origin,
    );
    expect(answer.status).toBe(200);
    expect(late.connections()).toBe(1);
  });

  it("makes longer pauses between questions up to a limit", async () => {
    const times: number[] = [];
    const never: Ask = () => {
      times.push(Date.now());
      return Promise.resolve("refused");
    };
    await expect(waitUntilReady(never, alive, 3500)).rejects.toThrow(/did not answer/u);
    expect(Math.max(...gapsOf(times))).toBeGreaterThanOrEqual(900);
    expect(times.length).toBeLessThanOrEqual(10);
  });
});

describe("what the wait for a server says when it gives up", () => {
  it("gives up with the error of the last question, and says when the program was silent", async () => {
    const port = await freePort();
    const waiting = waitUntilReady(askLive(port, false), alive, 200);
    await expect(waiting).rejects.toThrow(
      /last question: .*ECONNREFUSED.*\. The program said nothing yet\./u,
    );
  });

  it("gives up with what the program said when it ends while starting", async () => {
    const ended = { exited: () => true, output: () => "port busy" };
    await expect(waitUntilReady(() => Promise.resolve("refused"), ended)).rejects.toThrow(
      /port busy/u,
    );
  });
});
