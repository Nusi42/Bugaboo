import { useEffect, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { StatusPill } from "@bugaboo/ui";

import {
  type ChipAnswers,
  type ChipFacts,
  type ChipPlace,
  type ChipReader,
  type ChipWatch,
} from "./chips.ts";

/** What the server said about each ID asked so far: its facts, or `null` for an ID that stays text. */
type Answers = ChipAnswers;

/** Asks the server about the IDs of the chips it has not been asked about, a few at a time. */
function useAnswers(
  places: readonly ChipPlace[],
  reader: ChipReader,
  known: Answers | undefined,
): Answers {
  // What the screen knew already is drawn at once, and never asked again.
  const [answers, setAnswers] = useState<Answers>(known ?? {});
  const [asked] = useState(() => new Set<string>(Object.keys(known ?? {})));
  useEffect(() => {
    const ids = [...new Set(places.map((place) => place.id))].filter((id) => !asked.has(id));
    if (ids.length === 0) {
      return;
    }
    for (const id of ids) {
      asked.add(id);
    }
    void reader(ids).then(
      (found) => {
        setAnswers((before) => ({
          ...before,
          ...Object.fromEntries(ids.map((id) => [id, found[id] ?? null])),
        }));
      },
      () => {
        // The question is asked again when the chip is drawn again; until then it shows its ID.
        for (const id of ids) {
          asked.delete(id);
        }
      },
    );
  }, [places, reader, asked]);
  return answers;
}

/**
 * The status and the title of one chip, in its place, once the server has answered. Until then,
 * and for an ID the reader may not see, the chip is its ID alone.
 */
function ChipFactsView({
  place,
  facts,
}: {
  readonly place: ChipPlace;
  readonly facts: ChipFacts | null | undefined;
}) {
  if (facts === undefined || facts === null) {
    return null;
  }
  return createPortal(
    <>
      <StatusPill group={facts.group} label={facts.status} />
      {facts.title}
    </>,
    place.slot,
  );
}

/** The status and the title of every chip of the editor, drawn into their places. */
export function ChipStatus({
  views,
  reader,
  known,
}: {
  readonly views: ChipWatch;
  readonly reader: ChipReader;
  /** What the screen was told already of the chips of the text. */
  readonly known: Answers | undefined;
}) {
  const places = useSyncExternalStore(views.subscribe, views.snapshot);
  const answers = useAnswers(places, reader, known);
  return places.map((place) => (
    <ChipFactsView key={place.serial} place={place} facts={answers[place.id]} />
  ));
}
