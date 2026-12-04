import { describe, expect, it } from "vitest";

import { boardOf, builtInBoard } from "./board-options.ts";

describe("plan_06 Only this project is kept with the board the view saves", () => {
  it("is the usual board while the switch is off, and a board of its own once it is on", () => {
    expect(boardOf(builtInBoard)).toEqual({});
    expect(boardOf({ ...builtInBoard, only_this_project: true })).toEqual({
      board: { ...builtInBoard, only_this_project: true },
    });
  });
});
