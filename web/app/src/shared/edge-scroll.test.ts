import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { edgeStep } from "./edge-scroll.ts";

/** A box of the page from 100 to 500 pixels down; the window is taller than that. */
const box = { top: 100, bottom: 500 };

beforeEach(() => {
  // A window of 800 pixels, and the size of a control the page measures from its style: 36 pixels.
  vi.stubGlobal("window", { innerHeight: 800 });
  vi.stubGlobal("document", { documentElement: {} });
  vi.stubGlobal("getComputedStyle", () => ({ getPropertyValue: () => "36px" }));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("plan_09 a drag resting at the edge of a box scrolls it", () => {
  it("steps down near the bottom edge and up near the top edge, and not in the middle", () => {
    expect(edgeStep(box, 495)).toBeGreaterThan(0);
    expect(edgeStep(box, 105)).toBeLessThan(0);
    expect(edgeStep(box, 300)).toBe(0);
  });

  it("steps by the same amount at either edge", () => {
    expect(edgeStep(box, 495)).toBe(-edgeStep(box, 105));
  });
});
