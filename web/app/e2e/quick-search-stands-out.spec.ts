import { t } from "@bugaboo/messages";
import { type Page } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { expectGoodWithRingsInEveryTheme } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { boxOf } from "./support/geometry.ts";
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

/** The server has answered for the words now typed: no group of the list is busy. */
async function answered(page: Page): Promise<void> {
  await expect(dialog(page).locator("[aria-busy='true']")).toHaveCount(0);
}

/** The height of the window after each of the words is typed and answered, one after the other. */
async function heightsWhileTyping(
  page: Page,
  steps: readonly string[],
): Promise<readonly number[]> {
  const heights: number[] = [];
  await inOrder(
    steps.map((words) => async () => {
      await box(page).fill(words);
      await answered(page);
      heights.push(Math.round((await boxOf(dialog(page))).height));
    }),
  );
  return heights;
}

test("cfg_08 quick search keeps its height while typing", async ({ page }) => {
  await signIn(page, ada);
  await page.keyboard.press("Control+k");
  await expect(box(page)).toBeFocused();
  const empty = Math.round((await boxOf(dialog(page))).height);
  const heights = await heightsWhileTyping(page, ["l", "lo", "login", "WEB-1", "zzqxw"]);
  await expect(nothingFound(page)).toBeVisible();
  // The results change inside a list of one height: the window is as high for every word as empty.
  expect(heights).toEqual(heights.map(() => empty));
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
    new RegExp(`^${t("common.made-by", { person: "Ada" })}`, "u"),
  );
});

test("cfg_08 nothing found offers a way on", async ({ page }) => {
  await signIn(page, ada);
  await ask(page, "zzqxw");
  await answered(page);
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
});

test("cfg_08 create issue from nothing found starts with the words as its title", async ({
  page,
}) => {
  await signIn(page, ada);
  await ask(page, "Printer is out of paper");
  await answered(page);
  await result(page, t("search.create-issue-named", { title: "Printer is out of paper" })).click();
  // The form asks for the project first; its title is filled once the project is chosen.
  const form = newIssueDialog(page);
  await form.getByRole("button", { name: t("issues.choose-project"), exact: true }).click();
  await page.getByRole("radio", { name: /Website/u }).click();
  await expect(form.getByRole("textbox", { name: titleLabel(), exact: true })).toHaveValue(
    "Printer is out of paper",
  );
});

test("cfg_08 search all issues ends the group of issues when something was found", async ({
  page,
}) => {
  await signIn(page, ada);
  await ask(page, "login");
  await expect(result(page, titles.login)).toBeVisible();
  const searchAll = t("search.all-issues-for", { words: "login" });
  await expect(result(page, searchAll)).toBeVisible();
  await expect(result(page, t("search.create-issue-named", { title: "login" }))).toHaveCount(0);
  // It comes after every issue found, at the end of their group.
  const issues = list(page)
    .getByRole("option")
    .filter({ has: page.locator("[data-part='issue-id']") });
  await expect(
    issues.last().locator("xpath=following-sibling::*[@role='option'][1]"),
  ).toContainText(searchAll);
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
