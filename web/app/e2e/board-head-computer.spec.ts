import { savedSearchAddress } from "../src/shared/paths.ts";
import { columnOf, headOf, plannedBoardId, prepareBoard, statusNames } from "./support/board.ts";
import { manyOpenCards, resetBoard } from "./support/board-reset.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import { partIn } from "./support/parts.ts";

// The heads of the columns of a board on a computer (PLAN-06, UX §4.6, §6.5): the cards scroll in their box, and the
// heads stay at the top of the box, as the head of a list does: far down a column, its name and its count are still
// over it.

test.use({ preparation: { run: prepareBoard } });

/** Cards enough that *Open* is higher than the room of its box. */
const EXTRA_CARDS = 8;

test.beforeEach(async ({ server }) => {
  await resetBoard(server);
});

test("plan_06_the_heads_of_the_columns_stay_over_the_cards_when_the_board_scrolls", async ({
  page,
  server,
}) => {
  await manyOpenCards(await signInThroughApi(server, ada), EXTRA_CARDS);
  await signIn(page, ada);
  await page.goto(savedSearchAddress(plannedBoardId()));
  const head = headOf(page, statusNames.open);
  await expect(head).toBeVisible();
  await partIn(columnOf(page, statusNames.open), "board-card").last().scrollIntoViewIfNeeded();
  // The first card of the column is scrolled out of view, whole or in part; the head of the column is whole.
  await expect(partIn(columnOf(page, statusNames.open), "board-card").first()).not.toBeInViewport({
    ratio: 1,
  });
  await expect(head).toBeInViewport({ ratio: 1 });
});
