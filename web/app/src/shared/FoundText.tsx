import { foundParts, part, partOf } from "@bugaboo/ui";

export interface FoundTextProps {
  readonly text: string;
  /** What was typed: the letters of the text that match a word of it are marked. */
  readonly query: string;
}

/**
 * A text with the letters that match what was typed marked in the color `found` (UX R4), the one
 * color that means "matches what you typed". The marks are `mark` elements, so a screen reader can
 * tell them, and forced colors draw them in the system's colors of marks.
 */
export function FoundText({ text, query }: FoundTextProps) {
  let start = 0;
  return foundParts(text, query).map((piece) => {
    // Where a piece starts in the text names it among the pieces of that text.
    const key = String(start);
    start += piece.text.length;
    return piece.found ? (
      <mark key={key} {...partOf(part.found)}>
        {piece.text}
      </mark>
    ) : (
      <span key={key}>{piece.text}</span>
    );
  });
}
