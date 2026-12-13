import { expect, type Page } from "@playwright/test";

import { type ShownAs } from "../../src/shared/list-view.ts";
import { paths } from "../../src/shared/paths.ts";
import { expectAllRead } from "../support/checks.ts";
import { signIn } from "../support/flows.ts";
import { drawn } from "../support/frames.ts";
import { partIn } from "../support/parts.ts";
import { sampleAdministrator } from "../support/sample.ts";
import { fixedSearch, picturedAt } from "./clock.ts";

// Where the pictures of the views open (architecture §11, *Visual tests*).

/** The address of a view of the fixed search. */
export function viewOf(kind: ShownAs): string {
  return `${paths.search}?s=${encodeURIComponent(fixedSearch)}&show=${kind}`;
}

/** Where a picture opens, and what brings the part it shows into the window once the page is read. */
export interface Opening {
  readonly address: () => string;
  readonly settle?: (page: Page) => Promise<void>;
}

/**
 * The month scrolled to the weeks the issues are due in: the sample ends on its last day, and the plan of its goal is
 * due in the weeks after it, which a month opened at its first week leaves below the window. The day of the first
 * issue of the month stands at the top of the box. A phone lists the days from today and has no month to scroll.
 */
export async function monthAtItsIssues(page: Page): Promise<void> {
  const day = partIn(page, "calendar-day").filter({
    has: partIn(page, "calendar-item"),
  });
  if ((await day.count()) === 0) {
    return;
  }
  await day.first().evaluate((cell) => {
    cell.scrollIntoView({ block: "start" });
  });
}

/** Opens a picture's page at the fixed moment and waits until everything on it is read and drawn. */
export async function open(page: Page, opening: Opening): Promise<void> {
  await page.clock.setFixedTime(picturedAt());
  await signIn(page, sampleAdministrator("fixed"));
  await page.goto(opening.address());
  await expectAllRead(page);
  await expect(page.locator("main")).toBeVisible();
  await page.waitForLoadState("networkidle");
  await opening.settle?.(page);
  await drawn(page);
}
