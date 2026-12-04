import { dataOf } from "@bugaboo/api-client";
import type { Page } from "@playwright/test";

import { bodyOf } from "../../src/shared/box-body.ts";
import { homeStartOf } from "../../src/shared/home-start.ts";
import { paths } from "../../src/shared/paths.ts";
import type { ApiSession } from "./api.ts";
import type { FirstMove } from "./first-read.ts";
import { layoutOf } from "./layout.ts";

// The boxes *Home* starts with (ADR-0050, decision 6): a computer shows the timer in its sidebar, so a *Home* first
// opened there starts without *My timer*; a phone and a tablet start with it.

/** Opens *Home*. */
export async function openHome(page: Page): Promise<void> {
  await page.goto(paths.home);
}

/** The title of *My timer* as many times as a *Home* first opened on this page starts with it: none on a computer. */
export function timersOnHome(page: Page, title: string): readonly string[] {
  return homeStartOf(layoutOf(page)) === "with-timer" ? [title] : [];
}

/** The titles of the boxes of *Home* of the session's person, in their order. */
export async function homeTitles(api: ApiSession): Promise<readonly string[]> {
  return dataOf(await api.client.GET("/api/v1/dashboards/home")).boxes.map((box) => box.title);
}

/**
 * Gives *Home* of the session's person the box *My timer*, as a *Home* first opened on a phone has it: one that started
 * on a computer gets the box under its others, as the person would add it, and keeps it.
 */
export async function homeWithTimer(api: ApiSession): Promise<void> {
  const home = dataOf(
    await api.client.GET("/api/v1/dashboards/home", { params: { query: { start: "with-timer" } } }),
  );
  if (home.boxes.some((box) => box.kind === "my-timer")) {
    return;
  }
  const ready = dataOf(await api.client.GET("/api/v1/dashboards/ready-made-boxes"));
  const timer = ready.boxes.find((each) => each.which === "my-timer")?.box;
  if (timer === undefined) {
    throw new TypeError("There is no ready-made box my-timer.");
  }
  const below = Math.max(0, ...home.boxes.map((box) => box.row + box.height));
  dataOf(
    await api.client.PATCH("/api/v1/dashboards/{dashboard}", {
      params: { path: { dashboard: home.id } },
      body: {
        version: home.version,
        boxes: [...home.boxes.map(bodyOf), { ...bodyOf(timer), id: null, column: 0, row: below }],
      },
    }),
  );
}

/**
 * The moves of a first read of *Home* that happen above the bar of a phone: the bar shows how many notifications are
 * unread when that read answers, which is not the grid.
 */
export async function movesAboveTheBar(
  page: Page,
  moves: readonly FirstMove[],
): Promise<readonly FirstMove[]> {
  const top = await page.evaluate(
    () => document.querySelector('[data-part="bottom-bar"]')?.getBoundingClientRect().y ?? Infinity,
  );
  return moves.filter((move) => move.from.y < top);
}
