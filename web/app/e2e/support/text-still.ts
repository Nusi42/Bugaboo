import type { Page } from "@playwright/test";

/**
 * The first block of the text of a page in each of its forms: read (under the room of the toolbar), in the editor, and
 * as the page stands while the editor loads.
 */
const FIRST_BLOCK = [
  '[data-part="document-page.reading"] [data-part="markdown"] > :first-child',
  '[data-part="markdown.preview"] > :first-child',
].join(", ");

/** How long the frames are looked at after the action: the editor and its toolbar have come by then. */
const SETTLE_MS = 1500;

/** The name of the list of tops the page keeps while it is looked at. */
const TOPS = "__textTops";

/** Whether a value the page gave back is a top or a frame with no text. */
function isTop(value: unknown): value is number | null {
  return value === null || typeof value === "number";
}

/**
 * Where the first block of the text stands in every frame while `action` runs and a moment after (UX §6.4): its top,
 * or `null` in a frame with no text, one entry for each change. Each form of the text is drawn afresh, so it is found
 * anew in every frame; the frames before the text first comes are left out.
 */
export async function textTopsWhile(
  page: Page,
  action: () => Promise<void>,
): Promise<readonly (number | null)[]> {
  await page.evaluate(
    ([selector, name]) => {
      const tops: (number | null)[] = [];
      Reflect.set(window, name, tops);
      const look = () => {
        const block = document.querySelector(selector);
        tops.push(block === null ? null : Math.round(block.getBoundingClientRect().top));
        if (Reflect.get(window, name) === tops) {
          requestAnimationFrame(look);
        }
      };
      requestAnimationFrame(look);
    },
    [FIRST_BLOCK, TOPS] as const,
  );
  await action();
  await page.waitForTimeout(SETTLE_MS);
  const seen: unknown = await page.evaluate((name): unknown => {
    const kept: unknown = Reflect.get(window, name);
    Reflect.set(window, name, null);
    return kept;
  }, TOPS);
  const tops: readonly unknown[] = Array.isArray(seen) ? seen : [];
  const shown = tops.filter((top) => isTop(top)).slice(tops.findIndex((top) => top !== null));
  return shown.filter((top, index) => index === 0 || top !== shown[index - 1]);
}
