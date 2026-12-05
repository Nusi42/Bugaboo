import { t } from "@bugaboo/messages";
import type { Route } from "@playwright/test";

import { issueAddress, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { filesBlock, pasteFile, rowOf, screenshot } from "./support/files.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { prepareLook } from "./support/list-look.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The virus check (ATT-05) in the four themes, on a computer and a phone: the page of the setting
// with files that wait, and the Files block of an issue with a file that waits and one that is held
// back. The server of the tests has no scanner, so its answers are those of a server whose check is
// on. Taken only when `BB_SCREENSHOT_DIR` names the folder they go to.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");
test.use({ preparation: { run: prepareLook } });

const MILESTONE = "M11/virus-check";

/** The page of the setting while three files wait on a scanner that does not answer. */
const PAGE = {
  address: "clamav.example.com:3310",
  waiting: { count: 3, problem: "no-answer", failing_since: "2027-01-15T08:00:00Z" },
  version: 2,
} as const;

/** The state of a file by its name in the list: the first waits, the second is held back. */
const STATES: Readonly<Record<string, object>> = {
  "budget.png": { check: "waiting", given: false, preview: "pending", preview_url: null },
  "invoice.png": { check: "held-back", given: false, preview: "without", preview_url: null },
};

async function answerStates(route: Route): Promise<void> {
  const answer = await route.fetch();
  const body: unknown = await answer.json();
  const list = body !== null && typeof body === "object" && "items" in body ? body.items : [];
  const items = Array.isArray(list)
    ? list.map((item: unknown) => {
        const name = item !== null && typeof item === "object" && "name" in item ? item.name : "";
        return Object.assign({}, item, STATES[String(name)] ?? {});
      })
    : list;
  await route.fulfill({ response: answer, json: Object.assign({}, body, { items }) });
}

test("the virus check: its page and the states of files", async ({ page }) => {
  await signIn(page, ada);
  await page.route("**/api/v1/admin/virus-check", (route) => route.fulfill({ json: PAGE }));
  await page.goto(paths.virusCheck);
  await expect(page.getByText(t("virus-check.problem.no-answer"), { exact: false })).toBeVisible();
  await inFourThemes(page, "virus-check", MILESTONE);
  await page.route("**/api/v1/issues/*/files*", answerStates);
  await page.goto(issueAddress("WEB-2"));
  await expect(filesBlock(page)).toBeVisible();
  await pasteFile(page, screenshot("budget.png"));
  await pasteFile(page, screenshot("invoice.png", 200, 120));
  await expect(rowOf(page, "invoice.png").getByText(t("files.held-back"))).toBeVisible();
  await rowOf(page, "budget.png").scrollIntoViewIfNeeded();
  await inFourThemes(page, "files-check", MILESTONE);
});
