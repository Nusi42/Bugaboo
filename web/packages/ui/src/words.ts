const gaps = /(\s+)/u;

/** The words of a text and the white space between them, in order; no piece is empty. */
export function wordsAndGaps(text: string): readonly string[] {
  return text.split(gaps).filter((piece) => piece !== "");
}

/** Whether a piece of [`wordsAndGaps`] is white space and not a word. */
export function isGap(piece: string): boolean {
  return /^\s/u.test(piece);
}

/** The words of a text without the white space between them, in order; no word is empty. */
export function wordsOnly(text: string): readonly string[] {
  return wordsAndGaps(text).filter((piece) => !isGap(piece));
}

/** Whether every word of the query is in the text, in any order and in any case (a search box). */
export function containsEveryWord(text: string, query: string): boolean {
  const lower = text.toLowerCase();
  return wordsOnly(query.toLowerCase()).every((word) => lower.includes(word));
}

/** A piece of a text, and whether it matches what was typed. */
export interface FoundPiece {
  readonly text: string;
  readonly found: boolean;
}

/**
 * The text in pieces, the letters that match a word of the query marked as found (UX R4): every
 * place of every word, in any case; marks that touch or overlap are one. A text whose letters change
 * their number in lower case is not marked, so a mark never stands on the wrong letters.
 */
export function foundParts(text: string, query: string): readonly FoundPiece[] {
  if (text === "") {
    return [];
  }
  const lower = text.toLowerCase();
  const found = Array.from({ length: text.length }, () => false);
  if (lower.length === text.length) {
    for (const word of wordsOnly(query.toLowerCase())) {
      for (let at = lower.indexOf(word); at >= 0; at = lower.indexOf(word, at + 1)) {
        found.fill(true, at, at + word.length);
      }
    }
  }
  const pieces: FoundPiece[] = [];
  let start = 0;
  for (let at = 1; at <= text.length; at += 1) {
    if (at === text.length || found[at] !== found[start]) {
      pieces.push({ text: text.slice(start, at), found: found[start] === true });
      start = at;
    }
  }
  return pieces;
}
