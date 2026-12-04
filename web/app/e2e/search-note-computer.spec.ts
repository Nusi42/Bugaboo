import { t } from "@bugaboo/messages";

import { createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { createProjectWithIssue } from "./support/issues.ts";
import { inOrder } from "./support/sequence.ts";
import { box, openSearch } from "./support/search-bar.ts";

// The note of the last search waits while the person types in Advanced search (UX §4.3, §6.4). On a
// computer the list stands under the bar; on a phone the bar is a sheet over the list.

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProjectWithIssue(admin, "WEB", "Website");
      await admin.dispose();
    },
  },
});

test("ux_01 the note of the last search waits while typing at the end", async ({ page }) => {
  await openSearch(page, "status group is not Done");
  await page.getByRole("button", { name: t("search.bar.to-advanced"), exact: true }).click();
  await box(page).press("End");
  // Letter by letter at the end of the text: the note of the last search does not come in above the
  // list (UX §4.3, §6.4), only the hint of what is still missing under the box.
  await inOrder(
    [" ", "and", " priority", " is"].map((words) => async () => {
      await box(page).pressSequentially(words, { delay: 30 });
      await expect(page.getByText(t("search.found-stale"))).toHaveCount(0);
    }),
  );
  await expect(page.getByText(t("search.found-stale"))).toHaveCount(0);
  await box(page).press("Home");
  await expect(page.getByText(t("search.found-stale"))).toBeVisible();
});
