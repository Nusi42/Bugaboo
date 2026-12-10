import { type Page } from "@playwright/test";

/** Waits until the browser has drawn what just changed: two frames, not a guess of time. */
export async function drawn(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((done) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            done();
          });
        });
      }),
  );
}

/** Where an element stands on the page, from the top left, in pixels. */
export interface Place {
  readonly x: number;
  readonly y: number;
}

/** The mark on the page that tells the recording of `placesWhile` to end. */
const DONE_MARK = "data-places-done";

/**
 * Where the element that `selector` finds stands in every frame the browser draws while `act` runs, from the first frame
 * in which it is shown: a frame where it is missing, hidden or wholly clear is not seen by a person. With `gaps`, such a
 * frame after the first is kept as `null`; without, it is left out.
 */
async function framesWhile(
  page: Page,
  selector: string,
  act: () => Promise<void>,
  gaps: boolean,
): Promise<readonly (Place | null)[]> {
  const recorded = page.evaluate(
    ([chosen, mark, keepGaps]) =>
      new Promise<(Place | null)[]>((done) => {
        const places: (Place | null)[] = [];
        const note = (): void => {
          const box = document.querySelector(chosen);
          const look = box === null ? undefined : getComputedStyle(box);
          if (box !== null && look?.visibility !== "hidden" && look?.opacity !== "0") {
            const { x, y } = box.getBoundingClientRect();
            places.push({ x, y });
          } else if (keepGaps && places.length > 0) {
            places.push(null);
          }
          if (document.documentElement.hasAttribute(mark)) {
            document.documentElement.removeAttribute(mark);
            done(places);
          } else {
            requestAnimationFrame(note);
          }
        };
        requestAnimationFrame(note);
      }),
    [selector, DONE_MARK, gaps] as const,
  );
  await act();
  await drawn(page);
  await page.evaluate((mark) => {
    document.documentElement.setAttribute(mark, "");
  }, DONE_MARK);
  return recorded;
}

/**
 * Where the element that `selector` finds stands in every frame in which it is shown while `act` runs (see
 * `framesWhile`). A box that stands still has one place; one that jumps while its content arrives has more.
 */
export async function placesWhile(
  page: Page,
  selector: string,
  act: () => Promise<void>,
): Promise<readonly Place[]> {
  const places = await framesWhile(page, selector, act, false);
  return places.filter((place) => place !== null);
}

/**
 * The same as `placesWhile`, with `null` for each frame after the first in which the element is not shown: a thing that
 * is drawn afresh (found anew by `selector` in every frame) and gone for a frame is caught too.
 */
export function placesWithGapsWhile(
  page: Page,
  selector: string,
  act: () => Promise<void>,
): Promise<readonly (Place | null)[]> {
  return framesWhile(page, selector, act, true);
}
