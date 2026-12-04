import { t } from "@bugaboo/messages";
import { expect, type Locator } from "@playwright/test";

import type { signInThroughApi } from "./accounts.ts";
import { createTask, untilSearchFinds } from "./dashboard-issues.ts";
import { boxOf } from "./geometry.ts";
import { boxOnScreen } from "./dashboards.ts";
import type { openHome } from "./home-boxes.ts";
import { expectStill, landmarkOf, movementWhile } from "./movement.ts";
import { readEverythingAgain } from "./read-again.ts";
import { inOrder } from "./sequence.ts";

export { dashboardAddress } from "./dashboard-issues.ts";

// The scenes of the tests of a box held at its span (CFG-03, M10-F131): the issues a box reads and the one under it keeps.

/** *Show all* at the foot of a box. */
export function showAllOf(box: Locator): Locator {
  return box.getByRole("link", { name: t("dashboards.show-all-of", { title: held }) });
}

export type Admin = Awaited<ReturnType<typeof signInThroughApi>>;

export const held = "Held issues";
export const under = "Under it";

/** The words of the titles of a scene: what the held box reads and grows, and what the box under it reads and keeps. */
export interface Scene {
  readonly grows: string;
  readonly keeps: string;
}

/** The scene of the dashboard and the one of *Home* (the issues of the first stay on the server for the second). */
export const onDashboard: Scene = { grows: "Held", keeps: "Constant" };
export const onHome: Scene = { grows: "Homed", keeps: "Steady" };

/** The search that finds the issues of a word. */
export function searchOf(word: string): string {
  return `title contains ${word}`;
}

/** The titles of the issues the held box reads: the word and a number. */
export function titlesOf(scene: Scene): RegExp {
  return new RegExp(String.raw`^${scene.grows} \d+$`, "u");
}

/** Makes the two issues the box under it keeps, and waits until the search finds them. */
export async function keptIssues(admin: Admin, scene: Scene): Promise<void> {
  await createTask(admin, `${scene.keeps} 1`);
  await createTask(admin, `${scene.keeps} 2`);
  await untilSearchFinds(admin, searchOf(scene.keeps), 2);
}

/** Makes the tasks `Held 1` … `Held n` after the first `from`, and waits until the search finds them. */
export async function moreHeld(
  admin: Admin,
  scene: Scene,
  from: number,
  to: number,
): Promise<void> {
  await inOrder(
    Array.from(
      { length: to - from },
      (_, at) => () => createTask(admin, `${scene.grows} ${String(from + at + 1)}`),
    ),
  );
  await untilSearchFinds(admin, searchOf(scene.grows), to);
}

/** The box and the one under it stand still while the page reads again, though the box now holds more. */
export async function expectHeld(
  page: Parameters<typeof openHome>[0],
  scene: Scene,
): Promise<void> {
  const box = boxOnScreen(page, held);
  const lines = box.getByText(titlesOf(scene));
  await expect(lines).toHaveCount(2);
  const showAll = showAllOf(box);
  await expect(showAll).toHaveCount(0);
  // The box under it reads other issues, which stay the same: it is what must not move. The new rows come into the
  // held box above its old ones, which is a change inside it; its own size is held to what it was below.
  const landmarks = [
    await landmarkOf(box, "held box"),
    await landmarkOf(boxOnScreen(page, under), "box under it"),
  ];
  const before = await Promise.all([boxOf(box), boxOf(boxOnScreen(page, under))]);
  const reading = await movementWhile(page, landmarks, () => readEverythingAgain(page));
  expectStill(reading, { grows: ["held box"] });
  // The box did not grow, so the one under it stands where it stood.
  expect(await Promise.all([boxOf(box), boxOf(boxOnScreen(page, under))])).toEqual(before);
  await expect(showAll).toBeVisible();
}
