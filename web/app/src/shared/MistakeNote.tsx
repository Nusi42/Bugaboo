import { part, partOf } from "@bugaboo/ui";

import { mistakeText, type Mistakes } from "./mistakes.ts";

/**
 * Why a form sent as a whole is held: a box holds something it cannot take yet. Nothing while none does. `id` names the
 * note, so the button it holds can point at it.
 */
export function MistakeNote({
  mistakes,
  id,
}: {
  readonly mistakes: Mistakes;
  readonly id?: string;
}) {
  return mistakes.length === 0 ? null : (
    <p {...partOf(part.fieldError)} {...(id === undefined ? {} : { id })}>
      {mistakeText()}
    </p>
  );
}
