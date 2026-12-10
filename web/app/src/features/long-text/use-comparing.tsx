import { useState, type ReactNode } from "react";

import { CompareAndSave } from "./CompareAndSave.tsx";
import type { LongText } from "../../shared/editing/use-long-text.ts";

/** *Compare and save* beside a long text: whether it is open, what opens it, and the panel while it is. */
export interface Comparing {
  readonly shown: boolean;
  readonly open: () => void;
  /** *Compare and save* while it is open; nothing otherwise. */
  readonly panel: ReactNode;
}

/**
 * *Compare and save* beside a long text (ISS-17): opening it reads the record again, so the comparison is with the
 * newest text, and the person's choice is saved under the lock.
 */
export function useComparing(text: LongText): Comparing {
  const [comparing, setComparing] = useState(false);
  const shown = comparing && text.phase.kind !== "reading";
  return {
    shown,
    open: () => {
      setComparing(true);
      text.reread();
    },
    panel: shown ? (
      <CompareAndSave
        mine={text.text}
        theirs={text.saved}
        onSave={(chosen) => {
          setComparing(false);
          text.resolve(chosen);
        }}
        onClose={() => {
          setComparing(false);
        }}
      />
    ) : null,
  };
}
