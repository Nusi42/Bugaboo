import type { Schema } from "@bugaboo/api-client";
import { t, type MessageKey } from "@bugaboo/messages";

import { api } from "../../../shared/api.ts";

/** The address of the MCP server and whether AI apps may sign in, as the page shows them. */
export type Connection = Schema<"AiAppConnectionBody">;

/** The read of what a person needs to connect an AI app. */
export function connectionOptions() {
  return api.query.queryOptions("get", "/api/v1/oauth/connection");
}

/** Where the certificate the server created itself is: for administrators only, *not found* without one. */
export function ownCertificateOptions() {
  return api.query.queryOptions("get", "/api/v1/admin/certificate");
}

/** The address that downloads the certificate the server created itself (administrators only). */
export const ownCertificateFile = "/api/v1/admin/certificate/file";

/** The apps the page has a tab for, in the order of the tabs. */
export const appTabs = ["claude-code", "claude-desktop", "other"] as const;
export type AppTab = (typeof appTabs)[number];

/** The name of each tab. */
export const appTabName: Readonly<Record<AppTab, MessageKey>> = {
  "claude-code": "connect-ai-app.claude-code",
  "claude-desktop": "connect-ai-app.claude-desktop",
  other: "connect-ai-app.other",
};

/**
 * The name Bugaboo has in the settings of an app: the same in the command of Claude Code and in the settings of Claude
 * Desktop, so the user docs and the page say one thing.
 */
const SERVER_NAME = "bugaboo";

/** The command that adds Bugaboo to Claude Code (verified against the documentation of Claude Code, 2026-12-04). */
export function claudeCodeCommand(address: string): string {
  return t("connect-ai-app.claude-code.command", { address });
}

/**
 * The settings of Claude Desktop for a server on the person's own network: Claude Desktop starts the bridge `mcp-remote`
 * with `npx`, which reaches Bugaboo over HTTP and signs in through the browser (verified against the documentation of
 * Claude Desktop and of `mcp-remote`, 2026-12-04).
 */
export function claudeDesktopSettings(address: string): string {
  const settings = {
    mcpServers: { [SERVER_NAME]: { command: "npx", args: ["-y", "mcp-remote", address] } },
  };
  return JSON.stringify(settings, null, 2);
}
