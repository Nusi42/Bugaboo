import { t } from "@bugaboo/messages";
import type { Route } from "@playwright/test";

import { issueAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import {
  filesBlock,
  PREVIEW_WAIT_MS,
  pasteFile,
  previewOf,
  rowOf,
  screenshot,
} from "./support/files.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareLook } from "./support/list-look.ts";

// A file that waits for its virus check (ATT-05, ADR-0052, UX §4.4): the row says why it cannot be
// downloaded and shows no preview, and once the check finds it clean the preview and Download come
// without a reload. The server of the tests has no scanner, so the list of files answers as a
// server whose check is on would while the test holds the file back, and then as it is.

test.use({ preparation: { run: prepareLook } });

/** The members of a file that a server whose check is on answers while the file waits. */
const WAITING = { check: "waiting", given: false, preview: "pending", preview_url: null } as const;

/** Answers the list of files as if every file in it waited for its check, while `holds()`. */
async function answerWaiting(route: Route, holds: () => boolean): Promise<void> {
  const answer = await route.fetch();
  const body: unknown = await answer.json();
  const list = body !== null && typeof body === "object" && "items" in body ? body.items : [];
  const items =
    holds() && Array.isArray(list)
      ? list.map((item: unknown) => Object.assign({}, item, WAITING))
      : list;
  await route.fulfill({ response: answer, json: Object.assign({}, body, { items }) });
}

test("att_05 a file waits for its check and then shows its preview", async ({ page }) => {
  await signIn(page, ada);
  let held = true;
  await page.route("**/api/v1/issues/*/files*", (route) => answerWaiting(route, () => held));
  await page.goto(issueAddress("WEB-2"));
  await expect(filesBlock(page)).toBeVisible();
  await pasteFile(page, screenshot("checked.png"));
  const row = rowOf(page, "checked.png");
  const download = row.getByRole("button", {
    name: t("files.download-named", { name: "checked.png" }),
  });
  await expect(row.getByText(t("files.waiting-for-check"))).toBeVisible();
  await expect(download).toHaveCount(0);
  await expect(previewOf(page, "checked.png")).toHaveCount(0);
  // The check finds it clean: the list that is read again shows the preview and Download.
  held = false;
  await expect(previewOf(page, "checked.png")).toBeVisible({ timeout: PREVIEW_WAIT_MS });
  await expect(download).toBeVisible();
  await expect(row.getByText(t("files.waiting-for-check"))).toHaveCount(0);
});
