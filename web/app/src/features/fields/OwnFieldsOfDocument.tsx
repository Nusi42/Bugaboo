import { NameValueList } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { FieldLine } from "./FieldLine.tsx";
import { useFields, type OwnField } from "./fields.ts";
import { lineKey } from "./line-key.ts";
import type { Sent } from "./ValueEditor.tsx";

export interface OwnFieldsOfDocumentProps {
  /** The short name of the project of the page or file. */
  readonly project: string;
  /** The values the reader may see, by the key of the field. */
  readonly values: Readonly<Record<string, unknown>>;
  /** Counts up with every change of the document, so a line shows the value of now. */
  readonly version: number;
  /** Whether the reader may change the page or file. */
  readonly mayChange: boolean;
  /** Sends a new value of a field, or takes it away with `null`. */
  readonly onCommit: (field: OwnField, value: Sent) => void;
  /** What is said when there is no field to show. */
  readonly empty: ReactNode;
}

/**
 * The own fields of a page or file in the side of the documents (CF-08, UX §4.8): the fields used for documents in the
 * project, in their look, changed in place by a person who may change the document. A reader who may not change it
 * sees the fields that hold a value.
 */
export function OwnFieldsOfDocument({
  project,
  values,
  version,
  mayChange,
  onCommit,
  empty,
}: OwnFieldsOfDocumentProps) {
  const fields = useFields({ project });
  const shown = (fields.data?.fields ?? []).filter(
    (field) => field.applies_to === "documents" && (mayChange || field.id in values),
  );
  return shown.length === 0 ? (
    empty
  ) : (
    <NameValueList>
      {shown.map((field) => (
        <FieldLine
          key={lineKey(field, values[field.id], version)}
          field={field}
          project={project}
          value={values[field.id]}
          editable={mayChange}
          onCommit={onCommit}
        />
      ))}
    </NameValueList>
  );
}
