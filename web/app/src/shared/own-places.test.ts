import { describe, expect, it } from "vitest";

import { ownPlaces } from "./own-places.ts";
import { paths } from "./paths.ts";

/** The icon of the place at `path` in My settings. */
function iconAt(path: string): string | undefined {
  return ownPlaces.find((place) => place.path === path)?.icon;
}

describe("the places of My settings", () => {
  it("give Connect an AI app an icon of its own, not that of Connected apps", () => {
    expect(iconAt(paths.connectAiApp)).toBeDefined();
    expect(iconAt(paths.connectAiApp)).not.toBe(iconAt(paths.connectedApps));
  });
});
