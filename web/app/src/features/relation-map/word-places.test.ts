import { mapIssuesMost } from "@bugaboo/api-client";
import { describe, expect, it } from "vitest";

import { drawnLine, pointOf, type DrawnLine, type MapSizes, type Point } from "./geometry.ts";
import { pictureOf, type MapAnswer, type MapIssue, type MapLine } from "./layout.ts";
import { meet, type WordBox } from "./word-boxes.ts";
import { betweenItsEnds, layWords, middleShare, placeWords, wordBox } from "./word-places.ts";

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

/**
 * The map of an issue as dense as a map gets: the most issues a map holds, in three columns, each
 * with two lines.
 */
function densest(): MapAnswer {
  const next = numbers(11);
  const keys = Array.from({ length: mapIssuesMost }, (_, at) => `WEB-${String(at + 1)}`);
  const lines: MapLine[] = keys.flatMap((from, at) =>
    [1, 2].map((step) => {
      const kind = kinds[Math.floor(next() * kinds.length)] ?? kinds[0];
      return {
        from,
        to: keys[(at + step * 67) % keys.length] ?? from,
        relation_kind: kind.relation_kind,
        forward: kind.forward,
        backward: kind.backward,
      };
    }),
  );
  return {
    start: "WEB-1",
    issues: keys.map((key, at) => ({ steps: at === 0 ? 0 : 1 + (at % 2), issue: issueOf(key) })),
    lines,
    loops: [],
    truncated: false,
  };
}

/** The places of the words as a record, which does not depend on the order they were made in. */
function placesOf(drawn: readonly DrawnLine[]): Readonly<Record<string, Point>> {
  return Object.fromEntries(layWords(drawn, sizes));
}

/** The lines in an order of their own, the same for the same seed. */
function shuffled(drawn: readonly DrawnLine[], seed: number): readonly DrawnLine[] {
  const next = numbers(seed);
  const order = new Map(drawn.map((each) => [each.key, next()] as const));
  return drawn.toSorted((one, other) => (order.get(one.key) ?? 0) - (order.get(other.key) ?? 0));
}

/** How long laying the words of the densest map may take on the computer of the tests, in ms. */
const densestBudget = 1000;

/** A map of a search: issues in two or three columns, with lines that cross between them. */
function generated(seed: number): MapAnswer {
  const next = numbers(seed);
  const count = 4 + Math.floor(next() * 8);
  const keys = Array.from({ length: count }, (_, at) => `WEB-${String(at + 1)}`);
  const lines: MapLine[] = [];
  for (const from of keys) {
    const to = keys[Math.floor(next() * count)];
    const kind = kinds[Math.floor(next() * kinds.length)] ?? kinds[0];
    // Two lines between the same two issues lie on one another; they do not cross.
    const joined = lines.some(
      (line) => (line.from === to && line.to === from) || (line.from === from && line.to === to),
    );
    if (to !== undefined && to !== from && !joined) {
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

/** The boxes of the words of a map as they are placed, one for each line. */
function boxesOf(drawn: readonly DrawnLine[]): readonly WordBox[] {
  const places = layWords(drawn, sizes);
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
        word: layWords([first], sizes).get(first.key)?.x ?? Number.NaN,
        middle: (first.curve.from.x + first.curve.to.x) / 2,
      };
}

/** The keys of the lines whose words slid off their middle and past the ends of their line. */
function slidOffItsLine(drawn: readonly DrawnLine[]): readonly string[] {
  const places = layWords(drawn, sizes);
  return drawn
    .filter((each) => {
      const middle = pointOf(each.curve, middleShare);
      const at = places.get(each.key) ?? middle;
      const slid = at.x !== middle.x || at.y !== middle.y;
      return slid && !betweenItsEnds(wordBox(each.line.forward, at, sizes), each.curve);
    })
    .map((each) => each.key);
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

  it("iss_16 a word that slides never leaves the room between the ends of its line", () => {
    // Off its middle, a word stands between the cards its line joins, never on one of them.
    expect(seeds.flatMap((seed) => slidOffItsLine(drawnOf(generated(seed))))).toEqual([]);
  });
});

describe("the places of the words over time", () => {
  it("iss_16 the same answer gives the same places for the words", () => {
    const drawn = drawnOf(generated(7));
    const places = placesOf(drawn);
    expect(Object.keys(places)).toHaveLength(drawn.length);
    // Worked out afresh from the lines in any order, the words stand in the same places.
    for (const seed of [1, 2, 3]) {
      expect(placesOf(shuffled(drawn, seed))).toEqual(places);
    }
    // The places the picture draws are the same as those worked out afresh.
    expect(Object.fromEntries(placeWords(drawn, sizes))).toEqual(places);
  });

  it("iss_16 the words of the densest map are laid out in time", () => {
    const drawn = drawnOf(densest());
    expect(drawn.length).toBeGreaterThan(mapIssuesMost);
    const started = performance.now();
    const places = layWords(drawn, sizes);
    const took = performance.now() - started;
    expect(places.size).toBe(drawn.length);
    expect(took).toBeLessThan(densestBudget);
  });

  it("iss_16 a word with room stays in the middle of its line", () => {
    const { word, middle } = alone();
    expect(middle).not.toBeNaN();
    expect(word).toBeCloseTo(middle);
  });
});
