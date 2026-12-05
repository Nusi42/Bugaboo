import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareLook } from "./support/list-look.ts";

// The accessibility suite for *Organization settings › System › File storage* (TEST-A11Y,
// ATT-06): the page, and the answer of *Check now*, in the four themes, on a computer and on a
// phone (the file is run for both).

test.use({ preparation: { run: prepareLook } });

test("a11y the page of the file storage and the answer of check now", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.fileStorage);
  const checkNow = page.getByRole("button", { name: t("file-storage.check-now") });
  await expect(checkNow).toBeVisible();
  await expectGoodInEveryLook(page);
  await checkNow.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText(t("file-storage.works"))).toBeVisible();
  await expectGoodInEveryLook(page);
});
