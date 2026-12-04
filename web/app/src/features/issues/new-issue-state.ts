import { openOverlay } from "../shell/index.ts";

/** The project the person looked at last: the new-issue form starts with it. */
let lastShortName: string | undefined;

/** Remembers the project whose issues are on screen. */
export function rememberProject(shortName: string): void {
  lastShortName = shortName;
}

/** The short name of the project the person looked at last, if any. */
export function lastProject(): string | undefined {
  return lastShortName;
}

/** The title the next new-issue form starts with: the words of Quick search when it found nothing. */
let startTitle = "";

/**
 * The title the form that opens now starts with. It is read, not taken: a form that waits for its
 * code or its reads is drawn afresh and reads it again, and every opening sets it anew.
 */
export function titleToStartWith(): string {
  return startTitle;
}

/** The form that started with the title closed: a form opened another way starts empty. */
export function forgetStartTitle(): void {
  startTitle = "";
}

/** Opens the new-issue dialog, starting with this project when one is named, and with this title when one is given. */
export function openNewIssue(shortName?: string, title = ""): void {
  if (shortName !== undefined) {
    lastShortName = shortName;
  }
  startTitle = title;
  openOverlay("new-issue");
}
