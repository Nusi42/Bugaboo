import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { dayText, formatCalendarDay } from "../src/shared/format.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { dayFromToday } from "./support/person-day.ts";
import {
  changeButton,
  openReleases,
  prepareReleases,
  releaseIds,
  releases,
  rowOf,
} from "./support/releases.ts";
import { conflictNote } from "./support/saved.ts";

// *Undo* of every change of a release (ISS-08, UX §6): saving the name and the date, marking as released,
// retiring and going back to Planned each offer it, and a change that somebody made since is not
// overwritten without *Use mine*.

test.use({ preparation: { run: prepareReleases } });

const planned = t("release-state.planned");
const released = t("release-state.released");
const retired = t("release-state.retired");

/** The button *Undo* of the offer that stands on the page. */
const undo = t("common.undo");

test("iss_08 every change of a release offers undo: save the name and the date", async ({
  page,
}) => {
  await signIn(page, ada);
  await openReleases(page);
  await expect(rowOf(page, planned, releases.open)).toContainText(
    formatCalendarDay(dayFromToday(20)),
  );
  await changeButton(page, releases.open).click();
  const window = page.getByRole("dialog");
  await window.getByLabel(t("releases.name")).fill("2.5.9");
  await window.getByLabel(t("releases.release-date")).fill(dayText(dayFromToday(44)));
  await window.getByRole("button", { name: t("releases.save") }).click();
  await expect(rowOf(page, planned, "2.5.9")).toContainText(formatCalendarDay(dayFromToday(44)));
  await page.getByRole("button", { name: undo, exact: true }).click();
  await expect(rowOf(page, planned, releases.open)).toContainText(
    formatCalendarDay(dayFromToday(20)),
  );
  await expect(rowOf(page, planned, "2.5.9")).toHaveCount(0);
});

test("iss_08 every change of a release offers undo: mark as released", async ({ page }) => {
  await signIn(page, ada);
  await openReleases(page);
  await changeButton(page, releases.open).click();
  await page.getByRole("button", { name: t("releases.mark-released") }).click();
  await expect(rowOf(page, released, releases.open)).toBeVisible();
  await page.getByRole("button", { name: undo, exact: true }).click();
  await expect(rowOf(page, planned, releases.open)).toBeVisible();
  await expect(rowOf(page, released, releases.open)).toHaveCount(0);
});

test("iss_08 every change of a release offers undo: retire the release", async ({ page }) => {
  await signIn(page, ada);
  await openReleases(page);
  await changeButton(page, releases.open).click();
  await page.getByRole("button", { name: t("releases.retire") }).click();
  await expect(rowOf(page, planned, releases.open)).toHaveCount(0);
  await page.getByRole("button", { name: undo, exact: true }).click();
  await expect(rowOf(page, planned, releases.open)).toBeVisible();
});

test("iss_08 every change of a release offers undo: back to planned", async ({ page }) => {
  await signIn(page, ada);
  await openReleases(page);
  await page.getByRole("button", { name: new RegExp(`^${retired}`, "u") }).click();
  await changeButton(page, releases.retired).click();
  await page.getByRole("button", { name: t("releases.back-to-planned") }).click();
  await expect(rowOf(page, planned, releases.retired)).toBeVisible();
  await page.getByRole("button", { name: undo, exact: true }).click();
  await expect(rowOf(page, planned, releases.retired)).toHaveCount(0);
  await expect(rowOf(page, retired, releases.retired)).toBeVisible();
});

test("iss_08 an undo after a change by somebody else asks and does not overwrite", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  await openReleases(page);
  await changeButton(page, releases.open).click();
  const window = page.getByRole("dialog");
  await window.getByLabel(t("releases.name")).fill("2.5.7");
  await window.getByRole("button", { name: t("releases.save") }).click();
  await expect(rowOf(page, planned, "2.5.7")).toBeVisible();
  // Somebody else gives it a day before the person takes the change back.
  const other = await signInThroughApi(server, ada);
  const list = dataOf(
    await other.client.GET("/api/v1/projects/{project}/releases", {
      params: { path: { project: "WEB" } },
    }),
  );
  const current = list.items.find((item) => item.id === releaseIds.open);
  await other.client.PATCH("/api/v1/projects/{project}/releases/{release}", {
    params: { path: { project: "WEB", release: releaseIds.open } },
    body: { version: Number(current?.version), release_date: dayFromToday(60) },
  });
  await other.dispose();
  await page.getByRole("button", { name: undo, exact: true }).click();
  // The name does not go back before the person says so; then it does, and the other's day stays.
  await expect(conflictNote(page)).toBeVisible();
  await expect(rowOf(page, planned, "2.5.7")).toBeVisible();
  await conflictNote(page).click();
  await expect(rowOf(page, planned, releases.open)).toContainText(
    formatCalendarDay(dayFromToday(60)),
  );
  await expect(rowOf(page, planned, "2.5.7")).toHaveCount(0);
});
