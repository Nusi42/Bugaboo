import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

// How many items the sidebar marks as the place the person is at, in every frame (UX §4.3, §6.4): once the projects are
// drawn (the section holds a link and is out of its reading hold), one item is marked in each frame, never two and never none, also while the window folds and unfolds the pins.

/** Starts counting the marked items of the menu in every frame, in this page and in every page it goes to next. */
export async function startCountingMarked(page: Page): Promise<void> {
  await page.addInitScript((projects: string) => {
    const counts: number[] = [];
    Object.assign(window, { markedCounts: counts });
    const tick = (): void => {
      const menu = document.querySelector('[data-part="sidebar"]');
      const drawn = menu?.querySelector(`section[aria-label="${projects}"] a`);
      // The sections stand in a reading hold that keeps them out of sight until all their reads are in.
      const held = menu?.querySelector('[data-part="reading-hold"][data-state~="held"]');
      if (menu !== null && drawn !== null && drawn !== undefined && held === null) {
        const marked = menu.querySelectorAll("[aria-current]").length;
        counts.push(marked);
        if (marked !== 1) {
          const sections = [...menu.querySelectorAll("section")].map(
            (each) =>
              `${each.getAttribute("aria-label")}:${each.querySelectorAll("a, button").length}`,
          );
          const before: unknown = Reflect.get(window, "markedWhy");
          const earlier: readonly unknown[] = Array.isArray(before) ? before : [];
          Object.assign(window, { markedWhy: [...earlier, sections.join(" ")] });
        }
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }, t("projects.heading"));
}

/** The counts of marked items so far, one for each frame that drew the projects. */
export function markedCounts(page: Page): Promise<readonly number[]> {
  return page.evaluate(() => {
    const counts: unknown = Reflect.get(window, "markedCounts");
    return Array.isArray(counts)
      ? counts.filter((each): each is number => typeof each === "number")
      : [];
  });
}

/** Fails when some frame drew more or fewer than one marked item, and when no frame drew any. */
export async function expectOneMarkedInEveryFrame(page: Page): Promise<void> {
  const counts = await markedCounts(page);
  expect(counts.length).toBeGreaterThan(0);
  expect(
    counts.filter((count) => count !== 1),
    (await markedWhy(page)).join(" | "),
  ).toEqual([]);
}

/** What the menu held in the frames that did not mark one item, for the message of a failure. */
export function markedWhy(page: Page): Promise<readonly string[]> {
  return page.evaluate(() => {
    const why: unknown = Reflect.get(window, "markedWhy");
    return Array.isArray(why) ? why.filter((each): each is string => typeof each === "string") : [];
  });
}
