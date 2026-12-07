import { useState } from "react";
import { part, partOf } from "@bugaboo/ui";

import { ChipStatus } from "./ChipStatus.tsx";
import { ChipViews, type ChipAnswers, type ChipReader } from "./chips.ts";
import type { Conversion } from "./conversion.ts";
import type { Node } from "./editor-schema.generated.ts";
import { ImageWindow } from "./ImageWindow.tsx";
import type { PageEditorLabels } from "./labels.ts";
import { PageToolbar } from "./PageToolbar.tsx";
import { useTiptap } from "./use-tiptap.ts";

export interface RichEditorProps {
  readonly conversion: Conversion;
  readonly document: Node;
  readonly text: string;
  readonly imageHosts: readonly string[];
  readonly labels: PageEditorLabels;
  readonly onText: (text: string) => void;
  readonly chips: ChipReader;
  readonly chipsKnown?: ChipAnswers | undefined;
  readonly isDisabled: boolean;
}

/** The toolbar, the text of the page, its chips and the window that adds an image. */
export function RichEditor(props: RichEditorProps) {
  const [views] = useState(() => new ChipViews());
  const [imageOpen, setImageOpen] = useState(false);
  const [openImage] = useState(() => () => {
    setImageOpen(true);
  });
  const { host, editor } = useTiptap(
    { ...props, chips: views, openImage },
    props.onText,
    props.isDisabled,
  );
  return (
    <div {...partOf(part.markdownEditor)}>
      {editor === null ? null : (
        <PageToolbar
          editor={editor}
          labels={props.labels}
          onImage={openImage}
          isDisabled={props.isDisabled}
        />
      )}
      {/* The text of the page has the look of the page as it is read (the rules of `markdown`). */}
      <div ref={host} {...partOf(part.markdown)} />
      <ChipStatus views={views} reader={props.chips} known={props.chipsKnown} />
      {editor === null ? null : (
        <ImageWindow
          editor={editor}
          conversion={props.conversion}
          imageHosts={props.imageHosts}
          labels={props.labels}
          isOpen={imageOpen}
          onClose={() => {
            setImageOpen(false);
          }}
        />
      )}
    </div>
  );
}
