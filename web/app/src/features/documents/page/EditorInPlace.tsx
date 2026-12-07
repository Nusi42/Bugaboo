import { partOf, part } from "@bugaboo/ui";
import { lazyRouteComponent } from "@tanstack/react-router";
import type { Schema } from "@bugaboo/api-client";
import { Suspense, type ReactNode } from "react";

import type { LongText } from "../../../shared/editing/index.ts";
import { useImageHosts } from "../../../shared/image-hosts.ts";
import { knownChips, readChips } from "./chips.ts";
import { pageEditorLabels } from "./editor-labels.ts";

// The editor is a chunk of its own, loaded the first time a page is edited (PERF-04).
const PageEditor = lazyRouteComponent(() => import("@bugaboo/editor"), "PageEditor");

export interface EditorInPlaceProps {
  /** The name of the page, which names its text box. */
  readonly name: string;
  readonly text: LongText;
  /** What stands in the editor's place until its code has come: the page as it was, so nothing moves. */
  readonly fallback: ReactNode;
  /** The issues of the chips the text came with, drawn with the editor at once. */
  readonly issues?: readonly Schema<"IssueRef">[] | undefined;
}

/** The page editor on a long text (UX §4.8): a page of the documents, or a ready-made page. */
export function EditorInPlace({ name, text, fallback, issues }: EditorInPlaceProps) {
  const hosts = useImageHosts();
  const saving = text.phase.kind === "saving";
  return (
    <Suspense fallback={fallback}>
      <div {...partOf(part.documentPageText)}>
        <PageEditor
          text={text.text}
          imageHosts={hosts}
          labels={pageEditorLabels(name)}
          onText={text.type}
          chips={readChips}
          chipsKnown={issues === undefined ? undefined : knownChips(issues)}
          isDisabled={saving}
        />
      </div>
    </Suspense>
  );
}
