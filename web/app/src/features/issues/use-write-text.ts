import { useCallback, useEffect, useRef } from "react";

import { historyStep, type HistoryStep } from "../../shared/search-address.ts";

/** Writes a text of the search as a new step: the same function on every draw, whatever `onText` is now. */
export function useWriteText(
  onText: (canonical: string, step: HistoryStep) => void,
): (canonical: string) => void {
  // The latest `onText`, so the function that writes the text does not change.
  const latest = useRef(onText);
  useEffect(() => {
    latest.current = onText;
  });
  return useCallback((canonical: string) => {
    latest.current(canonical, historyStep.push);
  }, []);
}
