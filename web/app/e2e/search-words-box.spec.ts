import { t } from "@bugaboo/messages";
import { type Page } from "@playwright/test";

import { ada, createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { createIssue, createProjectWithIssue, webIssues } from "./support/issues.ts";
import { boxOf } from "./support/geometry.ts";
import { onThisLayout } from "./support/layout.ts";
import { addressText, box, closeBar, openBar, openSearch, wordsBox } from "./support/search-bar.ts";
import { projectIssuesAddress } from "../src/shared/paths.ts";

// The words box (UX §4.3, QRY-02): the first thing of every search bar, which finds issues by the
// words of their title and description and writes one condition that Advanced search shows.

const exportTitle = "Export of the report is empty";

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProjectWithIssue(admin, "WEB", "Website");
      await createIssue(admin, "WEB", exportTitle, "Seen right after a login with a new password.");
      await createIssue(admin, "WEB", "Avatar is blurry");
      await admin.dispose();
    },
  },
});

/** The condition the box writes for these words, as the address keeps it. */
function conditionOf(words: string): string {
  return `title contains "${words}" or description contains "${words}"`;
}

/** The words box stands before *+ Add filter* on a computer and above *Filters* on a phone. */
async function expectWordsBoxFirst(page: Page): Promise<void> {
  const before = await boxOf(wordsBox(page));
  const computer = async (): Promise<void> => {
    const add = await boxOf(page.getByRole("button", { name: t("search.bar.add-filter") }));
    expect(before.x).toBeLessThan(add.x);
  };
  await onThisLayout(page, {
    computer,
    tablet: computer,
    phone: async () => {
      const filters = await boxOf(page.getByRole("button", { name: /^Filters/u }));
      expect(before.y + before.height).toBeLessThanOrEqual(filters.y);
    },
  });
}

/** The row of an issue in the list, by its title. */
function row(page: Page, title: string) {
  return page.getByRole("row", { name: new RegExp(title, "u") });
}

test("qry_02 the words box narrows the Search page after a pause and comes back from Advanced search", async ({
  page,
}) => {
  await openSearch(page, "");
  await expect(row(page, "Avatar is blurry")).toBeVisible();
  await wordsBox(page).fill("login");
  // The title of one issue and the description of another hold the word; the third goes.
  await expect.poll(() => addressText(page)).toBe(conditionOf("login"));
  await expect(row(page, webIssues.login)).toBeVisible();
  await expect(row(page, exportTitle)).toBeVisible();
  await expect(row(page, "Avatar is blurry")).toHaveCount(0);
  // Advanced search shows the condition as text; a change there comes back to the box.
  await openBar(page);
  await page.getByRole("button", { name: t("search.bar.to-advanced"), exact: true }).click();
  await expect(box(page)).toHaveValue(conditionOf("login"));
  // While the text has a mistake the box keeps its words, greyed, and takes none.
  await box(page).fill(`${conditionOf("login")} and prio`);
  await expect(wordsBox(page)).toHaveValue("login");
  await expect(wordsBox(page)).toBeDisabled();
  await box(page).fill(conditionOf("export"));
  await box(page).blur();
  await closeBar(page);
  await expect(wordsBox(page)).toHaveValue("export");
  // Emptying the box takes the condition away.
  await wordsBox(page).fill("");
  await expect.poll(() => addressText(page)).toBe("");
  await expect(row(page, "Avatar is blurry")).toBeVisible();
});

test("qry_02 the words box stands first in the bar of a project's list, above Filters on a phone", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  await expect(wordsBox(page)).toBeVisible();
  // Its hint is short at every size, so no box cuts it; screen readers hear the whole sentence.
  await expect(wordsBox(page)).toHaveAttribute("placeholder", t("search.bar.words"));
  await expect(wordsBox(page)).toHaveAccessibleDescription(t("search.bar.words-description"));
  await expectWordsBoxFirst(page);
  await wordsBox(page).fill("avatar");
  await expect(row(page, "Avatar is blurry")).toBeVisible();
  await expect(row(page, webIssues.login)).toHaveCount(0);
});
