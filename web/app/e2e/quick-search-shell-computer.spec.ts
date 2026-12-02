import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { movementWhile, partLandmark } from "./support/movement.ts";
import { ask, list } from "./support/quick-search.ts";
import { sampleAdministrator } from "./support/sample.ts";

// Opening an issue from quick search changes the main part only (UX §6, nothing moves under the
// cursor): the menu stays on the screen in every frame while the issue page comes, so no frame is
// an empty page.

test.use({ sample: true });

/** The issue quick search finds, by its Issue ID. */
const FOUND = "WEB-1";

test("ux_01_opening_an_issue_from_quick_search_keeps_the_menu_in_every_frame", async ({ page }) => {
  await signIn(page, sampleAdministrator());
  await ask(page, FOUND);
  const found = list(page).getByRole("option").first();
  await expect(found).toContainText(FOUND);
  const movement = await movementWhile(page, [partLandmark("menu", "sidebar")], async () => {
    await found.click();
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  });
  expect(movement.frames).toBeGreaterThan(0);
  expect(movement.vanished).toEqual([]);
});
