import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { cardOf, gripOf, headOf, openMoveTo, statusNames } from "./board.ts";
import { saveTheBoard } from "./demo-m10-cards.ts";
import { good, type Instance, lea, views, withoutATimer } from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { middleOf } from "./geometry.ts";
import { letGoAt, takeUp } from "./hand-drag.ts";
import { layoutOf } from "./layout.ts";
import { partIn } from "./parts.ts";

// Step 3 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Lea drags cards across the board of
// *Website* (columns by status, rows by person, a card limit on *In progress*).

/** The row of the board that holds the card of an issue. */
function rowOf(page: Page, key: string): Locator {
  return partIn(page, "board-row").filter({ has: cardOf(page, key) });
}

/** The buttons that fold the rows of the board, in the order of the rows. */
function rowToggles(page: Page): Locator {
  return partIn(page, "board-row.toggle");
}

/**
 * Folds every row above the row of a card and opens every other, so that row stands right under the
 * heads of the columns, with their counts and card limits, in the window of the picture.
 */
async function rowUnderTheHeads(page: Page, key: string): Promise<void> {
  const folded = rowToggles(page).and(page.locator("[aria-expanded='false']"));
  await openEach(folded);
  // The opened rows fetch their cards; the row is counted once the card is there.
  await expect(cardOf(page, key)).toBeAttached();
  const above = await rowToggles(page).evaluateAll(
    (toggles: readonly HTMLElement[], card: string) => {
      let at = 0;
      for (const toggle of toggles) {
        const text = toggle.closest("[data-part~='board-row']")?.textContent ?? "";
        if (text.includes(card)) {
          return at;
        }
        at += 1;
      }
      return 0;
    },
    key,
  );
  await foldFirst(rowToggles(page), above);
  await headOf(page, statusNames.open).scrollIntoViewIfNeeded();
  await cardOf(page, key).scrollIntoViewIfNeeded();
  await expect(cardOf(page, key)).toBeInViewport();
  await openToTesting(page);
}

/**
 * The point over the drop place of a column in a row, at the height `y` in the window: a tall row has the
 * middle of its drop places below the window.
 */
async function inColumnAt(
  row: Locator,
  column: string,
  y: number,
): Promise<{ x: number; y: number }> {
  const { x } = await middleOf(dropPlaceOf(row, column));
  return { x, y };
}

/**
 * Scrolls the board back to its first column, where *Open* to *Testing* stand whole side by side: the column a card
 * comes from, the one it goes to, and one that fades for it. The page is not wider than its column, so the room
 * is the same whatever the menu.
 */
async function openToTesting(page: Page): Promise<void> {
  await partIn(page, "board-scroll").evaluate((box) => {
    box.scrollLeft = 0;
  });
  await expect(headOf(page, statusNames.open)).toBeInViewport({ ratio: 1 });
  await expect(headOf(page, statusNames.testing)).toBeInViewport({ ratio: 1 });
}

/** Opens the folded rows one after the other (each press opens one, so the first of them is pressed each time). */
async function openEach(folded: Locator): Promise<void> {
  if ((await folded.count()) > 0) {
    await folded.first().click();
    await openEach(folded);
  }
}

/** Folds the first `count` rows, from the last of them up, so the places of the others do not move first. */
async function foldFirst(toggles: Locator, count: number): Promise<void> {
  if (count > 0) {
    await toggles.nth(count - 1).click();
    await foldFirst(toggles, count - 1);
  }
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

/** On a computer: a drag over *Testing*, which fades and says why, then onto *In progress*; the card stays over the limit. */
async function dragAcross(page: Page, key: string, count: number): Promise<void> {
  await rowUnderTheHeads(page, key);
  const row = rowOf(page, key);
  const from = await takeUp(page, gripOf(page, key));
  // The card held, *Open* to *Testing* stand whole, and the hand rests over *Testing*.
  await openToTesting(page);
  const over = await inColumnAt(row, statusNames.testing, from.y);
  await page.mouse.move(over.x, over.y, { steps: 6 });
  await expect(headOf(page, statusNames.testing)).toHaveAttribute("data-state", /faded/u);
  const reason = row.getByText(
    t("board.reason-no-change", { key, from: statusNames.open, column: statusNames.testing }),
  );
  // The reason is brought whole into the window, and the hand rests over *Testing* again where it now stands.
  await reason.scrollIntoViewIfNeeded();
  const level = await middleOf(reason);
  const still = await inColumnAt(row, statusNames.testing, level.y);
  await page.mouse.move(still.x, still.y, { steps: 2 });
  await expect(headOf(page, statusNames.testing)).toHaveAttribute("data-state", /faded/u);
  await expect(reason).toBeInViewport({ ratio: 1 });
  // Held, the screen is good in the four themes too: the card in hand keeps the contrast of its words.
  await good(page, "03-a-column-fades-and-says-why");
  // Let go over *In progress*, at the height of the reason, in the window.
  await letGoAt(page, await inColumnAt(row, statusNames.progress, level.y));
  await expect(cellOf(row, statusNames.progress).getByText(key)).toBeVisible();
  await overTheLimit(page, count + 1);
  await expect(partIn(headOf(page, statusNames.progress), "board-head.title")).toHaveAttribute(
    "data-state",
    /over/u,
  );
}

/** On a computer: the drop of a card whose status change asks for a value opens the window of the issue page. */
async function dropThatAsks(page: Page, key: string): Promise<void> {
  await rowUnderTheHeads(page, key);
  const row = rowOf(page, key);
  const from = await takeUp(page, gripOf(page, key));
  await letGoAt(page, await inColumnAt(row, statusNames.progress, from.y));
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
    await rowUnderTheHeads(page, plain);
  } else {
    await moveOnThePhone(page, plain, count);
    // The phone shows one column at a time: the card is shown in *In progress*, where it went.
    await page
      .getByRole("tab", {
        name: t("board.tab", { name: statusNames.progress, count: count + 1 }),
        exact: true,
      })
      .click();
    await cardOf(page, plain).scrollIntoViewIfNeeded();
  }
  expect(await statusOf(plain)).toBe(statusNames.progress);
  await expect(cardOf(page, plain)).toBeInViewport();
  await good(page, "03-the-card-moved");
}
