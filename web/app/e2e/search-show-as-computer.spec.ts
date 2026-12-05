import { t } from "@bugaboo/messages";
import type { Locator, Page } from "@playwright/test";

import { ada, createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { boxOf } from "./support/geometry.ts";
import { createProjectWithIssue } from "./support/issues.ts";
import { addressText, openSearch, showAsChoice, showAsGroup } from "./support/search-bar.ts";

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

/** The hint under a choice that shows only its icon: its name. */
function tipOf(page: Page, words: string): Locator {
  return showAsGroup(page).locator("[data-part='show-as.tip']").filter({ hasText: words });
}

/** The button a person sees for a choice, which follows its radio button. */
function labelOf(choice: Locator): Locator {
  return choice.locator("xpath=following-sibling::*[1]");
}

const choiceWords = [
  "timeline.show-as-list",
  "board.show-as-board",
  "timeline.show-as-timeline",
  "timeline.show-as-map",
  "calendar.show-as-calendar",
] as const;

test("qry_06 show as shows icons only in a low window, each with its name", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await openSearch(page, "", ada);
  await Promise.all(
    choiceWords.map(async (key) => {
      const choice = showAsChoice(page, t(key));
      await expect(choice).toHaveCount(1);
      // The name is for screen readers; no words are drawn beside the icon.
      const label = labelOf(choice);
      await expect(label.locator("svg")).toHaveCount(1);
      const words = await boxOf(label.locator("[data-part='show-as.words']"));
      expect(words.width, `the words of ${t(key)} take no room`).toBeLessThanOrEqual(1);
    }),
  );
  // Its name shows as a hint under the choice while the pointer is over it, and while the keys have it.
  const timeline = showAsChoice(page, t("timeline.show-as-timeline"));
  await timeline.hover({ force: true });
  await expect(tipOf(page, t("timeline.show-as-timeline"))).toBeVisible();
  await page.mouse.move(0, 0);
  await showAsChoice(page, t("timeline.show-as-list")).focus();
  await page.keyboard.press("ArrowRight");
  await expect(tipOf(page, t("board.show-as-board"))).toBeVisible();
});

test("qry_06 show as shows the words of its choices in a high window", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await openSearch(page, "", ada);
  await Promise.all(
    choiceWords.map((key) =>
      expect(
        labelOf(showAsChoice(page, t(key))).locator("[data-part='show-as.words']"),
      ).toBeVisible(),
    ),
  );
  // No tip stands beside words that are drawn.
  await showAsChoice(page, t("timeline.show-as-timeline")).hover({ force: true });
  await expect(tipOf(page, t("timeline.show-as-timeline"))).toBeHidden();
});
