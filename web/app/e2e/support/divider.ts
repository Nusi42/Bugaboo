import { expect, type Locator, type Page } from "@playwright/test";

import { inEveryLook } from "./checks.ts";

// A line between two parts of a window can be seen: it differs from what is behind it by more than a hair, in every theme.

/** The least ratio between the light of the line and of what is behind it, in the sense of WCAG, for a line to be seen. */
const LEAST_RATIO = 1.3;

/** The red, green, blue and opacity of a computed color. */
function parse(text: string): readonly [number, number, number, number] {
  const numbers = text.match(/[\d.]+/gu)?.map(Number) ?? [0, 0, 0, 0];
  return [numbers[0] ?? 0, numbers[1] ?? 0, numbers[2] ?? 0, numbers[3] ?? 1];
}

/** The light of one channel of a color, from 0 to 1. */
function channel(value: number): number {
  const unit = value / 255;
  return unit <= 0.039_28 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4;
}

/** The light of a color, from 0 to 1. */
function light(color: readonly number[]): number {
  return (
    0.2126 * channel(color[0] ?? 0) +
    0.7152 * channel(color[1] ?? 0) +
    0.0722 * channel(color[2] ?? 0)
  );
}

/** The ratio of the light of two colors, the lighter over the darker, in the sense of WCAG. */
function ratio(one: number, other: number): number {
  const [high, low] = one > other ? [one, other] : [other, one];
  return (high + 0.05) / (low + 0.05);
}

/** The line over `part` is told from what is behind it (the nearest background that is drawn) in each of the four themes. */
export function expectDividerSeenInEveryTheme(page: Page, part: Locator): Promise<void> {
  return inEveryLook(page, async () => {
    const drawn = await part.evaluate((element) => {
      const backgrounds: string[] = [];
      for (let next: Element | null = element; next !== null; next = next.parentElement) {
        backgrounds.push(getComputedStyle(next).backgroundColor);
      }
      return { line: getComputedStyle(element).borderTopColor, backgrounds };
    });
    const behind = drawn.backgrounds.map(parse).find((color) => color[3] > 0) ?? [0, 0, 0, 1];
    expect(ratio(light(parse(drawn.line)), light(behind))).toBeGreaterThan(LEAST_RATIO);
  });
}
