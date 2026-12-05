import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { prepareLook } from "./support/list-look.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The file storage (ATT-06) in the four themes, on a computer and a phone: its page after *Check
// now*, once with the files on this computer and once in S3-compatible storage that does not work,
// and the line of the status page with files read back with other bytes. The server of the tests
// keeps its files on this computer, so the other states are its answers changed. Taken only when
// `BB_SCREENSHOT_DIR` names the folder they go to.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");
test.use({ preparation: { run: prepareLook } });

const MILESTONE = "M11/file-storage";

test("the file storage: its page and the status page", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.fileStorage);
  await page.getByRole("button", { name: t("file-storage.check-now") }).click();
  await expect(page.getByText(t("file-storage.works"))).toBeVisible();
  await inFourThemes(page, "file-storage", MILESTONE);

  await page.route("**/api/v1/admin/file-storage", (route) =>
    route.fulfill({ json: { store: "s3" } }),
  );
  await page.route("**/api/v1/admin/file-storage/check-now", (route) =>
    route.fulfill({ json: { works: false } }),
  );
  await page.goto(paths.fileStorage);
  await page.getByRole("button", { name: t("file-storage.check-now") }).click();
  await expect(page.getByText(t("file-storage.fails"))).toBeVisible();
  await inFourThemes(page, "file-storage-s3", MILESTONE);

  await page.route("**/api/v1/admin/status", async (route) => {
    const answer = await route.fetch();
    const body: unknown = await answer.json();
    const json = Object.assign({}, body, { file_storage: { store: "s3", read_failures: 2 } });
    await route.fulfill({ response: answer, json });
  });
  await page.goto(paths.status);
  await expect(page.getByText(t("file-storage.s3"))).toBeVisible();
  await inFourThemes(page, "status-file-storage", MILESTONE);
});
