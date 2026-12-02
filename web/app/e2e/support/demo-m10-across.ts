import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { savedSearchAddress } from "../../src/shared/paths.ts";
import { signInThroughApi } from "./accounts.ts";
import { headOf, savedIdOf, statusNames } from "./board.ts";
import { ana, good, type Instance, views, withoutATimer } from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { partIn } from "./parts.ts";
import { box, closeBar, openBar } from "./search-bar.ts";

// Step 10 of the exit demo of M10 (`m10-exit-demo.spec.ts`): one board covers *Website* and its
// sub-projects, with the columns of two workflows merged by name.

/** The keys of the issues the cards of the board show, by the start of their Issue IDs. */
function cardsOfProject(page: Page, shortName: string): Locator {
  return partIn(page, "board-card").filter({ hasText: new RegExp(`\\b${shortName}-`, "u") });
}

/**
 * The picture of the board with the text of its search in view (*Advanced search*), so the two
 * pictures of the step show what tells them apart: `project within` or `project is`.
 */
async function withTheSearchText(page: Page, text: string, step: string): Promise<void> {
  await openBar(page);
  await page.getByRole("button", { name: t("search.bar.to-advanced") }).click();
  await expect(box(page)).toHaveValue(text);
  await good(page, step);
  await page.getByRole("button", { name: t("search.bar.to-simple") }).click();
  await closeBar(page);
}

/**
 * Step 10: Ana's board of *Website* shows the cards of its sub-projects too, with one column for each
 * status name across the workflows; the search *project is* instead of *project within* (PRJ-06:
 * *Only this project* narrows in the search text) shows the cards of *Website* alone.
 */
export async function oneBoardCoversWebsiteAndItsSubProjects(
  page: Page,
  server: Instance,
): Promise<void> {
  const session = await signInThroughApi(server, ana());
  const id = await savedIdOf(session, views.board.name);
  await session.dispose();
  await withoutATimer(server, ana());
  await signIn(page, ana());
  await page.goto(savedSearchAddress(id));
  const sub = views.subProject.project;
  await expect(cardsOfProject(page, sub).first()).toBeAttached();
  await expect(cardsOfProject(page, views.project).first()).toBeAttached();
  if (layoutOf(page) === "computer") {
    await expect(headOf(page, statusNames.progress)).toHaveCount(1);
  }
  await withTheSearchText(page, views.board.text, "10-website-and-its-sub-projects");
  const only = `project is ${views.project}`;
  await page.goto(`/search?s=${encodeURIComponent(only)}&show=board`);
  await expect(cardsOfProject(page, views.project).first()).toBeAttached();
  await expect(cardsOfProject(page, sub)).toHaveCount(0);
  await withTheSearchText(page, only, "10-only-this-project");
}
