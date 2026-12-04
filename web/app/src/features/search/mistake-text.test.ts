import { textByKey } from "@bugaboo/messages";
import type { Mistake } from "@bugaboo/wasm-search";
import { describe, expect, it } from "vitest";

import { testSearchLanguage } from "../../shared/search-language-testing.ts";
import vectors from "../../../../../tools/testdata/search-vectors.json";
import { mistakeText, offeredFix, withFix } from "./mistake-text.ts";
import { readableFieldsOf } from "./search-fields.ts";

/** The fields the search vectors are checked against: the sample fields of the search module. */
const sampleFields = readableFieldsOf({ fields: vectors.readable_fields.fields });

const mistake = (key: string, args: Readonly<Record<string, string>> = {}): Mistake => ({
  span: { start: 0, end: 1 },
  key,
  args,
  suggestions: [],
  fix: null,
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

/** The first mistake the search module finds in a text, checked against the sample fields of the tests. */
function firstMistake(text: string): Mistake {
  const [found] = testSearchLanguage.check(text, sampleFields).mistakes;
  if (found === undefined) {
    throw new Error(`${text} has no mistake`);
  }
  return found;
}

describe("qry_01 did you mean is a button that puts the word right", () => {
  it("tells the mistake without the question, and offers the word that was meant", () => {
    const wrong = firstMistake("prio is High");
    const offered = offeredFix(wrong);
    expect(offered?.word).toBe("priority");
    expect(mistakeText(wrong, offered)).toBe(
      textByKey("search.mistake.unknown-field", { field: "prio" }),
    );
    expect(mistakeText(wrong)).toContain("Did you mean");
  });

  it("puts a choice of two words right in quotes, so the text has no new mistake", () => {
    const text = 'status is "In progrezz"';
    const fixed = withFix(text, firstMistake(text));
    expect(fixed).toBe('status is "In progress"');
    expect(testSearchLanguage.check(fixed, sampleFields).mistakes).toEqual([]);
  });

  it("puts the word right in its place, also after letters of more than one byte", () => {
    const text = 'title contains "ä" and prio is High';
    expect(withFix(text, firstMistake(text))).toBe('title contains "ä" and priority is High');
  });

  it("offers nothing for a mistake that has no word to offer", () => {
    expect(offeredFix(mistake("search.mistake.word-too-long"))).toBeUndefined();
  });
});
