import { pointOf, type Curve, type DrawnLine, type MapSizes, type Point } from "./geometry.ts";

/**
 * Where the word of each line of the relation map stands (UX §4.15, M10-F111). A word stands in the
 * middle of its curve; one that would meet a word placed before it, or stand on another line, slides
 * along its own curve to the nearest free place. The lines are placed in the order of their keys, so
 * the same answer gives the same places, and all of it is worked out before anything is drawn:
 * nothing moves afterwards.
 */

/** The box a word takes: its middle and its size, in pixels. */
export interface WordBox {
  readonly at: Point;
  readonly width: number;
  readonly height: number;
}

/** How far along its curve a word starts: the middle. */
export const middleShare = 0.5;

/** How far a word slides at one step, as a share of its curve. */
const slideStep = 0.025;

/** How far a word may slide from the middle each way, as a share of its curve: never onto a card. */
const slideMost = 0.45;

/** How many points of a curve stand for it when a box is asked whether the curve crosses it. */
const curvePoints = 32;

/** The shares of its curve a word may stand at, nearest the middle first, then before after. */
const shares: readonly number[] = Array.from(
  { length: Math.round(slideMost / slideStep) * 2 + 1 },
  (_, at) => {
    const away = Math.ceil(at / 2) * slideStep;
    return at % 2 === 1 ? middleShare - away : middleShare + away;
  },
);

/** The box of a word standing at `at`. */
export function wordBox(text: string, at: Point, sizes: MapSizes): WordBox {
  return { at, width: text.length * sizes.wordChar + 2 * sizes.wordPad, height: sizes.wordHeight };
}

function meet(one: WordBox, other: WordBox): boolean {
  return (
    Math.abs(one.at.x - other.at.x) * 2 < one.width + other.width &&
    Math.abs(one.at.y - other.at.y) * 2 < one.height + other.height
  );
}

/** The curve as a chain of short straight pieces. */
function piecesOf(curve: Curve): readonly (readonly [Point, Point])[] {
  const points = Array.from({ length: curvePoints + 1 }, (_, at) =>
    pointOf(curve, at / curvePoints),
  );
  return points.slice(1).map((point, at) => [points[at] ?? point, point] as const);
}

/** Whether a straight piece passes through a box (Liang and Barsky's clipping). */
function crosses([from, to]: readonly [Point, Point], box: WordBox): boolean {
  const [left, right] = [box.at.x - box.width / 2, box.at.x + box.width / 2];
  const [top, bottom] = [box.at.y - box.height / 2, box.at.y + box.height / 2];
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  let [enter, leave] = [0, 1];
  const sides: readonly (readonly [number, number])[] = [
    [-dx, from.x - left],
    [dx, right - from.x],
    [-dy, from.y - top],
    [dy, bottom - from.y],
  ];
  for (const [toward, room] of sides) {
    if (toward === 0) {
      if (room < 0) {
        return false;
      }
    } else if (toward < 0) {
      enter = Math.max(enter, room / toward);
    } else {
      leave = Math.min(leave, room / toward);
    }
  }
  return enter <= leave;
}

/** The words placed in this order, each at its first place with the fewest conflicts. */
interface Placing {
  readonly places: ReadonlyMap<string, Point>;
  /** The first line whose word could not keep clear of the words before it. */
  readonly stuck: string | undefined;
}

function placeInOrder(
  ordered: readonly DrawnLine[],
  piecesOfLine: (key: string) => readonly (readonly [Point, Point])[],
  sizes: MapSizes,
): Placing {
  const placed: WordBox[] = [];
  const places = new Map<string, Point>();
  let stuck: string | undefined;
  for (const each of ordered) {
    const others = ordered.flatMap((other) =>
      other.key === each.key ? [] : piecesOfLine(other.key),
    );
    // Meeting a word weighs more than every line it could stand on.
    const conflicts = (box: WordBox): number =>
      placed.filter((before) => meet(box, before)).length * (others.length + 1) +
      others.filter((piece) => crosses(piece, box)).length;
    let best: WordBox | undefined;
    let fewest = Number.POSITIVE_INFINITY;
    for (const share of shares) {
      const box = wordBox(each.line.forward, pointOf(each.curve, share), sizes);
      const found = conflicts(box);
      if (found < fewest) {
        [best, fewest] = [box, found];
      }
      if (found === 0) {
        break;
      }
    }
    if (best !== undefined) {
      if (stuck === undefined && fewest > others.length) {
        stuck = each.key;
      }
      placed.push(best);
      places.set(each.key, best.at);
    }
  }
  return { places, stuck };
}

/**
 * The middle of each word, by the key of its line. The lines are placed in the order of their keys;
 * when a word finds no place clear of the words before it, its line is placed first and all are
 * placed again, so the words with the least room choose before the others.
 */
function placeAll(drawn: readonly DrawnLine[], sizes: MapSizes): ReadonlyMap<string, Point> {
  let ordered = drawn.toSorted((one, other) => one.key.localeCompare(other.key));
  const pieces = new Map(ordered.map((each) => [each.key, piecesOf(each.curve)] as const));
  const piecesOfLine = (key: string): readonly (readonly [Point, Point])[] => pieces.get(key) ?? [];
  let placing = placeInOrder(ordered, piecesOfLine, sizes);
  for (let round = 0; round < ordered.length && placing.stuck !== undefined; round += 1) {
    const first = placing.stuck;
    ordered = [
      ...ordered.filter((each) => each.key === first),
      ...ordered.filter((each) => each.key !== first),
    ];
    placing = placeInOrder(ordered, piecesOfLine, sizes);
  }
  return placing.places;
}

/**
 * The last places worked out, by what they were worked out from: the page draws itself again while
 * the pointer moves, with new objects for the same lines, and the places are the same, so they are
 * worked out only when the lines or the sizes change.
 */
let last: { readonly key: string; readonly places: ReadonlyMap<string, Point> } | undefined;

/** The middle of each word, by the key of its line ([`placeAll`]), worked out once for the same lines. */
export function placeWords(
  drawn: readonly DrawnLine[],
  sizes: MapSizes,
): ReadonlyMap<string, Point> {
  const key = [
    JSON.stringify(sizes),
    ...drawn.map((each) => `${each.key} ${each.path} ${each.line.forward}`),
  ].join("|");
  if (last?.key !== key) {
    last = { key, places: placeAll(drawn, sizes) };
  }
  return last.places;
}
