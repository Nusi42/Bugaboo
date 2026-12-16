import { type Server } from "node:net";

/** Lets the server of a test listen on a port of this computer that is free, and gives the port. */
export function listenOnFreePort(
  server: Readonly<Pick<Server, "address" | "listen" | "off" | "once">>,
): Promise<number> {
  return new Promise((done, failed) => {
    server.once("error", failed);
    server.listen(0, "127.0.0.1", () => {
      // An error from here on is not one of the start; a listener left here would swallow it.
      server.off("error", failed);
      const address = server.address();
      if (address === null || typeof address === "string") {
        failed(new Error("The server of the test has no port."));
      } else {
        done(address.port);
      }
    });
  });
}
