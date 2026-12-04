// What an AI app is given to copy, built once: the page *Connect an AI app* shows it, and the user docs show the same
// for their example address (web/tooling/ai-apps-docs.test.ts holds them together).

/**
 * The name Bugaboo has in the settings of an app: the same in the command of Claude Code and in the settings of Claude
 * Desktop, so the user docs and the page say one thing.
 */
export const SERVER_NAME = "bugaboo";

/**
 * The command that adds Bugaboo to Claude Code (verified against the documentation of Claude Code, 2026-12-04). A command,
 * not words: it is the same in every language, and the user docs show it for their example address (a test holds them
 * together).
 */
export function claudeCodeCommand(address: string): string {
  return ["claude", "mcp", "add", "--transport", "http", SERVER_NAME, address].join(" ");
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
