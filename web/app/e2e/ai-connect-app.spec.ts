import { t } from "@bugaboo/messages";

import { claudeCodeCommand } from "../src/shared/ai-app-texts.ts";
import { paths } from "../src/shared/paths.ts";
import { ada, bob, signInThroughApi } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { turnAiAppsAndAgentsOn } from "./support/organization.ts";

// *My settings › Connect an AI app* (AI-20, AI-22, UX §4.13): quick search finds it by "MCP", it shows the address of
// the MCP server that the sign-in of apps names and the command for Claude Code, each with Copy; with AI apps off it
// says so, and only an administrator gets the way to the switch.

test.use({ preparation: { run: prepareWeb } });
test.describe.configure({ mode: "serial" });

/** The address of the MCP server, as the server tells apps in its metadata. */
async function addressOfMcp(page: import("@playwright/test").Page): Promise<string> {
  const answer = await page.request.get("/.well-known/oauth-protected-resource");
  return /"resource":"(?<address>[^"]+)"/u.exec(await answer.text())?.groups?.["address"] ?? "";
}

test("ai_22 quick search finds Connect an AI app by MCP, and it shows the address and the command", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.keyboard.press("Control+k");
  await page.getByRole("searchbox", { name: t("search.label"), exact: true }).fill("MCP");
  await page.getByRole("option", { name: t("nav.connect-ai-app") }).click();
  await expect(page).toHaveURL(new RegExp(`${paths.connectAiApp}$`, "u"));
  const address = await addressOfMcp(page);
  await expect(page.getByText(address, { exact: true })).toBeVisible();
  const command = claudeCodeCommand(address);
  await expect(page.getByText(command, { exact: true })).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page
    .getByRole("tabpanel", { name: t("connect-ai-app.claude-code") })
    .getByRole("button", { name: t("connect-ai-app.copy-command") })
    .click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(command);
});

test("ai_22 with AI apps off the page says so, and only an administrator gets the switch", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(paths.connectAiApp);
  await expect(page.getByText(t("connect-ai-app.off-admin"))).toBeVisible();
  await expect(page.getByRole("link", { name: t("connect-ai-app.switch-on") })).toBeVisible();
  await page.context().clearCookies();
  await signIn(page, bob);
  await page.goto(paths.connectAiApp);
  await expect(page.getByText(t("connect-ai-app.off"))).toBeVisible();
  await expect(page.getByRole("link", { name: t("connect-ai-app.switch-on") })).toHaveCount(0);
});

test("ai_22 with AI apps on the page has no notice", async ({ page, server }) => {
  await turnAiAppsAndAgentsOn(await signInThroughApi(server, ada));
  await signIn(page, bob);
  await page.goto(paths.connectAiApp);
  await expect(page.getByRole("heading", { name: t("connect-ai-app.address") })).toBeVisible();
  await expect(page.getByText(t("connect-ai-app.off"))).toHaveCount(0);
});

test("ai_22 the switch of AI apps has its own topic, and switched on it offers Connect an app now", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(paths.ai);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByRole("heading", { name: t("ai-setup.apps") })).toHaveCount(0);
  await page.goto(paths.aiApps);
  await expect(page.getByRole("heading", { name: t("ai-setup.apps") })).toBeVisible();
  await page.getByRole("link", { name: t("ai-setup.connect-now") }).click();
  await expect(page).toHaveURL(new RegExp(`${paths.connectAiApp}$`, "u"));
});
