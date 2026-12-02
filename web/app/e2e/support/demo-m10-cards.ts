import { dataOf, type Schema } from "@bugaboo/api-client";
import { expect } from "@playwright/test";

import { listWord } from "../../src/shared/list-columns.ts";
import { savedSearchAddress } from "../../src/shared/paths.ts";
import { signInThroughApi, type ApiSession } from "./accounts.ts";
import { saveBoard, statusNames, statusOfIssue } from "./board.ts";
import { type Instance, views } from "./demo-m10-common.ts";
import { type SamplePerson } from "./sample.ts";

// The board of the plan of the sample as the exit demo of M10 reads it (`demo-m10-board.ts`): its
// options, and the cards of its first page that a step moves.

/** The search word of the field of the rows of the board of the plan. */
const rowsWord = new Map<string, string>(Object.entries(listWord)).get(views.board.rows) ?? null;

/** The options of the board of the plan of the sample: columns by status, rows by person, the card limit. */
export const boardOptions: Schema<"BoardOptionsBody"> = {
  columns: null,
  rows: rowsWord,
  card_limits: [{ column: statusNames.progress, limit: views.board.cardLimit }],
};

/** The cards of the first page of the board that the step moves, as the person reads the board. */
export interface Chosen {
  /** A card of *Open* that goes to *In progress* without asking and cannot go to *Done* straight. */
  readonly plain: string;
  /** A card of *Open* whose status change to *In progress* asks for a value: a Task of *Shop*. */
  readonly asking: string;
}

/** The board of the plan as the person of the session reads it, the first page of each cell. */
async function boardAs(session: ApiSession): Promise<Schema<"BoardPageBody">> {
  return dataOf(
    await session.client.POST("/api/v1/board", {
      body: {
        search_text: views.board.text,
        board: {
          columns: boardOptions.columns,
          rows: boardOptions.rows,
          card_limits: (boardOptions.card_limits ?? []).map(({ column, limit }) => ({
            column,
            limit,
          })),
        },
      },
    }),
  );
}

/** The places of the columns *Open*, *In progress* and *Done* of a board. */
function placesOf(board: Schema<"BoardPageBody">): readonly number[] {
  return [statusNames.open, statusNames.progress, statusNames.done].map((name) =>
    board.columns.findIndex((column) => column.key === name),
  );
}

/** What a card may do in a column: go there, and whether the status change asks for a value; `undefined` if refused. */
type Offer = "goes" | "asks" | undefined;

/** The offer of each column for each card of a column of the first page, by Issue ID and column. */
function offersIn(
  board: Schema<"BoardPageBody">,
  column: number,
): ReadonlyMap<string, ReadonlyMap<number, Offer>> {
  const offers = new Map<string, Map<number, Offer>>();
  // Row by row from the top, so the cards chosen stand as near the heads of the columns as they can.
  const cells = board.cells.toSorted((one, other) => (one.row ?? 0) - (other.row ?? 0));
  for (const cell of cells) {
    if (cell.column !== column) {
      continue;
    }
    for (const card of cell.cards) {
      const ofCard = new Map<number, Offer>();
      for (const move of card.moves) {
        const offer = move.needs.length > 0 ? "asks" : "goes";
        ofCard.set(move.column, move.refused === null ? offer : undefined);
      }
      offers.set(card.issue.readable_id ?? "", ofCard);
    }
  }
  return offers;
}

/** Finds the cards the step moves on the first page of the board, as the person of the session reads it. */
async function chooseCards(session: ApiSession): Promise<Chosen> {
  const board = await boardAs(session);
  const [open = -1, progress = -1, done = -1] = placesOf(board);
  let plain = "";
  let asking = "";
  for (const [key, of] of offersIn(board, open)) {
    if (plain === "" && of.get(progress) === "goes" && of.get(done) === undefined) {
      plain = key;
    }
    if (asking === "" && of.get(progress) === "asks") {
      asking = key;
    }
  }
  expect(plain).not.toBe("");
  expect(asking).not.toBe("");
  return { plain, asking };
}

/** How many cards the server counts in *In progress* for the person of the session. */
async function inProgressCount(session: ApiSession): Promise<number> {
  const board = await boardAs(session);
  return board.columns[placesOf(board)[1] ?? -1]?.count ?? 0;
}

/** The board of the plan saved by a person for themselves, the cards a step moves on it and how many *In progress* holds. */
export interface SavedBoard extends Chosen {
  /** The address of the saved board. */
  readonly address: string;
  /** How many cards *In progress* holds before the step. */
  readonly count: number;
  /** The status of an issue now, as the person reads it. */
  readonly statusOf: (key: string) => Promise<string | undefined>;
}

/** Saves the board of the plan of the sample for a person, as they save a search shown as a board. */
export async function saveTheBoard(server: Instance, person: SamplePerson): Promise<SavedBoard> {
  const session = await signInThroughApi(server, person);
  const id = await saveBoard(session, views.board.name, boardOptions, views.board.text);
  const chosen = await chooseCards(session);
  const count = await inProgressCount(session);
  await session.dispose();
  return {
    ...chosen,
    address: savedSearchAddress(id),
    count,
    statusOf: async (key) => {
      const reader = await signInThroughApi(server, person);
      const status = await statusOfIssue(reader, key);
      await reader.dispose();
      return status;
    },
  };
}
