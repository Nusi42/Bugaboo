import { describe, expect, it } from "vitest";

import { isBlank } from "./recording.ts";

/** The pixels of a picture the size of a window of the recordings. */
const PIXELS = 200_000;
/** The pixels of the arrow of the pointer. */
const POINTER = 300;
/** The width of a row of pixels, and the width of the menu in it. */
const ROW = 1280;
const MENU = 260;

type Rgb = readonly [number, number, number];

const background: Rgb = [250, 248, 244];
const black: Rgb = [0, 0, 0];
const menu: Rgb = [240, 236, 230];

/** The bytes of a picture, each pixel red, green, blue and alpha as `color` gives them. */
function picture(color: (pixel: number) => Rgb): Buffer {
  const rgba = Buffer.alloc(PIXELS * 4, 255);
  for (let pixel = 0; pixel < PIXELS; pixel += 1) {
    const [red, green, blue] = color(pixel);
    rgba[pixel * 4] = red;
    rgba[pixel * 4 + 1] = green;
    rgba[pixel * 4 + 2] = blue;
  }
  return rgba;
}

/** The empty page with the pointer on it. */
function emptyPage(pixel: number): Rgb {
  return pixel < POINTER ? black : background;
}

/** A page with the menu beside it. */
function withMenu(pixel: number): Rgb {
  return pixel % ROW < MENU ? menu : background;
}

describe("a picture of a recording", () => {
  it("is an empty page when nearly all of it is the background, the pointer on it", () => {
    expect(isBlank(picture(emptyPage))).toBe(true);
  });

  it("is not an empty page when it shows a menu beside the page", () => {
    expect(isBlank(picture(withMenu))).toBe(false);
  });
});
