import { t } from "@bugaboo/messages";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { pinned, pinProjects, project } from "./support/pins-many.ts";

// The accessibility suite for a pin moved without a pointer (TEST-A11Y, CFG-05, UX §3.1): *Move up* in the menu of a pin
// does what the drag does, reached and used with the keys alone, in the four themes.

test.use({ preparation: { run: prepareWeb } });

test("a11y a pin moved by keys", async ({ page, server }) => {
  test.skip(
    layoutOf(page) === "phone",
    "a phone moves a pin in the sheet More, which has its own way",
  );
  await signIn(page, ada);
  const [first = "", second = ""] = await pinProjects(page, 2, "KEYS", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  const section = pinned(page);
  const links = section.getByRole("link");
  await expect(links.first()).toHaveAccessibleName(first);
  await section.getByRole("button", { name: t("pins.menu", { name: second }) }).focus();
  await page.keyboard.press("Enter");
  await expectGoodInEveryLook(page);
  await page.getByRole("button", { name: t("pins.up"), exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(links.first()).toHaveAccessibleName(second);
  // What a screen reader is told of the move stands once, outside the rows, and the rows keep to their links.
  await expect(
    pinned(page)
      .getByRole("status")
      .filter({ hasText: t("pins.moved", { name: second, place: 1, total: 2 }) }),
  ).toHaveCount(1);
  await expect(section.getByRole("listitem").getByRole("status")).toHaveCount(0);
  await expectGoodInEveryLook(page);
});
