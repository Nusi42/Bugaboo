import { globSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { chromiumStart, switchesOfPlaywright, withoutFeature } from "./chromium.ts";
import { repoRoot } from "./ports.ts";

describe("the start of Chromium", () => {
  it("leaves out one more feature and keeps every one that Playwright leaves out", () => {
    const features = chromiumStart.args
      .filter((each) => each.startsWith("--disable-features="))
      .flatMap((each) => each.replace("--disable-features=", "").split(","));
    expect(features.at(-1)).toBe("TcpPortRandomizationWin");
    // Some of those of Playwright, which would be lost with a switch of our own.
    expect(features).toEqual(
      expect.arrayContaining(["HttpsUpgrades", "PaintHolding", "Translate"]),
    );
  });

  it("adds the feature to the list that is there", () => {
    const switches = ["--no-first-run", "--disable-features=One,Two"];
    expect(withoutFeature(switches, "Three")).toBe("--disable-features=One,Two,Three");
  });

  it("stops when Playwright has no such list any more, or two of them", () => {
    expect(() => withoutFeature(["--no-first-run"], "One")).toThrow("with 0 switches");
    const two = ["--disable-features=One", "--disable-features=Two"];
    expect(() => withoutFeature(two, "Three")).toThrow("with 2 switches");
  });

  it("is kept by every browser test that adds a switch of its own", () => {
    const starts: string[] = [];
    for (const file of globSync("web/app/e2e/**/*.ts", { cwd: repoRoot })) {
      const text = readFileSync(resolve(repoRoot, file), "utf8");
      for (const [start] of text.matchAll(/launchOptions:.*/gu)) {
        starts.push(start);
      }
    }
    expect(starts).not.toHaveLength(0);
    for (const start of starts) {
      expect(start).toContain("...chromiumStart");
    }
  });
});

describe("the way to the switches of Playwright", () => {
  it("is missed with words that say where to look", async () => {
    await expect(switchesOfPlaywright({})).rejects.toThrow("find the new way");
  });

  it("gives the same words and the cause when it fails", async () => {
    const cause = new TypeError("the options are of another shape");
    const toImpl = () => {
      throw cause;
    };
    const type = { _connection: { toImpl } };
    const asked = switchesOfPlaywright(type);
    await expect(asked).rejects.toThrow("find the new way");
    await expect(asked).rejects.toHaveProperty("cause", cause);
  });
});
