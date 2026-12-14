import { isSafeHtml, trustedTypesPolicyName, type SafeHtml } from "@bugaboo/api-client";
import { createContext, useContext, useLayoutEffect, useRef, type RefObject } from "react";

/*
 * The one Trusted Types policy of the app (SEC-13, ADR-0011). Its name is written once, in
 * `bb-api-words`, where the content security policy of the server takes it from too; a browser
 * refuses to set HTML from a string by any other way.
 */

/**
 * The part of the Trusted Types interface that is used here (the compiler's own list of types does
 * not have it yet). A value the policy makes is `TrustedHTML`; the browser takes it where it takes
 * a string, so it is typed as the string it stands for.
 */
interface TrustedTypes {
  createPolicy(
    name: string,
    rules: { readonly createHTML: (written: string) => string },
  ): { readonly createHTML: (written: string) => string };
}

function isTrustedTypes(value: unknown): value is TrustedTypes {
  return (
    typeof value === "object" &&
    value !== null &&
    "createPolicy" in value &&
    typeof value.createPolicy === "function"
  );
}

/** The words a screen reader hears for the box of an item of a checklist (the app gives them at its root). */
export interface ChecklistWords {
  readonly done: string;
  readonly notDone: string;
}

/** The words of the boxes of checklists, for every text of a person the app shows. */
export const ChecklistWordsContext = createContext<ChecklistWords>({ done: "", notDone: "" });

let policy: ReturnType<TrustedTypes["createPolicy"]> | undefined;

/**
 * The HTML as the browser wants it. The text that comes here is only ever what `bb-markdown`
 * wrote, on the server or in the browser's WebAssembly: it is made safe there, so this policy
 * hands the string on as it is. A browser without Trusted Types takes the plain string.
 */
function trustedHtml(html: string): string {
  const types: unknown = Reflect.get(globalThis, "trustedTypes");
  if (!isTrustedTypes(types)) {
    return html;
  }
  policy ??= types.createPolicy(trustedTypesPolicyName, { createHTML: (written) => written });
  return policy.createHTML(html);
}

/**
 * The name the box of an item of a checklist gets: whether the item is done. Outside the root of the app there are no
 * words, and the box gets no name rather than an empty one.
 */
export function checklistLabel(checked: boolean, words: ChecklistWords): string | undefined {
  const label = checked ? words.done : words.notDone;
  return label === "" ? undefined : label;
}

/**
 * The element to put HTML in: its content is the HTML, set through the policy. This is the one
 * place in the app that sets HTML from a string (SEC-RICHTEXT); only `MarkdownView` uses it.
 */
export function useHtml(safe: SafeHtml): RefObject<HTMLDivElement | null> {
  const box = useRef<HTMLDivElement>(null);
  const html = isSafeHtml(safe) ? safe.html : "";
  const words = useContext(ChecklistWordsContext);
  useLayoutEffect(() => {
    if (box.current !== null) {
      box.current.innerHTML = trustedHtml(html);
      // The box of an item of a checklist says whether the item is done; `bb-markdown` has no words of its own.
      for (const item of box.current.querySelectorAll<HTMLInputElement>("input[type=checkbox]")) {
        const label = checklistLabel(item.checked, words);
        if (label !== undefined) {
          item.setAttribute("aria-label", label);
        }
      }
      // A code block that is wider than the text scrolls sideways: the keyboard has to reach it.
      for (const block of box.current.querySelectorAll("pre")) {
        block.tabIndex = 0;
      }
    }
  }, [html, words]);
  return box;
}
