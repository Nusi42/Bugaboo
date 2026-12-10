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

/** The numbers of the versions picked for *Compare*, at most two. */
export function usePickedVersions(): Picking {
  const [picked, setPicked] = useState<readonly number[]>([]);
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
