import { describe, expect, it } from "vitest";

import {
  builtInView,
  presentationOf,
  viewFromPresentation,
  viewOf,
  withView,
} from "./list-view.ts";
import { everyKind } from "./relation-map-view.ts";
import { readSearch, searchLocation } from "./search-address.ts";

const everywhere = builtInView({ everywhere: true });

describe("the kinds shown of a saved map (QRY-06, M10-F203)", () => {
  const saved = viewFromPresentation(
    {
      ...presentationOf({ ...everywhere, kind: "map" }),
      map: { hidden_kinds: ["k1"], part_of: false },
    },
    everywhere,
  );

  it("qry_06_the_kinds_shown_are_kept_with_a_saved_map", () => {
    expect(saved.map).toEqual({ hidden: ["k1"], partOf: false });
    expect(presentationOf(saved).map).toEqual({ hidden_kinds: ["k1"], part_of: false });
    // Opened as it was saved, the address says nothing of its kinds.
    const opened = viewOf(readSearch({ search: {} }), saved);
    expect(opened.map).toEqual(saved.map);
    expect(searchLocation(withView(readSearch({ search: {} }), opened, saved)).search).toEqual({});
  });

  it("qry_06_an_address_that_names_other_kinds_wins_for_that_visit", () => {
    const other = viewOf(readSearch({ search: { hide: "k2" } }), saved);
    expect(other.map).toEqual({ hidden: ["k2"], partOf: false });
    // Every kind shown again, *part of* too: written, because the saved map turns some off.
    const every = { ...saved, map: everyKind };
    const written = searchLocation(withView(readSearch({ search: {} }), every, saved)).search;
    expect(written).toEqual({ hide: "-", parts: "1" });
    expect(viewOf(readSearch({ search: written }), saved).map).toEqual(everyKind);
  });
});

describe("the kinds shown of a search shown as a map (ISS-16, UX §4.15)", () => {
  it("iss_16_keeps_the_kinds_shown_of_a_search_map_in_the_address_and_back", () => {
    const state = readSearch({ search: { show: "map", hide: "k1,k2", parts: "0" } });
    const view = viewOf(state, everywhere);
    expect(view.kind).toBe("map");
    expect(view.map).toEqual({ hidden: ["k1", "k2"], partOf: false });
    expect(searchLocation(withView(readSearch({ search: {} }), view, everywhere)).search).toEqual({
      show: "map",
      hide: "k1,k2",
      parts: "0",
    });
  });

  it("iss_16_a_map_that_shows_every_kind_writes_nothing_of_its_kinds", () => {
    const view = viewOf(readSearch({ search: { show: "map" } }), everywhere);
    expect(view.map).toEqual(everyKind);
    expect(searchLocation(withView(readSearch({ search: {} }), view, everywhere)).search).toEqual({
      show: "map",
    });
  });
});
