import { describe, expect, it } from "vitest";

import { withProjectShortName } from "./project-address.ts";

describe("prj_02 an old short name of a project in an address", () => {
  it("is replaced and the rest of the address is kept", () => {
    expect(withProjectShortName("/p/OLD/docs/K7Q2XA4M/login-flow?x=1", "NEW")).toBe(
      "/p/NEW/docs/K7Q2XA4M/login-flow?x=1",
    );
    expect(withProjectShortName("/p/OLD", "NEW")).toBe("/p/NEW");
    expect(withProjectShortName("/p/OLD/settings/roles", "NEW")).toBe("/p/NEW/settings/roles");
  });

  it("leaves an address outside a project as it is", () => {
    expect(withProjectShortName("/issues/WEB-1", "NEW")).toBe("/issues/WEB-1");
  });
});
