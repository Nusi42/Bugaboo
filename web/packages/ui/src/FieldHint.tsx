import type { ReactNode } from "react";
import { Text } from "react-aria-components";

import { partOf } from "./parts.ts";
import { part } from "./tokens.ts";

/** The name of the slot of the help text, in the words of React Aria Components. */
const descriptionSlot = "description";

export interface FieldHintProps {
  readonly text: ReactNode;
  /** The hint is read with the field but not shown: the field shows a shorter one already. */
  readonly hidden?: boolean;
}

/** The hint of a field: its explanation or an example, read with the field. */
export function FieldHint({ text, hidden = false }: FieldHintProps) {
  return text === undefined ? null : (
    <Text slot={descriptionSlot} {...partOf(hidden ? part.visuallyHidden : part.fieldDescription)}>
      {text}
    </Text>
  );
}
