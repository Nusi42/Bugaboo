import { createServer } from "node:http";

import { expect, test } from "./support/fixtures.ts";
import { listenOnFreePort } from "./support/listening.ts";
import { inOrder } from "./support/sequence.ts";

// On Windows Chromium takes the next free port for a connection, not a random one
// (`web/tooling/chromium.ts`, architecture §11).

const CONNECTIONS = 12;

/** What the test reads of a request: the port the browser asks from. */
interface Asked {
  readonly socket: { readonly remotePort?: number | undefined };
}

/** What the test answers with. */
interface Answerer {
  readonly writeHead: (status: number, headers: Readonly<Record<string, string>>) => unknown;
  readonly end: (text: string) => unknown;
}

/** How often a port is lower than the one before it. */
function falls(ports: readonly number[]): number {
  return ports.filter((each, at) => each < (ports[at - 1] ?? 0)).length;
}

test("test_06 the ports of the connections of the browser follow one another", async ({ page }) => {
  test.skip(process.platform !== "win32", "Only on Windows does Chromium choose the ports itself.");
  const ports: number[] = [];
  const server = createServer((request: Asked, response: Answerer) => {
    ports.push(Number(request.socket.remotePort));
    response.writeHead(200, { connection: "close", "content-type": "text/html" });
    response.end("<!doctype html><title>One connection</title>");
  });
  const port = await listenOnFreePort(server);
  await inOrder(
    Array.from({ length: CONNECTIONS }, (_, at) => async () => {
      await page.goto(`http://127.0.0.1:${String(port)}/${String(at)}`);
    }),
  );
  server.close();
  // Other programs take ports in between, so the ports rise and need not be neighbors; once they
  // may start again at the first port of the range.
  expect(ports.length).toBeGreaterThanOrEqual(CONNECTIONS);
  expect(falls(ports), `the ports were ${ports.join(" ")}`).toBeLessThanOrEqual(1);
});
