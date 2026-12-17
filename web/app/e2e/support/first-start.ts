import { cpSync } from "node:fs";

import { copySampleInto, type Sample } from "./sample.ts";

/** The variable that tells the workers of a run where the data folder of the first start is. */
const FIRST_START_VARIABLE = "BB_E2E_FIRST_START";

/** What a server starts on: a sample organization, or (`false`) the data of a first start. */
export type StartingData = Sample | false;

/** Says, to the workers that start after this, that `folder` is what a first start left behind. */
export function shareFirstStart(folder: string): void {
  process.env[FIRST_START_VARIABLE] = folder;
}

/**
 * Puts what a server starts on into the empty `folder`. What a first start leaves behind is the
 * tables, the starting roles and types, the keys and the certificate, and nobody set up yet; the
 * server that starts on it gives out a setup code of its own. Without a first start that was made
 * for the run, the folder stays empty and the server makes all of it itself.
 */
export function copyStartingDataInto(folder: string, data: StartingData): void {
  const first = process.env[FIRST_START_VARIABLE];
  if (data !== false) {
    copySampleInto(folder, data);
  } else if (first !== undefined) {
    cpSync(first, folder, { recursive: true });
  }
}
