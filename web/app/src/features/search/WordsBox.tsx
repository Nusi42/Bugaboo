import { t } from "@bugaboo/messages";
import { part, partOf, SearchField } from "@bugaboo/ui";
import { useEffect, useRef, useState } from "react";

import { withWords, wordsIn } from "../../shared/title-search.ts";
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
  const written = search === null ? "" : (wordsIn(search)?.words ?? "");
  const [words, setWords] = useState(written);
  const later = useLater();
  // The search the words are written into when the pause ends: the newest, not the one of the key.
  const latest = useRef(search);
  useEffect(() => {
    latest.current = search;
  });
  // The words of the search as the box last saw them: a change from elsewhere is shown in the box.
  const seen = useRef(written);
  useEffect(() => {
    if (written !== seen.current) {
      seen.current = written;
      later.cancel();
      setWords(written);
    }
  }, [written, later]);
  return (
    <div {...partOf(part.searchWords)}>
      <SearchField
        label={t("search.bar.words")}
        hideLabel
        placeholder={t("search.bar.words")}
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
