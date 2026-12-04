import { t } from "@bugaboo/messages";
import { Button, buttonLook, part, partOf } from "@bugaboo/ui";
import type { Mistake } from "@bugaboo/wasm-search";

import { mistakeText, suggestionOf, withSuggestion } from "./mistake-text.ts";
import { isUnfinished } from "./unfinished.ts";

export interface MistakeListProps {
  /** The ID of the list, which the box names with `aria-describedby`. */
  readonly id: string;
  readonly mistakes: readonly Mistake[];
  /** Where the text ends while the person is still typing at it; none once they have left the box. */
  readonly unfinishedAt?: number | undefined;
  /** The text the mistakes are in, and what takes it with a wrong word put right (*Use "priority"*). */
  readonly fix?: Fix | undefined;
}

/** The text the mistakes are in, and what takes it once a wrong word is put right. */
export interface Fix {
  readonly text: string;
  readonly onFixed: (text: string) => void;
}

/** What tells one mistake from the others: where it is and which it is. */
function mistakeKey(mistake: Mistake): string {
  return `${String(mistake.span.start)}:${mistake.key}`;
}

/**
 * The words of one mistake. *Did you mean* is a button that puts the word right and runs the search
 * (UX §4.3, §6.1), not a question to read and type out.
 */
function MistakeWords({
  mistake,
  fix,
}: {
  readonly mistake: Mistake;
  readonly fix: Fix | undefined;
}) {
  const offered = fix === undefined ? undefined : suggestionOf(mistake);
  if (offered === undefined || fix === undefined) {
    return mistakeText(mistake);
  }
  return (
    <>
      {mistakeText(mistake, offered)}
      <Button
        look={buttonLook.quiet}
        onPress={() => {
          fix.onFixed(withSuggestion(fix.text, mistake, offered));
        }}
      >
        {t("search.mistake.use", { suggestion: offered })}
      </Button>
    </>
  );
}

/**
 * What is wrong with the text, in plain words (UX design section 4.3). The words of a mistake are
 * the person's own text, put into the message as text: React draws them as text, so a tag or an
 * attribute in a field name is shown as typed and never runs (WP-02 review).
 */
export function MistakeList({ id, mistakes, unfinishedAt, fix }: MistakeListProps) {
  if (mistakes.length === 0) {
    return null;
  }
  return (
    <ul {...partOf(part.searchMistakes)} id={id}>
      {mistakes.map((mistake) => (
        <li
          key={mistakeKey(mistake)}
          {...partOf(part.searchMistake, {
            variants: isUnfinished(mistake, unfinishedAt) ? ["hint"] : [],
          })}
        >
          <MistakeWords mistake={mistake} fix={fix} />
        </li>
      ))}
    </ul>
  );
}
