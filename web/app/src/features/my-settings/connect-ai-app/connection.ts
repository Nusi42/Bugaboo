import type { Schema } from "@bugaboo/api-client";
import type { MessageKey } from "@bugaboo/messages";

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

export {
  claudeCodeCommand,
  claudeDesktopSettings,
  SERVER_NAME,
} from "../../../shared/ai-app-texts.ts";
