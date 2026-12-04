import { settingKeys } from "@bugaboo/api-client";
import { describe, expect, it } from "vitest";

import { lookToCarry } from "./carry-look.ts";

/** What the theme bar keeps in the browser, as the pages before sign-in write it. */
const chosen = (theme: string): string => JSON.stringify({ theme });

describe("thm_02 the theme chosen before the first sign-in is the theme of the new account", () => {
  it("carries nothing when the bar was never touched", () => {
    expect(lookToCarry(null)).toEqual([]);
  });

  it("carries a dark theme as the dark theme with Always dark", () => {
    expect(lookToCarry(chosen("dusk"))).toEqual([
      { key: settingKeys.appearanceMode, value: "dark" },
      { key: settingKeys.appearanceDarkTheme, value: "dusk" },
    ]);
  });

  it("carries a light theme as the light theme with Always light", () => {
    expect(lookToCarry(chosen("paper"))).toEqual([
      { key: settingKeys.appearanceMode, value: "light" },
      { key: settingKeys.appearanceLightTheme, value: "paper" },
    ]);
  });

  it("keeps Match my device as it is: the new account starts with it", () => {
    expect(lookToCarry(chosen("device"))).toEqual([]);
  });

  it("carries nothing for a text that is not a look", () => {
    expect(lookToCarry("not json")).toEqual([]);
  });
});
