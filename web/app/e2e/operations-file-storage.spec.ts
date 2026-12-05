import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareLook } from "./support/list-look.ts";

// *Organization settings › System › File storage* (ATT-06, ADR-0052 decision 10): the page says
// which file storage holds the files and names the command that moves them; *Check now* writes,
// reads and deletes a small file in it and says that it works, or that it does not. The server of
// the tests keeps its files on this computer; the answer of a store that fails is the server's own
// answer with `works` false.

test.use({ preparation: { run: prepareLook } });

test("att_06 the page names the file storage and checks it", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.fileStorage);
  await expect(
    page.getByText(t("file-storage.held-in", { store: t("file-storage.this-computer") })),
  ).toBeVisible();
  await expect(page.getByText(t("file-storage.move-command", { store: "s3" }))).toBeVisible();
  await page.getByRole("button", { name: t("file-storage.check-now") }).click();
  await expect(page.getByText(t("file-storage.works"))).toBeVisible();
});

test("att_06 check now says when the file storage does not work", async ({ page }) => {
  await signIn(page, ada);
  await page.route("**/api/v1/admin/file-storage/check-now", (route) =>
    route.fulfill({ json: { works: false } }),
  );
  await page.goto(paths.fileStorage);
  await page.getByRole("button", { name: t("file-storage.check-now") }).click();
  await expect(page.getByText(t("file-storage.fails"))).toBeVisible();
});
