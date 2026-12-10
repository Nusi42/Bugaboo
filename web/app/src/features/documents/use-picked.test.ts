import { describe, expect, it } from "vitest";

import { stillPicked } from "./use-picked.ts";

describe("stillPicked", () => {
  it("keeps the picks of versions the list still holds, in the order they were made", () => {
    expect(stillPicked([3, 1], [1, 2, 3])).toEqual([3, 1]);
  });

  it("drops the pick of a version the list no longer holds", () => {
    expect(stillPicked([1, 2], [2, 3])).toEqual([2]);
  });

  it("drops every pick when the list is another document with other numbers", () => {
    expect(stillPicked([4, 5], [1, 2, 3])).toEqual([]);
  });

  it("picks nothing from a list that is empty", () => {
    expect(stillPicked([1], [])).toEqual([]);
  });
});
