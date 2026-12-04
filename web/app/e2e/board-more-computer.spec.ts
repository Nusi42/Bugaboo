import { t } from "@bugaboo/messages";

import { savedSearchAddress } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  cardOf,
  cards,
  columnOf,
  headOf,
  plannedBoardId,
  prepareBoard,
  statusNames,
} from "./support/board.ts";
import { manyOpenCards, resetBoard } from "./support/board-reset.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";

// The cards that *Show more* adds stay while the board is read again (PLAN-06, UX §4.6 and §6.4): a
// move, *Refresh* or the window's focus read the cells again, and nothing moves under the cursor.

/** The cards of *Open* that this test adds to the three of the scene: more than a page. */
const extraCards = 25;

test.use({ preparation: { run: prepareBoard } });

test.beforeEach(async ({ server }) => {
  await resetBoard(server);
});

test("plan_06 cards shown by show more stay after a read again", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  await manyOpenCards(admin, extraCards);
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(savedSearchAddress(plannedBoardId()));
  const open = columnOf(page, statusNames.open);
  const shown = open.getByRole("listitem").filter({ has: page.locator("a") });
  const more = open.getByRole("button", { name: t("board.show-more") });
  await more.click();
  await expect(shown).toHaveCount(extraCards + 3);
  // A read again of the whole board: every head and the first card of the column stand still, and
  // the cards that were added are still there at the end of it.
  const still = await Promise.all([
    landmarkOf(headOf(page, statusNames.open), "head Open"),
    landmarkOf(headOf(page, statusNames.progress), "head In progress"),
    landmarkOf(cardOf(page, cards.done), "card of Done"),
    landmarkOf(shown.last(), "last card of Open"),
  ]);
  const reading = await movementWhile(page, still, async () => {
    const answered = page.waitForResponse((response) => response.url().endsWith("/api/v1/board"));
    await page.getByRole("button", { name: t("board.refresh"), exact: true }).click();
    await answered;
    await expect(shown).toHaveCount(extraCards + 3);
  });
  expectStill(reading);
  await expect(more).toHaveCount(0);
});
