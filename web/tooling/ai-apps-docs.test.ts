import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { claudeCodeCommand, claudeDesktopSettings } from "../app/src/shared/ai-app-texts.ts";
import { repoRoot } from "./ports.ts";

// The user docs on AI apps show the command of Claude Code and the settings of Claude Desktop for their example
// address. The page *Connect an AI app* builds the same texts in code (one source); this test keeps the docs to them.

/** The example address the user docs use. */
const EXAMPLE = "https://your-bugaboo.example/mcp";

describe("ai_22 the user docs on AI apps show what the page builds", () => {
  const docs = readFileSync(join(repoRoot, "userDocs", "ai", "ai-apps.md"), "utf8");

  it("has the command of Claude Code for the example address", () => {
    expect(docs).toContain(claudeCodeCommand(EXAMPLE));
  });

  it("has the settings of Claude Desktop for the example address", () => {
    expect(docs).toContain(claudeDesktopSettings(EXAMPLE));
  });
});
