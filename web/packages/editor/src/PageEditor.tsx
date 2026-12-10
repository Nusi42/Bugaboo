import { useEffect, useState, type ReactNode } from "react";
import { part, partOf } from "@bugaboo/ui";

import type { ChipAnswers, ChipReader } from "./chips.ts";
import { loadConversion, type Conversion } from "./conversion.ts";
import type { Node, Unheld } from "./editor-schema.generated.ts";
import type { PageEditorLabels } from "./labels.ts";
import { RichEditor } from "./RichEditor.tsx";
import { UnheldText } from "./UnheldText.tsx";

export interface PageEditorProps {
  /** The Markdown of the page where the editor starts; the editor gives every change by `onText`. */
  readonly text: string;
  /** The hosts of the organization's setting `content.image-hosts`. */
  readonly imageHosts: readonly string[];
  readonly labels: PageEditorLabels;
  /**
   * The page's Markdown after every change. A page opened and changed back gives the very text it
   * started from, byte for byte, so the controller of long text sees no change and takes no lock.
   */
  readonly onText: (text: string) => void;
  /** Asks the server, for the reader, about the IDs of the chips. */
  readonly chips: ChipReader;
  /**
   * What the reader was told already of the chips of the text (the page as it was read came with them): they are
   * drawn with the editor, so the text after a chip does not move when the editor opens.
   */
  readonly chipsKnown?: ChipAnswers | undefined;
  /** The page is being saved: no change until the answer is there. */
  readonly isDisabled?: boolean;
  /**
   * What stands in the editor's place while it reads the page (the page as it was read), so nothing moves or goes away
   * before the editor is there.
   */
  readonly whileLoading?: ReactNode;
}

/** What the editor opens with: the document, or the reason the page is a plain text. */
type Start =
  | { readonly kind: "loading" }
  | { readonly kind: "document"; readonly conversion: Conversion; readonly document: Node }
  | { readonly kind: "text"; readonly unheld: Unheld };

/** Loads `bb-markdown` and reads the page once; a module that does not load leaves the page as text. */
function useStart(text: string, imageHosts: readonly string[]): Start {
  const [start, setStart] = useState<Start>({ kind: "loading" });
  const [first] = useState(text);
  useEffect(() => {
    let current = true;
    loadConversion().then(
      (conversion) => {
        const opened = conversion.open(first, imageHosts);
        if (current) {
          setStart(
            "document" in opened
              ? { kind: "document", conversion, document: opened.document }
              : { kind: "text", unheld: opened.unheld },
          );
        }
      },
      () => {
        if (current) {
          setStart({ kind: "text", unheld: "other" });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [first, imageHosts]);
  return start;
}

/**
 * The editor of a page (DOC-01, UX §4.8): the page as it reads, with a toolbar and Markdown
 * shortcuts, written as Markdown by `bb-markdown` (ADR-0011, amendment 2026-12-04). It takes the
 * text and gives the text; it knows no route, so it sits on the controller of long text, which
 * takes the lock on the first change and keeps the drafts. A page whose text the editor cannot hold
 * whole opens as its Markdown in a plain box with the sentence why, and is saved as it is.
 */
export function PageEditor(props: PageEditorProps) {
  const start = useStart(props.text, props.imageHosts);
  if (start.kind === "loading") {
    return props.whileLoading ?? <div {...partOf(part.markdownEditor)} />;
  }
  const isDisabled = props.isDisabled === true;
  if (start.kind === "text") {
    return <UnheldText {...props} unheld={start.unheld} isDisabled={isDisabled} />;
  }
  return (
    <RichEditor
      {...props}
      conversion={start.conversion}
      document={start.document}
      isDisabled={isDisabled}
    />
  );
}
