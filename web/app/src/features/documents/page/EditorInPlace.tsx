import { partOf, part } from "@bugaboo/ui";
import { lazyRouteComponent } from "@tanstack/react-router";
import { Suspense, type ReactNode } from "react";

import type { LongText } from "../../../shared/editing/index.ts";
import { useImageHosts } from "../../../shared/image-hosts.ts";
import { readChips } from "./chips.ts";
import { pageEditorLabels } from "./editor-labels.ts";

// The editor is a chunk of its own, loaded the first time a page is edited (PERF-04).
const PageEditor = lazyRouteComponent(() => import("@bugaboo/editor"), "PageEditor");

export interface EditorInPlaceProps {
  /** The name of the page, which names its text box. */
  readonly name: string;
  readonly text: LongText;
  /** What stands in the editor's place until its code has come: the page as it was, so nothing moves. */
  readonly fallback: ReactNode;
}

/** The page editor on a long text (UX §4.8): a page of the documents, or a ready-made page. */
export function EditorInPlace({ name, text, fallback }: EditorInPlaceProps) {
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
          isDisabled={saving}
        />
      </div>
    </Suspense>
  );
}
