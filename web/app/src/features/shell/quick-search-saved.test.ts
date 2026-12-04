import { beforeEach, describe, expect, it, vi } from "vitest";

import { pageSize } from "../../shared/paged.ts";
import { askerFor } from "../../shared/quick-search-testing.ts";

const asker = askerFor();

const get = vi.fn<(path: string, options: unknown) => Promise<{ data?: unknown }>>();
vi.mock("../../shared/api.ts", () => ({
  api: { client: { GET: (path: string, options: unknown) => get(path, options) } },
}));

const { savedSearchesSource } = await import("./quick-search-saved.ts");

/** A saved search as the server lists it, with how it shows and who made it. */
function item(id: string, name: string, view: string, maker: string) {
  return {
    id,
    name,
    presentation: { view, columns: [], group_by: null },
    maker: { shown: "name", id: maker, name: maker },
  };
}

beforeEach(() => {
  get.mockReset();
});

describe("cfg_08 saved searches in quick search", () => {
  it("lists the ones the person made and the ones shared with them, whose name holds the words", async () => {
    // The two sets are asked in this order: the ones the person made, then the ones shared with them.
    get.mockResolvedValueOnce({
      data: {
        items: [
          item("a", "My open bugs", "board", "Ada Brandt"),
          item("b", "Done last week", "list", "Ada Brandt"),
        ],
      },
    });
    get.mockResolvedValueOnce({ data: { items: [item("c", "Team bugs", "list", "Cleo Park")] } });
    const found = await savedSearchesSource.search("BUGS", asker);
    expect(found.map((one) => [one.id, one.path])).toEqual([
      ["a", "/s/a"],
      ["c", "/s/c"],
    ]);
    // Each says how it shows its results, by its icon, and who made it.
    expect(found.map((one) => [one.icon, one.place])).toEqual([
      ["board", "Created by Ada Brandt"],
      ["list", "Created by Cleo Park"],
    ]);
    const route = "/api/v1/saved-searches";
    const fields = "id,name,presentation,maker";
    expect(get).toHaveBeenNthCalledWith(1, route, {
      params: { query: { scope: "mine", fields, limit: pageSize.largest } },
    });
    expect(get).toHaveBeenNthCalledWith(2, route, {
      params: { query: { scope: "shared", fields, limit: pageSize.largest } },
    });
  });

  it("offers the first few of the person's own for an empty box", async () => {
    get.mockResolvedValueOnce({
      data: {
        items: ["a", "b", "c"].map((id) => item(id, `Search ${id}`, "list", "Ada Brandt")),
      },
    });
    const found = await savedSearchesSource.search("", asker);
    expect(found.map((one) => one.id)).toEqual(["a", "b", "c"]);
    // Only as many as are shown are asked for.
    expect(get).toHaveBeenCalledTimes(1);
    expect(get).toHaveBeenCalledWith("/api/v1/saved-searches", {
      params: { query: { scope: "mine", fields: "id,name,presentation,maker", limit: 3 } },
    });
  });
});
