import { useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import {
  addShownCards,
  cellKey,
  readMoreCards,
  useBoardRead,
  type Board,
  type BoardAsk,
  type BoardCard,
  type BoardCell,
} from "./board-data.ts";

/** What stands in one cell of the board: its cards so far, how many it holds, and where the next ones start. */
export interface CellView {
  readonly cards: readonly BoardCard[];
  readonly count: number;
  readonly next: string | null;
}

/** What the screen draws and does with a board that was read. */
export interface BoardModel {
  readonly board: Board;
  readonly cellOf: (column: number, row: number | null) => CellView;
  /** *Show more* of one cell. */
  readonly showMore: (column: number, row: number | null) => void;
  /** The cell whose next cards are on their way, by `cellKey`. */
  readonly pending: string | null;
  /** Why *Show more* failed, in words. */
  readonly problem: string | null;
  /** Every card shown, by the ID of its issue. */
  readonly cardOf: (issue: string) => BoardCard | undefined;
}

/** The cell of a board at a column and a row, the cards *Show more* added to it included. */
function cellAt(board: Board, column: number, row: number | null): BoardCell | undefined {
  return board.cells.find((each) => each.column === column && each.row === row);
}

/** What the screen draws for one cell. */
function viewOf(board: Board) {
  return (column: number, row: number | null): CellView => {
    const cell = cellAt(board, column, row);
    return { cards: cell?.cards ?? [], count: cell?.count ?? 0, next: cell?.next_cursor ?? null };
  };
}

/** *Show more* of one cell, and the cell that is waiting for its cards. */
function useFurther(ask: BoardAsk) {
  const [pending, setPending] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const more = (cell: BoardCell, cursor: string): void => {
    setPending(cellKey(cell.column, cell.row ?? null));
    setProblem(null);
    readMoreCards(ask, cursor)
      .then((next) => {
        addShownCards(ask, cell, next);
      })
      .catch((error: unknown) => {
        setProblem(messageOf(error));
      })
      .finally(() => {
        setPending(null);
      });
  };
  return { pending, problem, more };
}

/**
 * The board of a search. Server data stays in the query cache, with the cards that *Show more*
 * added to each cell: a board read again reads them again, so what was shown stays.
 */
export function useBoard(ask: BoardAsk) {
  const read = useBoardRead(ask);
  const { pending, problem, more } = useFurther(ask);
  const board = read.data;
  const model: BoardModel | undefined =
    board === undefined
      ? undefined
      : {
          board,
          pending,
          problem,
          cellOf: viewOf(board),
          cardOf: (issue) =>
            board.cells.flatMap((cell) => cell.cards).find((card) => card.issue.id === issue),
          showMore: (column, row) => {
            const cell = cellAt(board, column, row);
            if (cell?.next_cursor !== undefined && cell.next_cursor !== null) {
              more(cell, cell.next_cursor);
            }
          },
        };
  return { read, model };
}

export { cellKey };
