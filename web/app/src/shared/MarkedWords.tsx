import { part, partOf } from "@bugaboo/ui";

import { wordParts, type WordPart } from "./text-compare.ts";

/** A key for a stretch: its place and its words. */
function keyOfStretch(stretch: WordPart, at: number): string {
  return [at.toString(), stretch.text].join(":");
}

/**
 * A paragraph with the words that the other text does not have marked (*Show changes*, M3-F54): underlined, as words that
 * came; with `gone`, struck through, as words that go (the text the other side replaces, UX §4.8).
 */
export function MarkedWords({
  text,
  other,
  gone = false,
}: {
  readonly text: string;
  readonly other: string;
  readonly gone?: boolean;
}) {
  return (
    <p {...partOf(part.textCompareParagraph)}>
      {wordParts(text, other).map((stretch, at) =>
        stretch.changed ? (
          gone ? (
            <del key={keyOfStretch(stretch, at)} {...partOf(part.textCompareGone)}>
              {stretch.text}
            </del>
          ) : (
            <mark key={keyOfStretch(stretch, at)} {...partOf(part.textCompareChanged)}>
              {stretch.text}
            </mark>
          )
        ) : (
          stretch.text
        ),
      )}
    </p>
  );
}
