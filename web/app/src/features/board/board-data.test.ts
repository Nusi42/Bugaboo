import { describe, expect, it } from "vitest";

import { cardsPerCell, shownBeyond } from "./board-data.ts";

/** A board of one cell holding `count` cards. */
function boardOf(count: number) {
  return { cells: [{ column: 0, row: null, cards: Array.from({ length: count }, () => ({})) }] };
}

describe("plan_06 cards shown by show more stay after a read again", () => {
  it("counts the cards beyond the first page from the board in the cache alone", () => {
    expect(shownBeyond(boardOf(cardsPerCell + 8), { column: 0, row: null })).toBe(8);
  });

  it("counts none for a cell of one page, a cell that is not there, and a board that is not there", () => {
    expect(shownBeyond(boardOf(cardsPerCell), { column: 0, row: null })).toBe(0);
    expect(shownBeyond(boardOf(3), { column: 0, row: null })).toBe(0);
    expect(shownBeyond(boardOf(cardsPerCell + 8), { column: 1, row: null })).toBe(0);
    expect(shownBeyond(undefined, { column: 0, row: null })).toBe(0);
  });
});
