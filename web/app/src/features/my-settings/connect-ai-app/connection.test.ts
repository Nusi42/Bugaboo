import { t } from "@bugaboo/messages";
import { describe, expect, it } from "vitest";

import { claudeCodeCommand, claudeDesktopSettings } from "./connection.ts";

const address = "https://bugaboo.example.test/mcp";

describe("what to type in an AI app (AI-20)", () => {
  it("ai_22 the command of Claude Code names the address of the server", () => {
    expect(claudeCodeCommand(address)).toBe(t("connect-ai-app.claude-code.command", { address }));
    expect(claudeCodeCommand(address)).toContain(address);
  });

  it("ai_22 the settings of Claude Desktop start mcp-remote with the address", () => {
    expect(JSON.parse(claudeDesktopSettings(address))).toEqual({
      mcpServers: { bugaboo: { command: "npx", args: ["-y", "mcp-remote", address] } },
    });
  });
});
