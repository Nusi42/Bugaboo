import { describe, expect, it } from "vitest";

import { drawnLine, type DrawnLine, type MapSizes, type Point } from "./geometry.ts";
import { pictureOf, type MapAnswer, type MapIssue, type MapLine } from "./layout.ts";
import { placeWords, wordBox, type WordBox } from "./word-places.ts";

// The words of the lines of the relation map kept apart (ISS-16, UX §4.15, M10-F111): a word that
// meets another word or stands on another line slides along its own curve to the nearest free place,
// the same for the same answer.

const sizes: MapSizes = {
  cardWidth: 200,
  cardHeight: 60,
  gap: 160,
  rowGap: 16,
  head: 30,
  arrow: 8,
  wordChar: 7,
  wordHeight: 22,
  wordPad: 8,
};

/** A small generator of numbers that gives the same numbers for the same seed. */
function numbers(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
    return state / 2_147_483_648;
  };
}

function issueOf(key: string): MapIssue {
  return {
    id: key,
    readable_id: key,
    project: { id: "web", short_name: "WEB", name: "Website" },
    issue_type: { id: "task", name: "Task", icon: "square-check", retired: false },
    title: key,
  };
}

const kinds = [
  { relation_kind: "blocks", forward: "blocks", backward: "is blocked by" },
  { relation_kind: "related", forward: "related to", backward: "related to" },
  { relation_kind: "causes", forward: "causes", backward: "is caused by" },
  { relation_kind: "copy", forward: "is a copy of", backward: "has the copy" },
] as const;

/** A map of a search: issues in two or three columns, with lines that cross between them. */
function generated(seed: number): MapAnswer {
  const next = numbers(seed);
  const count = 4 + Math.floor(next() * 8);
  const keys = Array.from({ length: count }, (_, at) => `WEB-${String(at + 1)}`);
  const lines: MapLine[] = [];
  for (const from of keys) {
    const to = keys[Math.floor(next() * count)];
    const kind = kinds[Math.floor(next() * kinds.length)] ?? kinds[0];
    if (to !== undefined && to !== from) {
      lines.push({ from, to, ...kind });
    }
  }
  return {
    issues: keys.map((key, at) => ({ steps: at % 3, issue: issueOf(key) })),
    lines,
    loops: [],
    truncated: false,
  };
}

function drawnOf(answer: MapAnswer): readonly DrawnLine[] {
  const picture = pictureOf(answer);
  return picture.lines.flatMap((line) => drawnLine(picture, line, sizes, true) ?? []);
}

function meet(one: WordBox, other: WordBox): boolean {
  return (
    Math.abs(one.at.x - other.at.x) * 2 < one.width + other.width &&
    Math.abs(one.at.y - other.at.y) * 2 < one.height + other.height
  );
}

/** The boxes of the words of a map as they are placed, one for each line. */
function boxesOf(drawn: readonly DrawnLine[]): readonly WordBox[] {
  const places = placeWords(drawn, sizes);
  return drawn.flatMap((each) => {
    const at: Point | undefined = places.get(each.key);
    return at === undefined ? [] : [wordBox(each.line.forward, at, sizes)];
  });
}

/** The pairs of words of a map that meet. */
function meetings(boxes: readonly WordBox[]): number {
  return boxes
    .map((box, at) => boxes.slice(at + 1).filter((other) => meet(box, other)).length)
    .reduce((sum, count) => sum + count, 0);
}

/** A map of one line, and where its word stands and the middle between its ends. */
function alone(): { readonly word: number; readonly middle: number } {
  const answer = generated(3);
  const [first] = drawnOf({ ...answer, lines: answer.lines.slice(0, 1) });
  return first === undefined
    ? { word: Number.NaN, middle: Number.NaN }
    : {
        word: placeWords([first], sizes).get(first.key)?.x ?? Number.NaN,
        middle: (first.curve.from.x + first.curve.to.x) / 2,
      };
}

const seeds = Array.from({ length: 300 }, (_, at) => at + 1);

describe("the words of the lines", () => {
  it("iss_16 the words of two lines that cross never meet", () => {
    const maps = seeds.map((seed) => drawnOf(generated(seed)));
    const boxes = maps.map((drawn) => boxesOf(drawn));
    expect(boxes.map((each) => each.length)).toEqual(maps.map((drawn) => drawn.length));
    expect(boxes.map((each) => meetings(each))).toEqual(seeds.map(() => 0));
    expect(maps.flat().length).toBeGreaterThan(1000);
  });

  it("iss_16 the same answer gives the same places for the words", () => {
    expect([...placeWords(drawnOf(generated(7)), sizes)]).toEqual([
      ...placeWords(drawnOf(generated(7)), sizes),
    ]);
  });

  it("iss_16 a word with room stays in the middle of its line", () => {
    const { word, middle } = alone();
    expect(middle).not.toBeNaN();
    expect(word).toBeCloseTo(middle);
  });
});
