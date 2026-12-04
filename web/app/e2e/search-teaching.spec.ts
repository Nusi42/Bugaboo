import { t } from "@bugaboo/messages";

import { createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { createProjectWithIssue } from "./support/issues.ts";
import { addressText, openBar, openSearch } from "./support/search-bar.ts";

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
  // The text has no mistake now: the search runs, and the bar shows it as filters again.
  await expect.poll(() => addressText(page)).toBe("priority is High");
  await expect(page.locator("[data-part='search-mistake']")).toHaveCount(0);
});

test("qry_03 a mistake in the address shows its note in the window", async ({ page }) => {
  await openSearch(page, 'nosuchfield is "x"');
  // The note stands in the window, not cut to nothing by the frame of the list that has no rows.
  await expect(page.getByText(t("error.search.invalid"))).toBeInViewport();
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
