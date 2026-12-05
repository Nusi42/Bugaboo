import { t } from "@bugaboo/messages";
import { doNothing, part, partOf, SearchField } from "@bugaboo/ui";
import { useEffect, useRef, useState } from "react";

import { withWords, wordsOfSearch } from "../../shared/title-search.ts";
import { typingPauseMs, useLater } from "../../shared/use-later.ts";
import type { SearchBarState } from "./use-search-bar.ts";

/** The field of the words box, whose words and care for them come from where it stands. */
function WordsField(props: {
  readonly value: string;
  readonly isDisabled: boolean;
  readonly onChange: (next: string) => void;
}) {
  return (
    <SearchField
      label={t("search.bar.words")}
      hideLabel
      // The hint stays short, so no box cuts it; what the box finds is said whole to screen readers.
      placeholder={t("search.bar.words")}
      description={t("search.bar.words-description")}
      clearLabel={t("search.bar.words-clear")}
      {...props}
    />
  );
}

/** The words of a box that waits. */
const noWords = "";

/** The words box in its place while the bar is read, as high as the box that comes: nothing beside it moves then (UX §6.4). */
export function WaitingWordsBox() {
  return (
    <div {...partOf(part.searchWords)}>
      <WordsField value={noWords} isDisabled onChange={doNothing} />
    </div>
  );
}

export interface WordsBoxProps {
  readonly bar: SearchBarState;
}

/**
 * The words box (UX §4.3, QRY-02): the first thing of every search bar, which finds issues by the
 * words of their title and description without the search language. After a pause in typing it
 * writes its one condition into the search, which Advanced search shows like any other, and the box
 * follows the search when it changes elsewhere (Advanced search, back, a link). While the text of
 * the search has a mistake there is no tree to write into: the box waits, in its place.
 */
export function WordsBox({ bar }: WordsBoxProps) {
  const { search } = bar;
  // The words of the search: none to read while the text has a mistake, and then the box keeps what it showed.
  const read = wordsOfSearch(search);
  const [words, setWords] = useState(read ?? "");
  const later = useLater();
  // The search the words are written into when the pause ends: the newest, not the one of the key.
  const latest = useRef(search);
  useEffect(() => {
    latest.current = search;
  });
  // The words of the search as the box last saw them: a change from elsewhere is shown in the box.
  const seen = useRef(read ?? "");
  useEffect(() => {
    if (read !== null && read !== seen.current) {
      seen.current = read;
      later.cancel();
      setWords(read);
    }
  }, [read, later]);
  return (
    <div {...partOf(part.searchWords)}>
      <WordsField
        value={words}
        isDisabled={search === null}
        onChange={(next) => {
          setWords(next);
          later.schedule(typingPauseMs, () => {
            const now = latest.current;
            if (now !== null && next.trim() !== seen.current) {
              seen.current = next.trim();
              bar.change(withWords(now, next));
            }
          });
        }}
      />
    </div>
  );
}
