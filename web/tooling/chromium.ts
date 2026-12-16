import { chromium } from "@playwright/test";

/**
 * How every Chromium of the tests is started (architecture §11, *Browser tests and the connections
 * of the computer*). A spec that needs a switch of its own adds it to `chromiumStart`, because
 * Playwright takes the `launchOptions` of a spec in place of those of the project.
 */

/** The switch that names the features Chromium is started without. Of two, only the last one counts. */
const WITHOUT_FEATURES = "--disable-features=";

/**
 * On Windows Chromium takes a random port for each connection it opens, also one that a closed
 * connection still holds; without this feature the system gives it the next free one.
 */
const RANDOM_PORTS = "TcpPortRandomizationWin";

/** What the method `name` of `thing` answers; nothing when there is no such method. */
function answerOf(thing: unknown, name: string, given: readonly unknown[]): unknown {
  if (typeof thing !== "object" || thing === null) {
    return undefined;
  }
  const method: unknown = Reflect.get(thing, name);
  return typeof method === "function" ? Reflect.apply(method, thing, given) : undefined;
}

/** What is said when the way to the switches of Playwright is gone. */
const NO_WAY_ANY_MORE =
  "This version of Playwright does not tell the switches it starts Chromium with: " +
  "find the new way in web/tooling/chromium.ts.";

/** What the part of Playwright that starts the browser `type` answers for its switches. */
async function askedOf(type: object): Promise<unknown> {
  const starter = answerOf(Reflect.get(type, "_connection"), "toImpl", [type]);
  return await answerOf(starter, "defaultArgs", [{ args: [] }, false, ""]);
}

/**
 * The switches that Playwright itself starts Chromium with. Playwright has no public way to ask for
 * them, so they are asked of the part of it that starts the browser: a copy of its list here would
 * be out of date after an update without anybody seeing it. When an update takes this way away, the
 * browser tests do not start and the error says so.
 */
export async function switchesOfPlaywright(type: object = chromium): Promise<readonly string[]> {
  const switches = await askedOf(type).catch((cause: unknown) => {
    throw new Error(NO_WAY_ANY_MORE, { cause });
  });
  if (!Array.isArray(switches)) {
    throw new TypeError(NO_WAY_ANY_MORE);
  }
  return switches.map(String);
}

/** The switch of Playwright that names features to leave out, with one more feature in it. */
export function withoutFeature(switches: readonly string[], feature: string): string {
  const [found, ...more] = switches.filter((each) => each.startsWith(WITHOUT_FEATURES));
  if (found === undefined || more.length > 0) {
    throw new Error(
      `Playwright starts Chromium with ${String(more.length + (found === undefined ? 0 : 1))} ` +
        `switches ${WITHOUT_FEATURES} and not with one: look at web/tooling/chromium.ts.`,
    );
  }
  return `${found},${feature}`;
}

/**
 * The start of Chromium in every project but the WebKit one.
 *
 * - The servers of the tests make their own certificate, which no browser trusts: told only per
 *   context to ignore that (`ignoreHTTPSErrors`), Chromium refuses the first connection of every
 *   context and opens a second one (measured: two connections a context, against one with the
 *   switch), and each refused one stays in TIME_WAIT on the server for two minutes. With the switch
 *   at the start of the browser it opens one.
 * - The ports of its connections are the next free ones of the system and not random ones.
 */
export const chromiumStart = {
  args: ["--ignore-certificate-errors", withoutFeature(await switchesOfPlaywright(), RANDOM_PORTS)],
};
