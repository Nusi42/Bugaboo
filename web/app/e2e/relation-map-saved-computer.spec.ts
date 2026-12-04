import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { kindWords, prepareRelationMap, webRelations } from "./support/relation-map.ts";

// A search saved while it is shown as a map (QRY-06, ISS-16, ADR-0034 amendment M11): it keeps its
// *Kinds shown*, and an address that names other kinds wins for that visit only.

test.use({ preparation: { run: prepareRelationMap } });

test("qry_06_the_kinds_shown_are_kept_with_a_saved_map", async ({ page }) => {
  await signIn(page, ada);
  await page.goto("/search?s=project%20is%20WEB");
  await page
    .getByLabel(t("timeline.show-as"), { exact: true })
    .first()
    .selectOption({ label: t("timeline.show-as-map") });
  const lines = page.locator('[data-part="map-lines"] [data-part="map-line"]');
  await expect(lines).toHaveCount(webRelations);
  await page.getByRole("button", { name: kindWords.causes, exact: true }).click();
  await expect(lines).toHaveCount(webRelations - 1);
  await page.getByRole("button", { name: t("search.save"), exact: true }).click();
  const dialog = page.getByRole("alertdialog", { name: t("search.save") });
  await dialog.getByLabel(t("search.save-name")).fill("Map without causes");
  await dialog.getByRole("button", { name: t("search.save-confirm") }).click();
  const heading = page.getByRole("heading", { level: 1, name: "Map without causes" });
  await expect(heading).toBeVisible();
  // Opened again at its own address, the map shows the kinds it was saved with, and the address
  // says nothing of them.
  const address = new URL(page.url());
  await page.goto(address.pathname);
  await expect(heading).toBeVisible();
  await expect(lines).toHaveCount(webRelations - 1);
  await expect(page).not.toHaveURL(/hide=/u);
  // Showing the kind again for this visit writes it into the address; the saved map keeps it off.
  await page.getByRole("button", { name: kindWords.causes, exact: true }).click();
  await expect(lines).toHaveCount(webRelations);
  await expect(page).toHaveURL(/hide=/u);
  await page.goto(address.pathname);
  await expect(lines).toHaveCount(webRelations - 1);
});
