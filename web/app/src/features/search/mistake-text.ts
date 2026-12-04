import { textByKey } from "@bugaboo/messages";
import { offsetsOf, type Mistake } from "@bugaboo/wasm-search";

/**
 * The end of the key of a mistake that asks *Did you mean …?*; the key without it says the mistake
 * alone. The search module names both (`search.mistake.unknown-field` and its question).
 */
const DID_YOU_MEAN = "-did-you-mean";

/** The word a mistake offers instead of the wrong one, when it asks *Did you mean …?*. */
export function suggestionOf(mistake: Mistake): string | undefined {
  return mistake.key.endsWith(DID_YOU_MEAN) ? mistake.suggestions[0] : undefined;
}

/**
 * The words of a mistake of a search, in plain words. The search module makes the key of a mistake
 * (`search.mistake.*`), so no code names it as a string; it is named here by a template, which is how
 * the message catalog learns that only this feature shows these texts: they load with the search and
 * stay off the first page (ADR-0028). A key from another area is looked up as it is. When the word
 * that was meant stands beside it as a button (`offered`), the question is left out (UX §4.3).
 */
export function mistakeText(mistake: Mistake, offered?: string): string {
  const key = offered === undefined ? mistake.key : mistake.key.slice(0, -DID_YOU_MEAN.length);
  const [, name] = /^search\.mistake\.(.+)$/u.exec(key) ?? [];
  return textByKey(name === undefined ? key : `search.mistake.${name}`, mistake.args);
}

/** The text with the wrong word of the mistake replaced by the word that was meant. */
export function withSuggestion(text: string, mistake: Mistake, suggestion: string): string {
  const { inString } = offsetsOf(text);
  return (
    text.slice(0, inString(mistake.span.start)) +
    suggestion +
    text.slice(inString(mistake.span.end))
  );
}
