import { textByKey } from "@bugaboo/messages";
import type { Mistake } from "@bugaboo/wasm-search";

/** What a mistake offers instead of the wrong word (*Use "priority"*): the word as people read it, and how it is put in. */
export interface OfferedFix {
  /** The word that was meant, for the button. */
  readonly word: string;
  /** The key of the message that says the mistake without asking what was meant. */
  readonly key: string;
}

/** What a mistake offers instead of the wrong word, when the search module found a word that is close. */
export function offeredFix(mistake: Mistake): OfferedFix | undefined {
  const [word] = mistake.suggestions;
  return mistake.fix === null || word === undefined ? undefined : { word, key: mistake.fix.key };
}

/**
 * The words of a mistake of a search, in plain words. The search module makes the key of a mistake
 * (`search.mistake.*`), so no code names it as a string; it is named here by a template, which is how
 * the message catalog learns that only this feature shows these texts: they load with the search and
 * stay off the first page (ADR-0028). A key from another area is looked up as it is. When the word
 * that was meant stands beside it as a button (`offered`), the message that does not ask is used.
 */
export function mistakeText(mistake: Mistake, offered?: OfferedFix): string {
  const key = offered === undefined ? mistake.key : offered.key;
  const [, name] = /^search\.mistake\.(.+)$/u.exec(key) ?? [];
  return textByKey(name === undefined ? key : `search.mistake.${name}`, mistake.args);
}

/**
 * The text with the wrong word of the mistake replaced by the text the search module gives for the
 * word that was meant, written as the language reads it (in quotes where it must be). The module
 * gives its places in units of the string already. A mistake without one leaves the text as it is.
 */
export function withFix(text: string, mistake: Mistake): string {
  if (mistake.fix === null) {
    return text;
  }
  return text.slice(0, mistake.span.start) + mistake.fix.insert + text.slice(mistake.span.end);
}
