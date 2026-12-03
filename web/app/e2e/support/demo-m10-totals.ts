import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { dashboardAddress } from "../../src/shared/places.ts";
import { signInThroughApi } from "./accounts.ts";
import { dashboardOf } from "./dashboards.ts";
import { type Instance } from "./demo-m10-common.ts";
import { type SamplePerson } from "./sample.ts";
import { inOrder } from "./sequence.ts";

// The totals of a box of the exit demo of M10 against the grouped list of the same search
// (`demo-m10-dashboard.ts`, QRY-08: a box says what the grouped list says).

/** The search text of a box of the dashboard at `address`, by its title, as the person reads the dashboard. */
export async function dashboardNamed(
  server: Instance,
  person: SamplePerson,
  address: string,
  title: string,
): Promise<string> {
  const session = await signInThroughApi(server, person);
  const id = new URL(address).pathname.split("/").at(-1) ?? "";
  const dashboard = await dashboardOf(session, id);
  await session.dispose();
  for (const box of dashboard.boxes) {
    if (box.title === title) {
      return box.search_text ?? "";
    }
  }
  throw new RangeError(`The dashboard has no box ${title}.`);
}

/** The number at the end of the text of a cell of the table of a box, written with or without group separators. */
function countIn(text: string): number {
  const written = /(\d[\d\s.,']*)$/u.exec(text.trim())?.[1] ?? "";
  return written === "" ? Number.NaN : Number(written.replaceAll(/\D/gu, ""));
}

/**
 * The groups of the table of a box (shown as a table) and their counts, then each as a group of the list of the same
 * search in `project`: a dashboard shared with one project reads its boxes in that project and the projects inside
 * it, as the list of the project does.
 */
export async function totalsMatchTheGroupedList(
  page: Page,
  box: Locator,
  searchText: string,
  project: string,
): Promise<void> {
  await expect(box.getByRole("rowheader").first()).toBeVisible();
  const groups = await box.getByRole("rowheader").allInnerTexts();
  const counts = (await box.getByRole("cell").allInnerTexts()).map((text) => countIn(text));
  expect(groups.length).toBeGreaterThan(0);
  expect(counts).toHaveLength(groups.length);
  await page.goto(`/p/${project}/issues?s=${encodeURIComponent(searchText)}&group=priority`);
  // The list draws the rows it shows: each group is folded once read, so the next one comes up.
  await inOrder(
    groups.map((group, at) => async () => {
      const row = page.getByRole("row", {
        name: t("issues.group-open", { group: group.trim(), count: counts[at] ?? 0 }),
      });
      await expect(row).toBeVisible();
      await row.click();
    }),
  );
}

/** The address of a dashboard the person made, by its name. */
export async function dashboardAddressNamed(
  server: Instance,
  person: SamplePerson,
  name: string,
): Promise<string> {
  const session = await signInThroughApi(server, person);
  const mine = dataOf(await session.client.GET("/api/v1/dashboards"));
  await session.dispose();
  for (const dashboard of mine.items) {
    if (dashboard.name === name && dashboard.mine) {
      return dashboardAddress(dashboard.id);
    }
  }
  throw new RangeError(`No dashboard is called ${name}.`);
}
