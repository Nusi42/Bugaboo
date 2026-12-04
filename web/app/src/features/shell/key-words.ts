import { t } from "@bugaboo/messages";

import { onMac, partsOfChord } from "../../shared/shortcuts-engine.ts";
import { chordsOfSequence } from "../../shared/shortcuts.ts";

/** The names of the keys that are not a letter or a sign, as the registry and the browser write them. */
export const keyNames = {
  escape: "Escape",
  enter: "Enter",
  up: "ArrowUp",
  down: "ArrowDown",
} as const;

/** The words for the keys that are not a letter or a sign; `mac` says which computer reads them. */
export function keyWord(part: string, mac: boolean = onMac()): string {
  switch (part) {
    case "Mod": {
      return mac ? t("shortcut.key.mod-mac") : t("shortcut.key.mod");
    }
    case "Alt": {
      return t("shortcut.key.alt");
    }
    case "Shift": {
      return t("shortcut.key.shift");
    }
    case keyNames.escape: {
      return t("shortcut.key.escape");
    }
    case keyNames.enter: {
      return t("shortcut.key.enter");
    }
    case keyNames.up: {
      return t("shortcut.key.up");
    }
    case keyNames.down: {
      return t("shortcut.key.down");
    }
    default: {
      return part.length === 1 ? part.toUpperCase() : part;
    }
  }
}

/** A key sequence as people say it: "Ctrl K", "G then H". */
export function describeKeys(sequence: string): string {
  return chordsOfSequence(sequence)
    .map((chord) =>
      partsOfChord(chord)
        .map((part) => keyWord(part))
        .join(" "),
    )
    .join(` ${t("shortcut.then")} `);
}
