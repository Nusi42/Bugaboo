import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { cardOf, gripOf, headOf, openMoveTo, statusNames } from "./board.ts";
import { saveTheBoard } from "./demo-m10-cards.ts";
import { good, type Instance, lea, views, withoutATimer } from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { middleOf } from "./geometry.ts";
import { letGoOn, takeUp } from "./hand-drag.ts";
import { layoutOf } from "./layout.ts";
import { partIn } from "./parts.ts";

// Step 3 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Lea drags cards across the board of
// *Website* (columns by status, rows by person, a card limit on *In progress*).

/** The row of the board that holds the card of an issue. */
function rowOf(page: Page, key: string): Locator {
  return partIn(page, "board-row").filter({ has: cardOf(page, key) });
}

/** The cards of a column in one row of the board. */
function cellOf(row: Locator, column: string): Locator {
  return row.getByRole("list", { name: t("board.cards-of", { column }), exact: true });
}

/**
 * Where a hand puts a card down on a cell: on its first item. A cell is as high as the highest of its row, so its middle
 * can be far below the window.
 */
function dropPlaceOf(row: Locator, column: string): Locator {
  return cellOf(row, column).getByRole("listitem").first();
}

/** How many cards *In progress* holds now, as its head says it with the card limit. */
function overTheLimit(page: Page, count: number): Promise<void> {
  return expect(headOf(page, statusNames.progress)).toContainText(
    t("board.count-of-limit", { count, limit: views.board.cardLimit }),
  );
}

/** On a computer: a drag over *Done*, which fades and says why, then onto *In progress*; the card stays over the limit. */
async function dragAcross(page: Page, key: string, count: number): Promise<void> {
  const row = rowOf(page, key);
  await gripOf(page, key).scrollIntoViewIfNeeded();
  await takeUp(page, gripOf(page, key));
  const over = await middleOf(dropPlaceOf(row, statusNames.done));
  await page.mouse.move(over.x, over.y, { steps: 6 });
  await expect(headOf(page, statusNames.done)).toHaveAttribute("data-state", /faded/u);
  await expect(
    row.getByText(
      t("board.reason-no-change", { key, from: statusNames.open, column: statusNames.done }),
    ),
  ).toBeVisible();
  // Held, the screen is good in the four themes too: the card in hand keeps the contrast of its words.
  await good(page, "03-a-column-fades-and-says-why");
  await letGoOn(page, dropPlaceOf(row, statusNames.progress));
  await expect(cellOf(row, statusNames.progress).getByText(key)).toBeVisible();
  await overTheLimit(page, count + 1);
  await expect(partIn(headOf(page, statusNames.progress), "board-head.title")).toHaveAttribute(
    "data-state",
    /over/u,
  );
}

/** On a computer: the drop of a card whose status change asks for a value opens the window of the issue page. */
async function dropThatAsks(page: Page, key: string): Promise<void> {
  const row = rowOf(page, key);
  await gripOf(page, key).scrollIntoViewIfNeeded();
  await takeUp(page, gripOf(page, key));
  await letGoOn(page, dropPlaceOf(row, statusNames.progress));
  const window = page
    .getByRole("dialog")
    .filter({ has: page.getByRole("button", { name: t("issues.assign-someone") }) });
  await expect(window).toBeVisible();
  await good(page, "03-the-drop-asks-as-the-issue-page-does");
  // Cancelled, the card stays where it was.
  await window.getByRole("button", { name: t("common.cancel") }).click();
  await expect(window).toBeHidden();
  await expect(cellOf(rowOf(page, key), statusNames.open).getByText(key)).toBeVisible();
}

/** On a phone, which never drags: *Move to …*, where *Done* is there with its reason and cannot be chosen. */
async function moveOnThePhone(page: Page, key: string, count: number): Promise<void> {
  const window = await openMoveTo(page, key);
  await expect(window.getByRole("button", { name: statusNames.done, exact: true })).toBeDisabled();
  await expect(
    window.getByText(
      t("board.reason-no-change", { key, from: statusNames.open, column: statusNames.done }),
    ),
  ).toBeVisible();
  await good(page, "03-move-to");
  await window.getByRole("button", { name: statusNames.progress, exact: true }).click();
  await expect(window).toBeHidden();
  await expect(
    page.getByRole("tab", {
      name: t("board.tab", { name: statusNames.progress, count: count + 1 }),
      exact: true,
    }),
  ).toBeVisible();
}

/**
 * Step 3: Lea drags a card across the board of *Website*: the board of the plan of the sample, which
 * she saves for herself (Ana's is not shared).
 */
export async function leaDragsACardAcrossTheBoard(page: Page, server: Instance): Promise<void> {
  const { address, plain, asking, count, statusOf } = await saveTheBoard(server, lea());
  await withoutATimer(server, lea());
  await signIn(page, lea());
  await page.goto(address);
  await expect(cardOf(page, plain)).toHaveCount(1);
  if (layoutOf(page) === "computer") {
    // Over the card limit before the drag: the title is orange and says so; nothing is refused.
    await overTheLimit(page, count);
    await dragAcross(page, plain, count);
    await dropThatAsks(page, asking);
  } else {
    await moveOnThePhone(page, plain, count);
  }
  expect(await statusOf(plain)).toBe(statusNames.progress);
  await good(page, "03-the-card-moved");
}
