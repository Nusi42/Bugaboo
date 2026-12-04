import { t } from "@bugaboo/messages";

import { createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { createProjectWithIssue } from "./support/issues.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";
import { addressText, box, closeBar, openBar, openSearch } from "./support/search-bar.ts";

// The states of the Search page that teach (UX §4.2, §4.3): Did you mean is a button that puts the
// word right and runs the search, the note of the last search waits while the person types, a
// mistake in the address says how to go on, and a search that found nothing shows its filters.

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProjectWithIssue(admin, "WEB", "Website");
      await admin.dispose();
    },
  },
});

test("qry_01 did you mean is a button that fixes and runs", async ({ page }) => {
  await openSearch(page, "prio is High");
  await openBar(page);
  const use = page.getByRole("button", {
    name: t("search.mistake.use", { suggestion: "priority" }),
  });
  await expect(use).toBeVisible();
  await use.click();
  await expect(box(page)).toHaveValue("priority is High");
  await closeBar(page);
  await expect.poll(() => addressText(page)).toBe("priority is High");
});

test("ux_01 the note of the last search waits while typing at the end", async ({ page }) => {
  await openSearch(page, "status group is not Done");
  await openBar(page);
  await page.getByRole("button", { name: t("search.bar.to-advanced"), exact: true }).click();
  const list = await landmarkOf(page.locator("[data-part='search-results']"), "list");
  const moved = await movementWhile(page, [list], async () => {
    await box(page).press("End");
    await box(page).pressSequentially(" and priority is", { delay: 30 });
  });
  expectStill(moved);
  await expect(page.getByText(t("search.found-stale"))).toHaveCount(0);
  await box(page).blur();
  await expect(page.getByText(t("search.found-stale"))).toBeVisible();
});

test("qry_03 a mistake in the address says how to go on, with Help", async ({ page }) => {
  await openSearch(page, 'nosuchfield is "x"');
  await expect(page.getByText(t("search.fix-to-see"))).toBeVisible();
});

test("qry_02 a search that found nothing shows its filters, each to take away", async ({
  page,
}) => {
  await openSearch(page, 'title contains "zzqxw" and priority is High');
  await expect(page.getByText(t("search.found-none"))).toBeVisible();
  // The first filter is the one on the title; its ✕ is the one button of its chip.
  const remove = page
    .locator("[data-part='list-nothing'] [data-part='search-filter']")
    .first()
    .getByRole("button");
  await expect(remove).toBeVisible();
  await remove.click();
  await expect.poll(() => addressText(page)).toBe("priority is High");
});

test("qry_02 add filter takes letters at once", async ({ page }) => {
  await openSearch(page, "");
  await openBar(page);
  await page.getByRole("button", { name: t("search.bar.add-filter") }).click();
  const find = page.getByRole("searchbox", { name: t("search.bar.fields-search") });
  await expect(find).toBeFocused();
  await page.keyboard.type("tit");
  const fields = page.getByRole("list", { name: t("search.bar.fields-list") }).getByRole("button");
  await expect(fields).toHaveCount(1);
  await expect(fields.first()).toHaveAccessibleName(
    t("search.bar.filter-by", { field: t("issue-field.title") }),
  );
});
