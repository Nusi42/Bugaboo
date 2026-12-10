import { t } from "@bugaboo/messages";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { pinned, pinWebProject, project } from "./support/pins-many.ts";

// The sidebar marks one item as the place the person is at (UX §4.3), also when that place is pinned (CFG-05).

test.use({ preparation: { run: prepareWeb } });

test("cfg_05 a pinned project that is open is marked once, in the wide and the narrow sidebar", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await page.setViewportSize({ width: 1280, height: 1000 });
  await pinWebProject(page, server);
  await page.goto(projectAddress(project.shortName));
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  await expect(pinned(page).getByRole("link", { name: project.name })).toBeVisible();
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
  await page.getByRole("button", { name: t("shell.narrow"), exact: true }).click();
  await expect(page.getByRole("button", { name: t("shell.widen"), exact: true })).toBeVisible();
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
});
