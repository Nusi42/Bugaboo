import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { issueAddress } from "../../src/shared/paths.ts";
import { signInThroughApi } from "./accounts.ts";
import {
  ana,
  ben,
  chainKey,
  good,
  keyOfTitle,
  type Instance,
  views,
  withoutATimer,
} from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import {
  cardKeys,
  cardOf,
  chainPanel,
  chainLead,
  chainSentence,
  kindWords,
  mapList,
  openMap,
} from "./relation-map.ts";

/** How long a step of the demo may take, for the file of the demo. */
export { STEP_TIMEOUT_MS } from "./demo-m10-common.ts";

// Steps 1 and 2 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Ana walks the blocking chain of UX
// design §4.15 on the relation map, and Ben's map has nothing of an issue he may not see.

/** The issues of the chain the step walks, by their counting numbers in the plan of the sample. */
const start = chainKey(142);
const notes = chainKey(147);
const timesheet = chainKey(148);

/** What a blocked issue reads of the issue that blocks it. */
const BLOCKED_BY = "is blocked by";

/** The row of `last` in the list, which tells its chain from `first` over WEB-147. */
function chainRow(page: Page, first: string, last: string) {
  return mapList(page)
    .getByRole("row")
    .filter({ hasText: chainLead(first, kindWords.blocks, notes, BLOCKED_BY) })
    .filter({
      has: page.getByRole("button", {
        name: t("relation-map.start-from-key", { key: last }),
        exact: true,
      }),
    });
}

/** Opens the relation map from the issue page, with *Show relation map* under *More*. */
async function showRelationMap(page: Page, key: string): Promise<void> {
  await page.goto(issueAddress(key));
  await page
    .getByRole("button", { name: t("issues.more"), exact: true })
    .first()
    .click();
  await page
    .getByRole("dialog", { name: t("issues.more") })
    .getByRole("button", { name: t("relation-map.show"), exact: true })
    .click();
  await expect(
    page.getByRole("heading", { name: t("relation-map.title", { key }), level: 1 }),
  ).toBeVisible();
}

/** On a computer: she points at WEB-148, sees its chain, clicks it and reads the chain; *Start from here*. */
async function walkThePicture(page: Page): Promise<void> {
  // The narrow menu and *Fit* give the map the room for the chain from its start, WEB-142, two steps
  // across to WEB-148; the start is brought into view, and the end stands with it.
  await page.getByRole("button", { name: t("shell.narrow"), exact: true }).click();
  await page.getByRole("button", { name: t("relation-map.fit"), exact: true }).click();
  await cardOf(page, start).scrollIntoViewIfNeeded();
  await expect(cardOf(page, start)).toBeInViewport({ ratio: 1 });
  await expect(cardOf(page, timesheet)).toBeInViewport({ ratio: 1 });
  await cardOf(page, timesheet).hover();
  await expect(cardOf(page, notes)).toHaveAttribute("data-state", /\bon-chain\b/u);
  await expect(cardOf(page, start)).toHaveAttribute("data-state", /\bon-chain\b/u);
  await cardOf(page, timesheet).click();
  const panel = chainPanel(page, timesheet);
  await expect(panel).toContainText(
    chainSentence(start, kindWords.blocks, notes, BLOCKED_BY, timesheet),
  );
  await good(page, "01-the-chain-of-web-148");
  await page.getByRole("button", { name: t("shell.widen"), exact: true }).click();
  await panel.getByRole("button", { name: t("relation-map.start-from-here"), exact: true }).click();
}

/** On a phone, which starts with the list: the row of WEB-148 tells its chain; *Start from here* on it. */
async function walkTheList(page: Page): Promise<void> {
  const row = chainRow(page, start, timesheet);
  await row.scrollIntoViewIfNeeded();
  await expect(row).toBeVisible();
  await good(page, "01-the-chain-of-web-148");
  await row
    .getByRole("button", { name: t("relation-map.start-from-key", { key: timesheet }) })
    .click();
}

/** Step 1: Ana walks a blocking chain on the relation map. */
export async function anaWalksABlockingChain(page: Page, server: Instance): Promise<void> {
  await withoutATimer(server, ana());
  await signIn(page, ana());
  await showRelationMap(page, start);
  await (layoutOf(page) === "computer" ? walkThePicture(page) : walkTheList(page));
  await expect(
    page.getByRole("heading", { name: t("relation-map.title", { key: timesheet }), level: 1 }),
  ).toBeVisible();
  // *Show as list* tells the same chains as sentences, from the new start.
  if (layoutOf(page) === "computer") {
    await page.getByRole("radio", { name: t("relation-map.list"), exact: true }).check();
  }
  await expect(chainRow(page, timesheet, start)).toBeVisible();
  await good(page, "01-the-chains-as-sentences");
}

/** Step 2: Ben's map of an issue of his has no line, no gap and no count of the issue he may not see. */
export async function bensMapShowsNoHiddenChain(page: Page, server: Instance): Promise<void> {
  const [first, hidden, last] = views.hidden.titles;
  const session = await signInThroughApi(server, ben());
  const before = await keyOfTitle(session, views.hidden.project, first ?? "");
  const after = await keyOfTitle(session, views.hidden.project, last ?? "");
  await session.dispose();
  await withoutATimer(server, ben());
  await signIn(page, ben());
  await openMap(page, before);
  if (layoutOf(page) !== "computer") {
    await page
      .getByRole("button", { name: t("relation-map.show-as-picture"), exact: true })
      .click();
  }
  await expect(cardOf(page, before)).toBeVisible();
  expect(await cardKeys(page)).toStrictEqual([before]);
  await expect(page.locator('[data-part="map-lines"] [data-part="map-line"]')).toHaveCount(0);
  await expect(page.locator('[data-part="map-label"]')).toHaveCount(0);
  await expect(page.getByText(t("relation-map.nothing", { key: before }))).toBeVisible();
  await expect(page.getByText(after)).toHaveCount(0);
  await expect(page.getByText(hidden ?? "")).toHaveCount(0);
  await good(page, "02-bens-map");
}
