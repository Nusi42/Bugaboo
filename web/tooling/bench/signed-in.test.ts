import { describe, expect, it } from "vitest";

import { type ApiSession, openSession } from "../../app/e2e/support/api.ts";
import { SignedIn } from "./signed-in.ts";

/** The sessions the sign-ins of a test made, in order; none of them is asked anything. */
const made: ApiSession[] = [];

/** The number of a session among those made, from 1. */
function numberOf(session: ApiSession): number {
  return made.indexOf(session) + 1;
}

/** A person signed in again each time, counting the sign-ins. */
function counted(): { readonly person: SignedIn; readonly signIns: () => number } {
  made.length = 0;
  return {
    person: new SignedIn(() => {
      const session = openSession("https://localhost:1");
      made.push(session);
      return Promise.resolve(session);
    }),
    signIns: () => made.length,
  };
}

/** A read whose first session has ended: the sessions after it answer with their number. */
function endedFirst(session: ApiSession): Promise<number> {
  return numberOf(session) === 1
    ? Promise.reject(new Error("auth.not-signed-in"))
    : Promise.resolve(numberOf(session));
}

describe("perf_bench a person of the benchmarks stays signed in", () => {
  it("signs in once and reads with the same session", async () => {
    const { person, signIns } = counted();
    expect(await person.use((session) => Promise.resolve(numberOf(session)))).toBe(1);
    expect(await person.use((session) => Promise.resolve(numberOf(session)))).toBe(1);
    expect(signIns()).toBe(1);
  });

  it("signs in again when the session has ended and asks once more", async () => {
    const { person, signIns } = counted();
    await person.use(() => Promise.resolve(0));
    const read = await person.use(endedFirst);
    expect(read).toBe(2);
    expect(signIns()).toBe(2);
  });

  it("passes every other failure on", async () => {
    const { person, signIns } = counted();
    await expect(person.use(() => Promise.reject(new Error("search.too-slow")))).rejects.toThrow(
      "search.too-slow",
    );
    expect(signIns()).toBe(1);
  });
});
