import { describe, expect, it } from "vitest";

import { toolName } from "./tool-names.ts";
import { tools, toolsInOrder } from "./tools.ts";

describe("the buttons of the toolbar", () => {
  it("doc_01 every name has exactly one tool and every tool one name", () => {
    const names = Object.values(toolName);
    for (const name of names) {
      expect(tools.filter((tool) => tool.name === name)).toHaveLength(1);
    }
    expect(tools.map((tool) => tool.name).toSorted()).toEqual(names.toSorted());
  });

  it("doc_01 the toolbar stands in the order of the names, which the room of a page that is read follows too", () => {
    expect(toolsInOrder.map((tool) => tool.name)).toEqual(Object.values(toolName));
  });
});
