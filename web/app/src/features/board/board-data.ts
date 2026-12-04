import { cardsMax, dataOf, type Schema } from "@bugaboo/api-client";
import { keepPreviousData, useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import type { BoardOptions } from "../../shared/list-view.ts";
import { queryClient } from "../../shared/query-client.ts";
import { queryKeys } from "../../shared/query-keys.ts";

/** A board as the server sends it: columns, rows and the first cards of every cell. */
export type Board = Schema<"BoardPageBody">;
export type BoardCard = Schema<"BoardCardBody">;
export type BoardCell = Schema<"BoardCellBody">;
export type BoardColumn = Schema<"BoardColumnBody">;
export type BoardRow = Schema<"BoardRowBody">;
/** Where a card may go, or why not (`may_move` of the workflow, judged by the server). */
export type CardMove = Schema<"CardMoveBody">;

/** How many cards one cell holds at first (1 to 50): *Show more* reads the next ones. */
export const cardsPerCell = 20;

/** What a board is of: a search, where it looks, and the options of its view. */
export interface BoardAsk {
  /** The canonical text of the search. */
  readonly text: string;
  /** The ID of the project it looks in; none looks in every project the person sees. */
  readonly within: string | undefined;
  readonly options: BoardOptions;
}

/** The name of a cell, from its column and its row (a board without rows has the row `null`). */
export function cellKey(column: number, row: number | null): string {
  return `${String(column)}.${row === null ? "-" : String(row)}`;
}

/** The body of a request for the board: the cursor of one cell for *Show more*, none for the whole board. */
function bodyOf(ask: BoardAsk, more?: string, limit = cardsPerCell) {
  const { card_limits: limits, columns, rows, only_this_project: only } = ask.options;
  return {
    search_text: ask.text,
    ...(ask.within === undefined ? {} : { project: ask.within }),
    board: {
      columns,
      rows,
      only_this_project: only ?? false,
      card_limits: (limits ?? []).map(({ column, limit: most }) => ({ column, limit: most })),
    },
    limit,
    ...(more === undefined ? {} : { more }),
  };
}

/** The key of the board of `ask` in the query cache. */
function boardKeyOf(ask: BoardAsk) {
  return queryKeys.search.board(ask.text, ask.within ?? "", JSON.stringify(ask.options));
}

/** The next cards of the cell whose cursor this is (*Show more*), with the cursor after them. */
export async function readMoreCards(
  ask: BoardAsk,
  cursor: string,
  limit = cardsPerCell,
): Promise<BoardCell | undefined> {
  const page: Board = dataOf(
    await api.client.POST("/api/v1/board", { body: bodyOf(ask, cursor, limit) }),
  );
  return page.cells[0];
}

/** `count` cards after `cursor`, a page at a time, and the cursor after them (`null` at the end of the cell). */
async function readFurther(
  ask: BoardAsk,
  cursor: string | null | undefined,
  count: number,
): Promise<{ readonly added: readonly BoardCard[]; readonly cursor: string | null }> {
  if (cursor === null || cursor === undefined || count <= 0) {
    return { added: [], cursor: cursor ?? null };
  }
  const page = await readMoreCards(ask, cursor, Math.min(count, cardsMax));
  if (page === undefined || page.cards.length === 0) {
    return { added: [], cursor };
  }
  const rest = await readFurther(ask, page.next_cursor, count - page.cards.length);
  return { added: [...page.cards, ...rest.added], cursor: rest.cursor };
}

/** What the count of shown cards needs of a board: its cells with their places and cards. */
interface Cached {
  readonly cells: readonly {
    readonly column: number;
    readonly row?: number | null | undefined;
    readonly cards: readonly unknown[];
  }[];
}

/**
 * How many cards of `cell` the board in the cache shows beyond the first page: what *Show more* added. A cell the cache
 * does not hold, or holds in one page, has none.
 */
export function shownBeyond(
  cached: Cached | undefined,
  cell: Pick<BoardCell, "column" | "row">,
): number {
  const found = cached?.cells.find((each) => each.column === cell.column && each.row === cell.row);
  return Math.max(0, (found?.cards.length ?? 0) - cardsPerCell);
}

/**
 * A cell as it was read, with as many cards after its first page as the board in the cache shows now (what *Show more*
 * added), read again as one page. The count is taken from the cache again when the cards are in, so a *Show more* that
 * finished while the board was read is not lost.
 */
async function withShown(ask: BoardAsk, cell: BoardCell): Promise<BoardCell> {
  const cached = (): Board | undefined => queryClient.getQueryData<Board>(boardKeyOf(ask));
  const missing = shownBeyond(cached(), cell) - Math.max(0, cell.cards.length - cardsPerCell);
  if (missing <= 0 || cell.next_cursor === undefined || cell.next_cursor === null) {
    return cell;
  }
  const { added, cursor } = await readFurther(ask, cell.next_cursor, missing);
  if (added.length === 0) {
    return cell;
  }
  return withShown(ask, { ...cell, cards: [...cell.cards, ...added], next_cursor: cursor });
}

/** The board of a search: its cells read as one page each, with what *Show more* showed in them. */
async function readBoard(ask: BoardAsk): Promise<Board> {
  const first: Board = dataOf(await api.client.POST("/api/v1/board", { body: bodyOf(ask) }));
  return { ...first, cells: await Promise.all(first.cells.map((cell) => withShown(ask, cell))) };
}

/** The board of a search, read again after any change of an issue (its key starts with the lists'). */
export function useBoardRead(ask: BoardAsk) {
  return useQuery({
    queryKey: boardKeyOf(ask),
    placeholderData: keepPreviousData,
    queryFn: () => readBoard(ask),
  });
}

/**
 * Puts the next cards of a cell into the board that was read: the board in the cache is what a read again counts
 * the cards of. `cell` is what *Show more* answered.
 */
export function addShownCards(ask: BoardAsk, before: BoardCell, cell: BoardCell | undefined): void {
  const cards = cell?.cards ?? [];
  queryClient.setQueryData<Board>(boardKeyOf(ask), (board) =>
    board === undefined
      ? board
      : {
          ...board,
          cells: board.cells.map((each) =>
            each.column === before.column && each.row === before.row
              ? {
                  ...each,
                  cards: [...each.cards, ...cards],
                  next_cursor: cell?.next_cursor ?? null,
                }
              : each,
          ),
        },
  );
}

/** Reads every board again: a card moved, or the person asked for it (*Refresh*). */
export function refreshBoards(): Promise<void> {
  return queryClient.invalidateQueries({ queryKey: queryKeys.search.board() });
}

/** The projects of the cards of a board, each once, in the order they first stand. */
export function cardProjects(board: Board | undefined): readonly Schema<"ProjectRef">[] {
  const found = new Map<string, Schema<"ProjectRef">>();
  for (const card of (board?.cells ?? []).flatMap((cell) => cell.cards)) {
    const project = card.issue.project;
    if (project !== undefined && project !== null && !found.has(project.id)) {
      found.set(project.id, project);
    }
  }
  return [...found.values()];
}
