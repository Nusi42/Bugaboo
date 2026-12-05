import { useState } from "react";
import { Alert, TextField, fieldKind, part, partOf } from "@bugaboo/ui";

import type { Unheld } from "./editor-schema.generated.ts";
import type { PageEditorLabels } from "./labels.ts";

export interface UnheldTextProps {
  readonly text: string;
  readonly unheld: Unheld;
  readonly labels: PageEditorLabels;
  readonly onText: (text: string) => void;
  readonly isDisabled: boolean;
}

/**
 * A page the editor cannot hold whole (raw HTML, a footnote, a heading of level 5): the sentence
 * why, and its Markdown in a plain box. Nothing changes it but the person, so it is saved as it is.
 */
export function UnheldText({ text, unheld, labels, onText, isDisabled }: UnheldTextProps) {
  const [value, setValue] = useState(text);
  return (
    <div {...partOf(part.markdownEditor)}>
      <Alert>{labels.unheld[unheld]}</Alert>
      <TextField
        label={labels.text}
        kind={fieldKind.multiline}
        value={value}
        onChange={(typed) => {
          if (!isDisabled) {
            setValue(typed);
            onText(typed);
          }
        }}
      />
    </div>
  );
}
