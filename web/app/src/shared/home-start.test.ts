import { describe, expect, it } from "vitest";

import { homeStartOf } from "./home-start.ts";

describe("cfg_03 Home starts without My timer only where the sidebar shows the timer", () => {
  it("leaves the timer out on a computer and keeps it on a phone and a tablet", () => {
    expect(homeStartOf("computer")).toBe("without-timer");
    expect(homeStartOf("tablet")).toBe("with-timer");
    expect(homeStartOf("phone")).toBe("with-timer");
  });
});
