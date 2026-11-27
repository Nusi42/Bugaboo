import { type Browser, expect, type Page } from "@playwright/test";

import { savedSearchAddress } from "../../src/shared/paths.ts";
import { ada, signInThroughApi, type Instance } from "./accounts.ts";
import { boardOn, cardOf, columnOf, statusNames } from "./board.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { changeUntilKept, crowdOfTen, sessionAt, signedIn } from "./crowd-plan.ts";
import { ben, statusKeyOf, viewIds, viewIssues } from "./crowd-views.ts";
import { conflictNote, keepTheirs } from "./saved.ts";
import { inOrder } from "./sequence.ts";

// Ten people drag cards on one board (architecture §11, PLAN-06): two people drop the same card on
// two columns, and the ten drop cards at the same moments. The rules (the board shows the last
// status that was kept, a drop that came second is told whose change came first) are judged by
// `bb-load-check` (crates/bb-load-check/src/views.rs) and the test of the server
// `plan_06_ten_people_drag_cards_and_no_status_is_lost`.

/** The names of the columns of the statuses the cards are dropped on, by the key of the status. */
export const columnNames: Readonly<Record<string, string>> = {
  open: statusNames.open,
  "in-progress": statusNames.progress,
  done: statusNames.done,
};

/** Opens the shared board of WEB and waits for its first card. */
export async function openViewsBoard(page: Page, key: string): Promise<void> {
  await page.goto(savedSearchAddress(viewIds.board));
  await expect(boardOn(page)).toBeVisible();
  await expect(cardOf(page, key)).toBeVisible();
}

/** The columns of the board in their order. */
const columnOrder: readonly string[] = [statusNames.open, statusNames.progress, statusNames.done];

/**
 * Drops a card of *Open* on a column by the keys of the card, as a person does with a board taller
 * than the screen: Space picks it up, the arrows choose the column and Enter drops it.
 */
export async function dropOn(page: Page, key: string, column: string): Promise<void> {
  await cardOf(page, key).getByRole("link").focus();
  await page.keyboard.press("Space");
  await inOrder(
    Array.from(
      { length: columnOrder.indexOf(column) },
      () => () => page.keyboard.press("ArrowRight"),
    ),
  );
  await page.keyboard.press("Enter");
}

/** The card is in the column on the screen. */
export async function expectInColumn(page: Page, key: string, column: string): Promise<void> {
  await expect(columnOf(page, column).getByText(key, { exact: true })).toBeVisible();
}

/** Two people drop one card on two columns, then ten people drop cards at the same moments. */
export async function tenPeopleDragCards(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const [first = "", ...cards] = viewIssues.cards;
  const page = await signedInPage(browser, server, ada, look);
  await openViewsBoard(page, first);
  // Ben drops the card on *Done* after Ada's board read it; Ada drops it on *In progress*, is told
  // of Ben's change and uses hers.
  const benSession = await signInThroughApi(server, ben);
  expect((await changeUntilKept(benSession, first, { status: "done" })).answer).toBe("kept");
  await dropOn(page, first, statusNames.progress);
  await expect(keepTheirs(page, ben.name)).toBeVisible();
  await conflictNote(page).click();
  await expectInColumn(page, first, statusNames.progress);
  expect(await statusKeyOf(benSession, first)).toBe("in-progress");
  // The ten drop cards at the same moments, two to a card: whoever came second sends theirs again.
  const sessions = await signedIn(server, crowdOfTen);
  const target = (at: number) => (at < cards.length ? "done" : "in-progress");
  const landed = await Promise.all(
    sessions.map((session, at) =>
      changeUntilKept(session, cards[at % cards.length] ?? "", { status: target(at) }),
    ),
  );
  expect(landed.map((each) => each.answer)).toEqual(landed.map(() => "kept"));
  // Each card has the status of the drop that was kept last, and the board shows it there.
  const last = cards.map((_, at) => {
    const [one, two] = [landed[at]?.version ?? 0, landed[at + cards.length]?.version ?? 0];
    return one > two ? target(at) : target(at + cards.length);
  });
  const reader = sessionAt(sessions, 0);
  expect(await Promise.all(cards.map((key) => statusKeyOf(reader, key)))).toEqual(last);
  await page.reload();
  await expect(boardOn(page)).toBeVisible();
  await Promise.all(
    cards.map((key, at) => expectInColumn(page, key, columnNames[last[at] ?? ""] ?? "")),
  );
  await Promise.all([
    ...sessions.map((session) => session.dispose()),
    benSession.dispose(),
    page.context().close(),
  ]);
}
