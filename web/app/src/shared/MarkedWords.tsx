import { part, partOf } from "@bugaboo/ui";

import { wordParts, type WordPart } from "./editing/compare.ts";

/** A key for a stretch: its place and its words. */
function keyOfStretch(stretch: WordPart, at: number): string {
  return [at.toString(), stretch.text].join(":");
}

/** A paragraph with the words that the other text does not have marked (*Show changes*, M3-F54). */
export function MarkedWords({ text, other }: { readonly text: string; readonly other: string }) {
  return (
    <p {...partOf(part.issueCompareParagraph)}>
      {wordParts(text, other).map((stretch, at) =>
        stretch.changed ? (
          <mark key={keyOfStretch(stretch, at)} {...partOf(part.issueCompareChanged)}>
            {stretch.text}
          </mark>
        ) : (
          stretch.text
        ),
      )}
    </p>
  );
}
