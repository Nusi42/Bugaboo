import { describe, expect, it } from "vitest";

import { shownBy, type Box } from "./dashboards.ts";

/** A box of search results as a dashboard keeps it; only what `shownBy` reads matters. */
const box: Box = {
  id: "b1",
  kind: "search-results",
  title: "Open",
  column: 0,
  row: 0,
  width: 6,
  height: 3,
  by: null,
  shape: null,
  span: null,
  saved_search: null,
  search_text: "status is Open",
};

describe("cfg_03 a box is held anew only when it shows something else", () => {
  it("is the same for a box that only moves or is renamed", () => {
    expect(shownBy({ ...box, column: 6, row: 4, title: "Other" })).toBe(shownBy(box));
  });

  it("changes with what the box reads, how it draws it and how big it is", () => {
    const same = shownBy(box);
    expect(shownBy({ ...box, search_text: "status is Done" })).not.toBe(same);
    expect(shownBy({ ...box, kind: "numbers-and-chart", by: "status" })).not.toBe(same);
    expect(shownBy({ ...box, width: 12 })).not.toBe(same);
    expect(shownBy({ ...box, height: 5 })).not.toBe(same);
  });
});
