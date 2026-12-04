import type { Expr, Search, SearchLanguage } from "@bugaboo/wasm-search";

import { listWord } from "./list-columns.ts";
import {
  changeFilter,
  fieldFilter,
  filtersOf,
  joinedOr,
  membersOf,
  nowhere,
  removeFilter,
  withFilters,
} from "./search-tree.ts";

/** The word of the field whose text the finders look in: only the title, not the long texts. The word is the list's (`listWord`). */
export const titleWord = listWord.title;

/**
 * The search `title contains "<words>"` as the search language writes it, so a quote in the words
 * cannot become part of the language. The last word is a start while it is being typed (`logi`
 * finds `login`), as far as the language lets a start be short. Nothing when the text holds no word.
 */
export function titleSearchText(
  language: Pick<SearchLanguage, "print" | "openLastWord">,
  words: string,
): string | undefined {
  if (words.trim() === "") {
    return undefined;
  }
  // The last word is still being typed unless a space follows it.
  const text = language.openLastWord(words.trimStart()).trimEnd();
  return language.print({
    filter: fieldFilter(titleWord, {
      type: "contains",
      text: { text, span: nowhere },
      span: nowhere,
    }),
    sort: [],
    span: nowhere,
  });
}

/** The word of the long text the words box looks in besides the title. */
const descriptionWord = listWord.description;

/** `<field> contains "<words>"`. */
function containsFilter(word: string, words: string): Expr {
  return fieldFilter(word, {
    type: "contains",
    text: { text: words, span: nowhere },
    span: nowhere,
  });
}

/**
 * The condition of the words box (UX §4.3): `title contains "<words>" or description contains
 * "<words>"`. It is an ordinary filter of the tree, so the printer writes it and Advanced search
 * reads it like any other; nothing for words that are only space.
 */
export function wordsFilter(words: string): Expr | null {
  const trimmed = words.trim();
  return trimmed === ""
    ? null
    : joinedOr([containsFilter(titleWord, trimmed), containsFilter(descriptionWord, trimmed)]);
}

/** The words a filter is the condition of the words box for, if it is exactly that condition. */
function wordsOfFilter(filter: Expr): string | undefined {
  const [first, second, ...rest] = membersOf(filter);
  if (first?.type !== "field" || second?.type !== "field" || rest.length > 0) {
    return undefined;
  }
  if (first.test.type !== "contains" || second.test.type !== "contains") {
    return undefined;
  }
  const words = first.test.text.text;
  return first.field.word === titleWord &&
    second.field.word === descriptionWord &&
    second.test.text.text === words
    ? words
    : undefined;
}

/** Where the condition of the words box stands among the filters of a search, and its words. */
export interface WordsPlace {
  readonly index: number;
  readonly words: string;
}

/** The condition of the words box in a search: the first filter that is exactly that condition. */
export function wordsIn(search: Search): WordsPlace | undefined {
  const filters = filtersOf(search);
  for (const [index, filter] of filters.entries()) {
    const words = wordsOfFilter(filter);
    if (words !== undefined) {
      return { index, words };
    }
  }
  return undefined;
}

/**
 * The search with the words of the words box: its condition changed where it stands, added before
 * the other filters, or taken away when the words are only space. The order of the results stays.
 */
export function withWords(search: Search, words: string): Search {
  const filter = wordsFilter(words);
  const place = wordsIn(search);
  if (place === undefined) {
    return filter === null ? search : withFilters(search, [filter, ...filtersOf(search)]);
  }
  return filter === null
    ? removeFilter(search, { index: place.index })
    : changeFilter(search, { index: place.index }, filter);
}

/**
 * The words of the words box in a search: its words, none when the search has none, and nothing to
 * read (`null`) while there is no search (a mistake in Advanced search or in the address), so the
 * box keeps what it showed instead of emptying on every key typed there.
 */
export function wordsOfSearch(search: Search | null): string | null {
  return search === null ? null : (wordsIn(search)?.words ?? "");
}
