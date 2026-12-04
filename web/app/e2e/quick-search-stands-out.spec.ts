import { t } from "@bugaboo/messages";
import { type Page } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { expectGoodWithRingsInEveryTheme } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";
import { inOrder } from "./support/sequence.ts";
import {
  ask,
  box,
  dialog,
  list,
  nothingFound,
  prepareScene,
  result,
  savedSearchName,
  titles,
} from "./support/quick-search.ts";
import { newIssueDialog, titleLabel } from "./support/new-issue-dialog.ts";

// Quick search that stands out (UX §6.2, CFG-08): one height while typing, results that say what
// they are and where they live with the letters that matched marked, a way on when nothing is
// found, and the key that opens the result with the focus.

test.use({ preparation: { run: prepareScene } });

/** The words typed one after the other, each answered before the next. */
async function typeEach(page: Page, steps: readonly string[]): Promise<void> {
  await inOrder(
    steps.map((words) => async () => {
      await box(page).fill(words);
      await expect(list(page)).not.toHaveAttribute("aria-busy", "true");
    }),
  );
}

test("cfg_08 quick search keeps its height while typing", async ({ page }) => {
  await signIn(page, ada);
  await page.keyboard.press("Control+k");
  await expect(box(page)).toBeFocused();
  const window = await landmarkOf(dialog(page), "quick search");
  const moved = await movementWhile(page, [window], async () => {
    await typeEach(page, ["l", "lo", "login", "WEB-1", "zzqxw"]);
    await expect(nothingFound(page)).toBeVisible();
  });
  expectStill(moved);
});

test("cfg_08 a result shows its kind, place and matched words", async ({ page }) => {
  await signIn(page, ada);
  await ask(page, "login");
  const issue = result(page, titles.login);
  await expect(issue).toBeVisible();
  // Where it lives, quiet at the end: the project of the issue.
  await expect(issue.locator("[data-part='quick-search.place']")).toHaveText("Website");
  // The letters that matched are marked, in the one color that means it (UX R4).
  await expect(issue.locator("mark[data-part='found']").first()).toHaveText("Login");
  // The heading of the group counts what was found; the way on is not counted.
  await expect(
    list(page)
      .getByText(new RegExp(`^${t("search.issues")} · \\d+$`, "u"))
      .first(),
  ).toBeVisible();
  // A saved search says how it shows its results by its icon, and who made it.
  const saved = result(page, savedSearchName);
  await expect(saved.locator("svg[data-part='icon']")).toBeVisible();
  await expect(saved.locator("[data-part='quick-search.place']")).toHaveText(
    t("common.made-by", { person: "Ada Brandt" }),
  );
});

test("cfg_08 nothing found offers a way on", async ({ page }) => {
  await signIn(page, ada);
  await ask(page, "zzqxw");
  await expect(nothingFound(page)).toBeVisible();
  const searchAll = result(page, t("search.all-issues-for", { words: "zzqxw" }));
  const create = result(page, t("search.create-issue-named", { title: "zzqxw" }));
  await expect(searchAll).toBeVisible();
  await expect(create).toBeVisible();
  await searchAll.click();
  await expect(page.getByRole("heading", { level: 1, name: t("search.page.title") })).toBeVisible();
  await expect(
    page.getByRole("searchbox", { name: t("search.bar.words"), exact: true }),
  ).toHaveValue("zzqxw");
  await ask(page, "Printer is out of paper");
  await result(page, t("search.create-issue-named", { title: "Printer is out of paper" })).click();
  await expect(
    newIssueDialog(page).getByRole("textbox", { name: titleLabel(), exact: true }),
  ).toHaveValue("Printer is out of paper");
});

test("cfg_08 search all issues ends the group of issues when something was found", async ({
  page,
}) => {
  await signIn(page, ada);
  await ask(page, "login");
  await expect(result(page, titles.login)).toBeVisible();
  const options = list(page).getByRole("option");
  await expect(result(page, t("search.all-issues-for", { words: "login" }))).toBeVisible();
  await expect(result(page, t("search.create-issue-named", { title: "login" }))).toHaveCount(0);
  await expect(options.first()).toContainText(titles.login);
});

test("cfg_08 keyboard focus shows Enter, and the window passes in every theme", async ({
  page,
}) => {
  await signIn(page, ada);
  await ask(page, "login");
  const focused = list(page).locator("[data-focused='true']");
  await expect(focused).toBeVisible();
  await expect(focused.locator("[data-part='quick-search.enter']")).toBeVisible();
  await expect(
    list(page)
      .locator(":not([data-focused='true']) > * > [data-part='quick-search.enter']")
      .first(),
  ).toBeHidden();
  await expectGoodWithRingsInEveryTheme(page);
});

test("cfg_08 the empty window teaches and offers no pages", async ({ page }) => {
  await signIn(page, ada);
  await page.keyboard.press("Control+k");
  await expect(dialog(page).getByText(t("search.hint"))).toBeVisible();
  await expect(result(page, savedSearchName)).toBeVisible();
  await expect(list(page).getByText(t("search.pages"), { exact: true })).toHaveCount(0);
});
