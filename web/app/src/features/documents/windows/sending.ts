import { useState } from "react";

import { messageOf } from "../../../shared/errors.ts";

/** A change a window sends: whether it is on its way, what went wrong, and the way to send it. */
export interface Sending {
  readonly pending: boolean;
  /** What went wrong, in words, while the window stays open to try again. */
  readonly problem: string | undefined;
  readonly send: () => void;
}

/**
 * Sends the change of a window once, and closes the window when the server took it; a refusal stays in the window in
 * the server's words, so the person can change what they typed and try again.
 */
export function useSending(change: () => Promise<void>, onDone: () => void): Sending {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | undefined>();
  return {
    pending,
    problem,
    send: () => {
      if (pending) {
        return;
      }
      setPending(true);
      change().then(
        () => {
          setPending(false);
          onDone();
        },
        (error: unknown) => {
          setPending(false);
          setProblem(messageOf(error));
        },
      );
    },
  };
}
