import { describe, expect, it } from "vitest";

import { documentAddress, nameInAddress } from "./document-address.ts";
import { partsOfAddress, paths } from "./paths.ts";

describe("doc_01 the address of a document", () => {
  it("writes the name in small words joined by dashes, only to read well", () => {
    expect(nameInAddress("Login flow")).toBe("login-flow");
    expect(nameInAddress("  Café: naïve  plan (v2) ")).toBe("cafe-naive-plan-v2");
    expect(nameInAddress("???")).toBe("-");
  });

  it("names the project, the ID and the name, which the routes read back", () => {
    const address = documentAddress("WEB", "K7Q2XA4M", "Login flow");
    expect(address).toBe("/p/WEB/docs/K7Q2XA4M/login-flow");
    expect(partsOfAddress(paths.documentNamed, address)).toEqual({
      project: "WEB",
      document: "K7Q2XA4M",
      name: "login-flow",
    });
  });
});
