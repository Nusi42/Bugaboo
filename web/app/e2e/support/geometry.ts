import { type Locator } from "@playwright/test";

/** Where what the locator shows stands and how big it is, as the browser lays it out; it must be on the screen. */
export async function boxOf(
  shown: Locator,
): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await shown.boundingBox();
  if (box === null) {
    throw new TypeError("The element is not on the screen.");
  }
  return box;
}

/** How far the top of what the locator shows is from the top of the page, in whole pixels. */
export async function topOf(shown: Locator): Promise<number> {
  return Math.round((await boxOf(shown)).y);
}

/** The tops of every element the locator shows, in whole pixels. */
export async function topsOf(shown: Locator): Promise<readonly number[]> {
  return Promise.all((await shown.all()).map((each) => topOf(each)));
}

/**
 * How far the top of what the locator shows is below the foot of the first part named `above` (a
 * bar): not less than nothing when it stands whole under it.
 */
export function gapUnder(shown: Locator, above: string): Promise<number> {
  return shown.evaluate((node, name) => {
    const foot = document.querySelector(`[data-part="${name}"]`)?.getBoundingClientRect().bottom;
    return node.getBoundingClientRect().top - (foot ?? Number.POSITIVE_INFINITY);
  }, above);
}

/** How wide what the locator shows is, in whole pixels. */
export async function widthOf(shown: Locator): Promise<number> {
  return Math.round((await boxOf(shown)).width);
}

/** The middle of what the locator shows, where a pointer takes it. */
export async function middleOf(shown: Locator): Promise<{ x: number; y: number }> {
  const box = await boxOf(shown);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** The words of what the locator shows that are drawn over more than one line: split at a letter or a hyphen. */
export function wordsSplitOverLines(shown: Locator): Promise<readonly string[]> {
  return shown.evaluate((element) => {
    const split: string[] = [];
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      const text = node.textContent ?? "";
      for (const match of text.matchAll(/\S+/gu)) {
        range.setStart(node, match.index);
        range.setEnd(node, match.index + match[0].length);
        if (range.getClientRects().length > 1) {
          split.push(match[0]);
        }
      }
    }
    return split;
  });
}
