import { createServer } from "node:net";
import { describe, expect, it } from "vitest";

import { listenOnFreePort } from "./listening.ts";

describe("a server on a free port", () => {
  it("gives the port and leaves no listener for errors behind", async () => {
    const server = createServer();
    const port = await listenOnFreePort(server);
    expect(server.address()).toMatchObject({ port });
    expect(server.listenerCount("error")).toBe(0);
    server.close();
  });
});
