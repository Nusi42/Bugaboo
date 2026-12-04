import { describe, expect, it } from "vitest";

import { containsEveryWord, foundParts, isGap, wordsAndGaps, wordsOnly } from "./words.ts";

describe("ui_words the words of a text and the gaps between them", () => {
  it("keeps every character, in order, and tells a word from a gap", () => {
    const pieces = wordsAndGaps("Added  quarter-report.pdf today");
    expect(pieces.join("")).toBe("Added  quarter-report.pdf today");
    expect(pieces.map((piece) => isGap(piece))).toEqual([false, true, false, true, false]);
  });

  it("does not break a word at a hyphen, and has no empty piece", () => {
    expect(wordsAndGaps(" a-b ")).toEqual([" ", "a-b", " "]);
    expect(wordsAndGaps("")).toEqual([]);
  });
});

describe("ui_words the words of a text without the gaps", () => {
  it("are the words in order, with no empty one", () => {
    expect(wordsOnly("  Ada  Lovelace\tand\nco ")).toEqual(["Ada", "Lovelace", "and", "co"]);
    expect(wordsOnly("")).toEqual([]);
  });

  it("are all found in a text, in any order and in any case, by containsEveryWord", () => {
    expect(containsEveryWord("Region and time zone", "ZONE  region")).toBe(true);
    expect(containsEveryWord("Region and time zone", "zone dark")).toBe(false);
    expect(containsEveryWord("Region", "   ")).toBe(true);
  });
});

/** The pieces of `foundParts` as text, the found ones in brackets. */
function marked(text: string, query: string): string {
  return foundParts(text, query)
    .map((piece) => (piece.found ? `[${piece.text}]` : piece.text))
    .join("");
}

describe("cfg_08 the letters of a text that match what was typed", () => {
  it("marks every word typed, in any case and any order, and keeps every character", () => {
    expect(marked("Login fails after a login reset", "LOGIN  res")).toBe(
      "[Login] fails after a [login] [res]et",
    );
    expect(marked("Login screen", "scr log")).toBe("[Log]in [scr]een");
  });

  it("joins words that touch or overlap into one mark", () => {
    expect(marked("Loginscreen", "login nscr")).toBe("[Loginscr]een");
  });

  it("marks nothing when nothing was typed or nothing matches", () => {
    expect(foundParts("Login", "  ")).toEqual([{ text: "Login", found: false }]);
    expect(foundParts("Login", "zzq")).toEqual([{ text: "Login", found: false }]);
    expect(foundParts("", "a")).toEqual([]);
  });
});
