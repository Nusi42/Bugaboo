import type { Schema } from "@bugaboo/api-client";
import { describe, expect, it } from "vitest";

import { restrictionOf } from "./restriction.ts";
import { trashed } from "./trash.ts";
import type { DocumentShown } from "./documents.ts";

/** The part of a document that a restriction is read from. */
function restricted(
  own?: Schema<"DocumentRestrictionBody">["own"],
): Pick<DocumentShown, "restriction"> {
  return {
    restriction: {
      restricted_above: false,
      restricted: own !== undefined,
      may_restrict: true,
      ...(own === undefined ? {} : { own }),
    },
  };
}

describe("the restriction a folder or document has of its own", () => {
  it("names the groups and whether AI is kept out", () => {
    const groups = [
      { id: "g1", name: "Design" },
      { id: "g2", name: "Leads" },
    ];
    expect(restrictionOf(restricted({ groups, kept_from_ai: true }))).toEqual({
      groups: ["g1", "g2"],
      keptFromAi: true,
    });
  });

  it("is no restriction when there is none, or when the reader is not told the groups", () => {
    expect(restrictionOf(restricted())).toEqual({ groups: [], keptFromAi: false });
    expect(restrictionOf(restricted({ kept_from_ai: false }))).toEqual({
      groups: [],
      keptFromAi: false,
    });
  });
});

describe("a row of the trash", () => {
  it("is made of an entry that has an address and a name", () => {
    expect(trashed({ id: "K7Q2X", name: "Specs", kind: "folder" })?.name).toBe("Specs");
  });

  it("is no row for an entry the server left without them", () => {
    expect(trashed({ name: "Specs" })).toBeUndefined();
    expect(trashed({ id: "K7Q2X", name: null })).toBeUndefined();
  });
});
