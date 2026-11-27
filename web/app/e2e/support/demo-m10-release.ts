import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { listWord } from "../../src/shared/list-columns.ts";
import {
  chainKey,
  changeAs,
  good,
  type Instance,
  lea,
  releaseDateOf,
  views,
  withoutATimer,
} from "./demo-m10-common.ts";
import { openIssueWithDetails, signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { addDays } from "./person-day.ts";
import { timelineOf } from "./demo-m10-timeline.ts";
import { openWarnings, warningAbout } from "./timeline-people.ts";

// Step 5 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Lea sets *Found in release* 2.4 and
// *Planned for release* 2.5 on a bug of *Website*; the timeline grouped by release shows 2.5 as a
// diamond and warns that the bug ends after its release date.

/** The bug of the step: WEB-142, *Login fails after password reset*. */
const bug = chainKey(142);

/** How many days before and after the release date of 2.5 the bug starts and ends. */
const STARTS_BEFORE = 2;
const ENDS_AFTER = 3;

/** Chooses a release in the picker of a field of releases on the issue page. */
async function choose(page: Page, field: string, name: string): Promise<void> {
  await page.getByRole("button", { name: t("releases.choose-one-for", { field }) }).click();
  await page
    .getByRole("dialog", { name: field })
    .getByRole("button", { name: t("releases.choose-name", { name }) })
    .click();
}

/** The timeline grouped by release shows the release the bug is planned for and warns that the bug ends after it. */
async function theTimelineWarns(page: Page, planned: string): Promise<void> {
  await page.goto(timelineOf(views.project, listWord.plannedForRelease));
  if (layoutOf(page) === "computer") {
    // The release lies some weeks ahead: the zoom of months brings its diamond and the bar into the chart.
    await page
      .getByRole("group", { name: t("timeline.zoom") })
      .getByRole("radio", { name: t("timeline.zoom-month") })
      .check();
    await expect(
      page.locator('[data-part="timeline-release"]', { hasText: planned }),
    ).toBeInViewport();
  } else {
    await expect(
      page.locator('[data-part="timeline-phone.group"]', { hasText: planned }),
    ).toBeVisible();
  }
  const warnings = await openWarnings(page);
  await expect(
    warningAbout(
      warnings,
      t("plan-warning.delay-release", { issue: bug, days: ENDS_AFTER, release: planned }),
    ),
  ).toBeVisible();
}

/** Step 5: a bug found in 2.4 is planned for 2.5, and the timeline warns. */
export async function aBugIsPlannedAndTheTimelineWarns(
  page: Page,
  server: Instance,
): Promise<void> {
  const [foundIn, plannedFor] = views.releases;
  const [found, planned] = [foundIn?.name ?? "", plannedFor?.name ?? ""];
  // The bug has the days of its work: it ends after the release date of 2.5.
  const releaseDate = await releaseDateOf(server, planned);
  await changeAs(server, lea(), bug, {
    start_date: addDays(releaseDate, -STARTS_BEFORE),
    due_date: addDays(releaseDate, ENDS_AFTER),
  });
  await withoutATimer(server, lea());
  await signIn(page, lea());
  await openIssueWithDetails(page, bug);
  const plannedField = t("issue-field.planned-for-release");
  const foundField = t("issue-field.found-in-release");
  await choose(page, plannedField, planned);
  await expect(page.getByRole("dialog", { name: plannedField })).toBeHidden();
  await choose(page, foundField, found);
  await page
    .getByRole("dialog", { name: foundField })
    .getByRole("button", { name: t("common.done") })
    .click();
  await expect(page.getByText(found, { exact: true })).toBeVisible();
  await expect(page.getByText(planned, { exact: true })).toBeVisible();
  await good(page, "05-found-in-and-planned-for");
  await theTimelineWarns(page, planned);
  await good(page, "05-the-timeline-warns");
}
