import { partOf, part } from "@bugaboo/ui";
import { lazyRouteComponent } from "@tanstack/react-router";
import { Suspense } from "react";

import { useImageHosts } from "../../../shared/image-hosts.ts";
import { PageReading } from "../DocumentBodies.tsx";
import { readChips } from "./chips.ts";
import { pageEditorLabels } from "./editor-labels.ts";
import type { PageActionsProps } from "./PageActions.tsx";

// The editor is a chunk of its own, loaded the first time a page is edited (PERF-04).
const PageEditor = lazyRouteComponent(() => import("@bugaboo/editor"), "PageEditor");

/** The editor where the page stood; until its code has come, the page stays as it was, so nothing moves. */
export function EditorInPlace({ item, page }: PageActionsProps) {
  const hosts = useImageHosts();
  const { text } = page;
  const saving = text.phase.kind === "saving";
  return (
    <Suspense fallback={<PageReading item={item} />}>
      <div {...partOf(part.documentPageText)}>
        <PageEditor
          text={text.text}
          imageHosts={hosts}
          labels={pageEditorLabels(item.name)}
          onText={text.type}
          chips={readChips}
          isDisabled={saving}
        />
      </div>
    </Suspense>
  );
}
