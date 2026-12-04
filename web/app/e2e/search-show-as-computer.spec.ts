import { t } from "@bugaboo/messages";

import { ada, createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { boxOf } from "./support/geometry.ts";
import { createProjectWithIssue } from "./support/issues.ts";
import { addressText, openSearch } from "./support/search-bar.ts";

// *Show as* on a computer (UX §4.3, QRY-06): a group of five buttons beside its name, moved by the
// arrow keys, whose ring never touches the name (R3); a saved search in the sidebar shows its icon.

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProjectWithIssue(admin, "WEB", "Website");
      await admin.client.POST("/api/v1/saved-searches", {
        body: {
          name: "Board of the web",
          search_text: "project is WEB",
          presentation: { view: "board", columns: [], group_by: null },
        },
      });
      await admin.dispose();
    },
  },
});

test("qry_06 show as is a group of five on a computer", async ({ page }) => {
  await openSearch(page, "", ada);
  const group = page.getByRole("group", { name: t("timeline.show-as"), exact: true });
  const choices = group.getByRole("radio");
  await expect(choices).toHaveCount(5);
  const list = group.getByRole("radio", { name: t("timeline.show-as-list"), exact: true });
  await expect(list).toBeChecked();
  // The arrow keys move the choice, as in every group of radio buttons.
  await list.focus();
  await page.keyboard.press("ArrowRight");
  const board = group.getByRole("radio", { name: t("board.show-as-board"), exact: true });
  await expect(board).toBeChecked();
  await expect(board).toBeFocused();
  // The name stands beside the group with room between them: the ring of the first choice never touches it.
  const name = await boxOf(group.getByText(t("timeline.show-as"), { exact: true }));
  const first = await boxOf(group.locator("[data-part='choice-group.label']").first());
  expect(first.x - (name.x + name.width)).toBeGreaterThanOrEqual(8);
  await expect.poll(() => addressText(page)).toBe("");
});

test("qry_06 a saved search in the sidebar shows how it shows its results", async ({ page }) => {
  await openSearch(page, "", ada);
  const link = page.getByRole("link", { name: /Board of the web/u });
  await expect(link).toBeVisible();
  await expect(link.locator("svg.lucide-square-kanban")).toHaveCount(1);
});
