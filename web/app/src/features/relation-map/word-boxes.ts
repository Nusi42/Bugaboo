import { pointOf, type DrawnLine, type Point } from "./geometry.ts";

/**
 * The boxes of the words of the relation map and the pieces of its lines, and the grid that finds
 * what stands near a box: the geometry the placing of the words asks (M10-F111).
 */

/** The box a word takes: its middle and its size, in pixels. */
export interface WordBox {
  readonly at: Point;
  readonly width: number;
  readonly height: number;
}

/** How many points of a curve stand for it when a box is asked whether the curve crosses it. */
export const curvePoints = 32;

/** Whether two boxes overlap. */
export function meet(one: WordBox, other: WordBox): boolean {
  return (
    Math.abs(one.at.x - other.at.x) * 2 < one.width + other.width &&
    Math.abs(one.at.y - other.at.y) * 2 < one.height + other.height
  );
}

/** A straight piece of the curve of a line, with the key of its line. */
export interface Piece {
  readonly key: string;
  readonly from: Point;
  readonly to: Point;
}

/** The straight pieces of the curve of a line. */
export function piecesOf(line: DrawnLine): readonly Piece[] {
  const points = Array.from({ length: curvePoints + 1 }, (_, at) =>
    pointOf(line.curve, at / curvePoints),
  );
  return points.slice(1).map((to, at) => ({ key: line.key, from: points[at] ?? to, to }));
}

/** The box round a straight piece. */
export function boxOfPiece({ from, to }: Piece): WordBox {
  return {
    at: { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 },
    width: Math.abs(to.x - from.x),
    height: Math.abs(to.y - from.y),
  };
}

/** Things kept in the square cells of the picture their boxes touch, to ask only what stands near. */
export interface Grid<T> {
  readonly add: (item: T, box: WordBox) => void;
  readonly near: (box: WordBox) => ReadonlySet<T>;
}

export function gridOf<T>(cell: number): Grid<T> {
  const cells = new Map<string, T[]>();
  const keysOf = (box: WordBox): readonly string[] => {
    const [left, right] = [box.at.x - box.width / 2, box.at.x + box.width / 2].map((x) =>
      Math.floor(x / cell),
    );
    const [top, bottom] = [box.at.y - box.height / 2, box.at.y + box.height / 2].map((y) =>
      Math.floor(y / cell),
    );
    const keys: string[] = [];
    for (let x = left ?? 0; x <= (right ?? 0); x += 1) {
      for (let y = top ?? 0; y <= (bottom ?? 0); y += 1) {
        keys.push(`${String(x)} ${String(y)}`);
      }
    }
    return keys;
  };
  return {
    add: (item, box) => {
      for (const key of keysOf(box)) {
        const found = cells.get(key);
        if (found === undefined) {
          cells.set(key, [item]);
        } else {
          found.push(item);
        }
      }
    },
    near: (box) => new Set(keysOf(box).flatMap((key) => cells.get(key) ?? [])),
  };
}

/** Whether a straight piece passes through a box (Liang and Barsky's clipping). */
export function crosses({ from, to }: Piece, box: WordBox): boolean {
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
