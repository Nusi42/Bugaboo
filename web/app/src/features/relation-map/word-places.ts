import { pointOf, type Curve, type DrawnLine, type MapSizes, type Point } from "./geometry.ts";
import {
  boxOfPiece,
  crosses,
  curvePoints,
  gridOf,
  meet,
  piecesOf,
  type Grid,
  type Piece,
  type WordBox,
} from "./word-boxes.ts";

/**
 * Where the word of each line of the relation map stands (UX §4.15, M10-F111). A word stands in the
 * middle of its curve; one that would meet a word placed before it, or stand on another line, slides
 * along its own curve to the nearest free place, never past the ends of its line. The lines are
 * placed in an order made from their curves and keys only, so the same answer gives the same
 * places, and all of it is worked out before anything is drawn: nothing moves afterwards.
 */

/** How far along its curve a word starts: the middle. */
export const middleShare = 0.5;

/** How far a word slides at one step, as a share of its curve. */
const slideStep = 0.0125;

/** How far a word may slide from the middle each way, as a share of its curve: never onto a card. */
const slideMost = 0.45;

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

/** The words placed in this order, each at its first place with the fewest conflicts. */
interface Placing {
  readonly places: ReadonlyMap<string, Point>;
  /** The first line whose word could not keep clear of the words before it. */
  readonly stuck: string | undefined;
  /** How many words could not keep clear of the words before them. */
  readonly stuckCount: number;
}

/** How many times the lines are placed again with a stuck word first, at most. */
const roundsMost = 6;

/** The most words that may be stuck for the lines to be placed again. */
const stuckMost = 8;

/** Whether a string comes before another by its code units, the same everywhere. */
function byCodeUnits(one: string, other: string): number {
  if (one === other) {
    return 0;
  }
  return one < other ? -1 : 1;
}

/** How far a line rises or falls from one end to the other. */
function rise(line: DrawnLine): number {
  return Math.abs(line.curve.to.y - line.curve.from.y);
}

/**
 * Whether a word stays between the ends of its line, off the cards it joins: across the room
 * between two columns, or to the right of the column a line goes round. The middle of a line is
 * always its place when no other is free.
 */
export function betweenItsEnds(box: WordBox, { from, to }: Curve): boolean {
  const [left, right] = [Math.min(from.x, to.x), Math.max(from.x, to.x)];
  const [start, end] = [box.at.x - box.width / 2, box.at.x + box.width / 2];
  return left === right ? start >= left : start >= left && end <= right;
}

/** A place a word may stand at, asked about for the word of one line. */
interface Asked {
  readonly box: WordBox;
  /** The key of the line of the word: its own pieces are no conflict. */
  readonly line: string;
  /** What meeting another word weighs. */
  readonly meeting: number;
  /** The count at which the place is no better than the best one found. */
  readonly enough: number;
}

/**
 * The conflicts of a place: the words before it that it meets, and the pieces of other lines it
 * stands on. The fewer pieces, the nearer the edge of a line, which leaves room beside it. Only what
 * stands near the place is asked, and the counting stops at `enough`.
 */
function conflictsAt(
  { box, line, meeting, enough }: Asked,
  placed: Grid<WordBox>,
  pieces: Grid<Piece>,
): number {
  let found = 0;
  for (const before of placed.near(box)) {
    if (meet(box, before)) {
      found += meeting;
      if (found >= enough) {
        return found;
      }
    }
  }
  for (const piece of pieces.near(box)) {
    if (piece.key !== line && crosses(piece, box)) {
      found += 1;
      if (found >= enough) {
        return found;
      }
    }
  }
  return found;
}

function placeInOrder(
  ordered: readonly DrawnLine[],
  pieces: Grid<Piece>,
  sizes: MapSizes,
): Placing {
  const placed = gridOf<WordBox>(sizes.wordHeight * 2);
  const places = new Map<string, Point>();
  // Meeting a word weighs more than every piece of a line a word could stand on.
  const meeting = ordered.length * curvePoints + 1;
  let stuck: string | undefined;
  let stuckCount = 0;
  for (const each of ordered) {
    const conflicts = (box: WordBox, enough: number): number =>
      conflictsAt({ box, line: each.key, meeting, enough }, placed, pieces);
    let best: WordBox | undefined;
    let fewest = Number.POSITIVE_INFINITY;
    for (const share of shares) {
      const box = wordBox(each.line.forward, pointOf(each.curve, share), sizes);
      if (share !== middleShare && !betweenItsEnds(box, each.curve)) {
        continue;
      }
      const found = conflicts(box, fewest);
      if (found < fewest) {
        [best, fewest] = [box, found];
      }
      if (found === 0) {
        break;
      }
    }
    if (best !== undefined) {
      if (fewest >= meeting) {
        stuck ??= each.key;
        stuckCount += 1;
      }
      placed.add(best, best);
      places.set(each.key, best.at);
    }
  }
  return { places, stuck, stuckCount };
}

/**
 * The middle of each word, by the key of its line, worked out afresh. The lines with the least room
 * are placed first; when a word still finds no place clear of the words before it, its line is
 * placed first and all are placed again, a few times at most.
 */
export function layWords(drawn: readonly DrawnLine[], sizes: MapSizes): ReadonlyMap<string, Point> {
  // The words with the least room choose first: a line that rises least has the least room to
  // slide a word clear of another; lines that rise alike go in the order of their keys.
  let ordered = drawn.toSorted(
    (one, other) => rise(one) - rise(other) || byCodeUnits(one.key, other.key),
  );
  const pieces = gridOf<Piece>(sizes.wordHeight * 2);
  for (const piece of ordered.flatMap((each) => piecesOf(each))) {
    pieces.add(piece, boxOfPiece(piece));
  }
  let placing = placeInOrder(ordered, pieces, sizes);
  // Placing a stuck word first frees a few words; a map where many are stuck has no room for
  // them all, and placing it again only takes time.
  for (
    let round = 0;
    round < roundsMost && placing.stuck !== undefined && placing.stuckCount <= stuckMost;
    round += 1
  ) {
    const first = placing.stuck;
    ordered = [
      ...ordered.filter((each) => each.key === first),
      ...ordered.filter((each) => each.key !== first),
    ];
    placing = placeInOrder(ordered, pieces, sizes);
  }
  return placing.places;
}

/**
 * The last places worked out, by what they were worked out from: the page draws itself again while
 * the pointer moves, with new objects for the same lines, and the places are the same, so they are
 * worked out only when the lines or the sizes change.
 */
let last: { readonly key: string; readonly places: ReadonlyMap<string, Point> } | undefined;

/** The middle of each word, by the key of its line ([`layWords`]), worked out once for the same lines. */
export function placeWords(
  drawn: readonly DrawnLine[],
  sizes: MapSizes,
): ReadonlyMap<string, Point> {
  const key = [
    JSON.stringify(sizes),
    ...drawn.map((each) => `${each.key} ${each.path} ${each.line.forward}`),
  ].join("|");
  if (last?.key !== key) {
    last = { key, places: layWords(drawn, sizes) };
  }
  return last.places;
}
