import { Alert, alertTone } from "@bugaboo/ui";

import { waitingWords, type WaitingFiles } from "./virus-check.ts";

/** The files that wait for their virus check, how many and why, while any do (ADR-0052, decision 4). */
export function WaitingFilesNote({ waiting }: { readonly waiting: WaitingFiles }) {
  const words = waitingWords(waiting);
  return words === null ? null : <Alert tone={alertTone.warning}>{words}</Alert>;
}
