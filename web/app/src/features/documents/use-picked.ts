import { useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { compareOptions } from "./reads.ts";

/** How many versions *Compare* takes: two, the one before and the one after. */
export const COMPARED = 2;

/** What the versions picked for *Compare* are, and how to pick one more or let one go. */
export interface Picking {
  readonly picked: readonly number[];
  /** Two are picked: no more can be. */
  readonly full: boolean;
  /** The older and the newer of the two picked; none before there are two. */
  readonly pair: readonly [number, number] | undefined;
  readonly pick: (number: number, on: boolean) => void;
}

/** The picks the list still holds: one of a version it no longer holds (deleted, or the list was read again) is dropped. */
export function stillPicked(
  chosen: readonly number[],
  available: readonly number[],
): readonly number[] {
  return chosen.filter((number) => available.includes(number));
}

/**
 * The numbers of the versions picked for *Compare*, at most two. A pick of a version that the list no longer holds (it
 * was deleted, or the list was read again) is dropped: `available` are the numbers the list holds now.
 */
export function usePickedVersions(available: readonly number[]): Picking {
  const [chosen, setPicked] = useState<readonly number[]>([]);
  const picked = stillPicked(chosen, available);
  const [older, newer] = picked.toSorted((one, other) => one - other);
  return {
    picked,
    full: picked.length >= COMPARED,
    pair: older === undefined || newer === undefined ? undefined : ([older, newer] as const),
    pick: (number: number, on: boolean): void => {
      setPicked((before) => (on ? [...before, number] : before.filter((each) => each !== number)));
    },
  };
}

/** Reads the two picked versions at once, so *Compare* opens with them in hand; nothing is read before two are picked. */
export function usePrefetchedComparison(
  project: string,
  document: string,
  pair: readonly [number, number] | undefined,
): void {
  const [older, newer] = pair ?? [0, 0];
  useQuery({ ...compareOptions(project, document, older, newer), enabled: pair !== undefined });
}
