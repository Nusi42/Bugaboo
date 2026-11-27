import { dataOf, type Schema } from "@bugaboo/api-client";
import { keepPreviousData, useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { queryKeys } from "../../shared/query-keys.ts";
import type { AskedBox } from "./dashboards.ts";
import { placeAtEnd, type GridPlace } from "./grid-layout.ts";

/** What a person answered to what a ready-made box asks: a project (its short name) and a release. */
export interface BoxAnswers {
  readonly project?: string | undefined;
  readonly release?: Schema<"ReleaseRefBody"> | undefined;
}

/** Whether everything a box asks is answered: a project, and for a box of a release a release too. */
export function isAnswered(asks: Schema<"BoxAsks">, answers: BoxAnswers): boolean {
  return answers.project !== undefined && (asks === "project" || answers.release !== undefined);
}

/**
 * The ready-made boxes, in the order *Add box* offers them (ADR-0050, decision 4); with answers, the
 * boxes they answer read them in their search, written in by the server.
 */
export function useReadyMadeBoxes(answers: BoxAnswers = {}, enabled = true) {
  const { project, release } = answers;
  return useQuery({
    queryKey: queryKeys.dashboards.readyMade(project, release?.id),
    enabled,
    placeholderData: keepPreviousData,
    queryFn: async () =>
      dataOf(
        await api.client.GET("/api/v1/dashboards/ready-made-boxes", {
          params: {
            query: {
              ...(project === undefined ? {} : { project }),
              ...(release === undefined ? {} : { release: release.id }),
            },
          },
        }),
      ),
  });
}

/** A box asked for where a new box goes: under every box, in its own size. */
export function atEnd(box: AskedBox, places: readonly GridPlace[]): AskedBox {
  return { ...box, id: null, ...placeAtEnd(places, box) };
}
