import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareLook } from "./support/list-look.ts";

// The accessibility suite for *Organization settings › System › Virus check* (TEST-A11Y, ATT-05):
// the switch, and with it on the address and *Check now*, in the four themes, on a computer and on
// a phone (the file is run for both).

test.use({ preparation: { run: prepareLook } });

test("a11y the page of the virus check, off and switched on", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.virusCheck);
  const toggle = page.getByRole("switch", { name: t("setting.files.virus-check.name") });
  await expect(toggle).toBeVisible();
  await expectGoodInEveryLook(page);
  await toggle.focus();
  await page.keyboard.press("Space");
  await expect(page.getByRole("textbox", { name: t("virus-check.address") })).toBeVisible();
  await expect(page.getByRole("button", { name: t("virus-check.check-now") })).toBeVisible();
  await expectGoodInEveryLook(page);
});
