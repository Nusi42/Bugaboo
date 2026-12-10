import { t } from "@bugaboo/messages";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemesAsWindow } from "./support/four-themes.ts";
import { prepareWeb } from "./support/issues.ts";
import { pinned, pinProjects, project } from "./support/pins-many.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// *Pinned* with many pins in a window 600 px high, in the four themes (CFG-05, M10-F84): the wide sidebar and the one
// narrowed to icons, folded and then with all pins shown, so it can be seen that the rest stays reachable. Only taken
// when \`BB_SCREENSHOT_DIR\` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/pins-room";

test.use({ preparation: { run: prepareWeb } });

test("Pinned with twelve pins in a low window", async ({ page, server }, testInfo) => {
  test.skip(testInfo.project.name === "phone", "a phone has the sheet More");
  await signIn(page, ada);
  await pinProjects(page, 12, "ROOM", server);
  await page.setViewportSize({ width: 1280, height: 600 });
  await page.goto(projectAddress(project.shortName));
  const section = pinned(page);
  await expect(
    section.getByRole("button", { name: t("pins.show-all"), exact: true }),
  ).toBeVisible();
  await inFourThemesAsWindow(page, "pinned-low-folded", MILESTONE);
  await section.getByRole("button", { name: t("pins.show-all"), exact: true }).click();
  await inFourThemesAsWindow(page, "pinned-low-all", MILESTONE);
  // The menu is narrowed in a taller window, where its button stands in the open; then the window is low again.
  await page.setViewportSize({ width: 1280, height: 1000 });
  await page.reload();
  await page.getByRole("button", { name: t("shell.narrow"), exact: true }).click();
  await page.setViewportSize({ width: 1280, height: 600 });
  await expect(
    section.getByRole("button", { name: t("pins.show-all"), exact: true }),
  ).toBeVisible();
  await inFourThemesAsWindow(page, "pinned-low-narrow", MILESTONE);
  await section.getByRole("button", { name: t("pins.show-all"), exact: true }).click();
  await inFourThemesAsWindow(page, "pinned-low-narrow-all", MILESTONE);
});
