import { settingKeys } from "@bugaboo/api-client";
import { defaultAppearance, type Appearance } from "@bugaboo/ui";
import { describe, expect, it } from "vitest";

import { lookToCarry } from "./carry-look.ts";

/** What the theme bar leaves in the appearance of a device that nobody has signed in on. */
const chosen = (theme: Appearance["theme"]): Appearance => ({ ...defaultAppearance, theme });

describe("thm_02 the theme chosen before the first sign-in is the theme of the new account", () => {
  it("carries nothing when the bar was never touched", () => {
    expect(lookToCarry(defaultAppearance)).toEqual([]);
  });

  it("carries a dark theme as the dark theme with Always dark", () => {
    expect(lookToCarry(chosen("midnight"))).toEqual([
      { key: settingKeys.appearanceMode, value: "dark" },
      { key: settingKeys.appearanceDarkTheme, value: "midnight" },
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
});
