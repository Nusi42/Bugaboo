import { t } from "@bugaboo/messages";
import { part, partOf, SearchField, useLayout } from "@bugaboo/ui";
import { useEffect, useRef, useState } from "react";

import { withWords, wordsOfSearch } from "../../shared/title-search.ts";
import { typingPauseMs, useLater } from "../../shared/use-later.ts";
import type { SearchBarState } from "./use-search-bar.ts";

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
      <SearchField
        label={t("search.bar.words")}
        hideLabel
        // A phone's box is too narrow for the whole hint; its name for screen readers stays whole.
        placeholder={useLayout() === "phone" ? t("search.bar.words-short") : t("search.bar.words")}
        clearLabel={t("search.bar.words-clear")}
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
