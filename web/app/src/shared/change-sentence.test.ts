import { describe, expect, it } from "vitest";

import { t } from "@bugaboo/messages";

import { whoOf, wordedSideOf } from "./change-sentence.ts";
import { deviceRegion, setRegion } from "./region.ts";
import { factorText } from "./time-factor-text.ts";

const ada = { shown: "name", id: "p1", name: "Ada Brandt" } as const;
const role = { shown: "role", role: "Team member" } as const;

describe("who did it", () => {
  it("ai_23 names the app the person worked through", () => {
    expect(whoOf({ by: ada, app: "Claude Code" })).toBe("Ada Brandt via Claude Code");
    expect(whoOf({ by: ada })).toBe("Ada Brandt");
    expect(whoOf({ by: ada, app: null })).toBe("Ada Brandt");
  });

  it("auth_08 names an agent of the organization, which has no person", () => {
    expect(whoOf({ agent: { id: "a", name: "Importer" } })).toBe(
      "Importer, agent of the organization",
    );
  });

  it("ai_23 names an agent with its person, only for a reader who is told the person", () => {
    const fixer = { id: "a1", name: "Fixer" };
    expect(whoOf({ by: ada, agent: fixer })).toBe("Fixer, agent of Ada Brandt");
    // A reader who is not told the person is not told the agent either.
    expect(whoOf({ by: role, agent: fixer })).not.toContain("Fixer");
  });

  it("ai_23 says Bugaboo when nobody is named", () => {
    expect(whoOf({})).toBe("Bugaboo");
  });
});

describe("plan_14 a time factor in the history", () => {
  it("is written as a factor with the one writer of the row, never as its percent", () => {
    setRegion({ ...deviceRegion, numberFormat: "point" });
    expect(wordedSideOf({ shown: "time-factor", percent: 125 })).toEqual({
      shown: "plain",
      text: factorText(125),
    });
    expect(factorText(125)).toBe(t("issues.time-factor-value", { factor: "1.25" }));
  });
});
