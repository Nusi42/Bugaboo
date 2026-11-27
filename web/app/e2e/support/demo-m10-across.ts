import { expect, type Locator, type Page } from "@playwright/test";

import { savedSearchAddress } from "../../src/shared/paths.ts";
import { signInThroughApi } from "./accounts.ts";
import { headOf, savedIdOf, statusNames } from "./board.ts";
import { ana, good, type Instance, views, withoutATimer } from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { partIn } from "./parts.ts";

// Step 10 of the exit demo of M10 (`m10-exit-demo.spec.ts`): one board covers *Website* and its
// sub-projects, with the columns of two workflows merged by name.

/** The keys of the issues the cards of the board show, by the start of their Issue IDs. */
function cardsOfProject(page: Page, shortName: string): Locator {
  return partIn(page, "board-card").filter({ hasText: new RegExp(`\\b${shortName}-`, "u") });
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
  await good(page, "10-website-and-its-sub-projects");
  await page.goto(`/search?s=${encodeURIComponent(`project is ${views.project}`)}&show=board`);
  await expect(cardsOfProject(page, views.project).first()).toBeAttached();
  await expect(cardsOfProject(page, sub)).toHaveCount(0);
  await good(page, "10-only-this-project");
}
