import type { Search } from "@bugaboo/wasm-search";
import { describe, expect, it } from "vitest";

import { testSearchLanguage } from "./search-language-testing.ts";
import { nowhere } from "./search-tree.ts";
import { withWords, wordsIn, wordsOfSearch } from "./title-search.ts";

const language = testSearchLanguage;

/** The tree of a text that has no mistake. */
function treeOf(text: string): Search {
  const { search } = language.parse(text);
  if (search === null) {
    throw new Error(`${text} has a mistake`);
  }
  return search;
}

/** The search as the language writes it. */
function textOf(search: Search): string {
  return language.print(search);
}

const empty: Search = { filter: null, sort: [], span: nowhere };

describe("qry_02 the words box writes one condition on the title and the description", () => {
  it("adds the words first, as a condition Advanced search reads", () => {
    const search = withWords(treeOf("status is Open"), "login");
    expect(textOf(search)).toBe(
      '(title contains "login" or description contains "login") and status is Open',
    );
    expect(wordsIn(treeOf(textOf(search)))).toEqual({ index: 0, words: "login" });
  });

  it("changes the words where they stand and keeps the other filters and the order", () => {
    const before = treeOf(
      'status is Open and (title contains "login" or description contains "login") sort by priority',
    );
    expect(wordsIn(before)).toEqual({ index: 1, words: "login" });
    expect(textOf(withWords(before, "login screen"))).toBe(
      textOf(
        treeOf(
          'status is Open and (title contains "login screen" or description contains "login screen") sort by priority',
        ),
      ),
    );
  });

  it("takes the condition away when the box is emptied", () => {
    const before = treeOf('title contains "login" or description contains "login"');
    expect(textOf(withWords(before, "  "))).toBe("");
    expect(withWords(empty, "")).toEqual(empty);
  });

  it("does not take a condition that only looks like it", () => {
    for (const text of [
      'title contains "a" or description contains "b"',
      'title contains "a" or title contains "a"',
      'title contains "a"',
      'title contains "a" or description contains "a" or labels is crash',
    ]) {
      expect(wordsIn(treeOf(text))).toBeUndefined();
    }
  });

  it("keeps a quote in the words as words", () => {
    const search = withWords(empty, 'say "hi"');
    expect(wordsIn(treeOf(textOf(search)))?.words).toBe('say "hi"');
  });
});

describe("qry_02 the words box keeps its words while the search has a mistake", () => {
  it("reads the words of the search, and nothing while there is no search to read", () => {
    expect(wordsOfSearch(withWords(empty, "login"))).toBe("login");
    expect(wordsOfSearch(empty)).toBe("");
    // A mistake in Advanced search, or in the address: no tree, so the box keeps what it showed.
    expect(wordsOfSearch(null)).toBeNull();
  });
});
