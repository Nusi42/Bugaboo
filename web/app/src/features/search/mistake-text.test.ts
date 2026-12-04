import { textByKey } from "@bugaboo/messages";
import type { Mistake } from "@bugaboo/wasm-search";
import { describe, expect, it } from "vitest";

import { mistakeText, suggestionOf, withSuggestion } from "./mistake-text.ts";

const mistake = (key: string, args: Readonly<Record<string, string>> = {}): Mistake => ({
  span: { start: 0, end: 1 },
  key,
  args,
  suggestions: [],
});

describe("the words of a mistake of a search", () => {
  it("is the text of the key, with the words for its placeholders", () => {
    const tooLong = mistake("search.mistake.word-too-long");
    expect(mistakeText(tooLong)).toBe(textByKey("search.mistake.word-too-long", {}));
    expect(mistakeText(tooLong)).toContain("too long");
    expect(mistakeText(mistake("search.mistake.prefix-too-short", { limit: "2" }))).toContain("2");
  });

  it("looks a key of another area up as it is", () => {
    expect(mistakeText(mistake("error.resource.not-found"))).toBe(
      textByKey("error.resource.not-found", {}),
    );
  });
});

/** A mistake about `prio`, which stands at `start` of the text, with what was meant. */
function unknownField(start: number): Mistake {
  return {
    span: { start, end: start + 4 },
    key: "search.mistake.unknown-field-did-you-mean",
    args: { field: "prio", suggestion: "priority" },
    suggestions: ["priority"],
  };
}

describe("qry_01 did you mean is a button that puts the word right", () => {
  it("tells the mistake without the question, and offers the word that was meant", () => {
    const offered = suggestionOf(unknownField(0));
    expect(offered).toBe("priority");
    expect(mistakeText(unknownField(0), offered)).toBe(
      textByKey("search.mistake.unknown-field", { field: "prio" }),
    );
    expect(mistakeText(unknownField(0))).toContain("Did you mean");
  });

  it("puts the word right in its place, also after letters of more than one byte", () => {
    expect(withSuggestion("prio is High", unknownField(0), "priority")).toBe("priority is High");
    // "ä" is two bytes: the place of the mistake counts bytes, the text counts letters.
    expect(
      withSuggestion('title contains "ä" and prio is High', unknownField(24), "priority"),
    ).toBe('title contains "ä" and priority is High');
  });

  it("offers nothing for a mistake that has no word to offer", () => {
    expect(suggestionOf(mistake("search.mistake.word-too-long"))).toBeUndefined();
  });
});
