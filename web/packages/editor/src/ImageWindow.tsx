import type { Editor } from "@tiptap/core";
import { useState } from "react";
import { Button, Form, Overlay, TextField, buttonLook, buttonType } from "@bugaboo/ui";

import type { Conversion } from "./conversion.ts";
import type { PageEditorLabels } from "./labels.ts";
import { specOf } from "./spec.ts";

/** Puts an image with its description where the cursor stands. */
function addImage(editor: Editor, address: string, description: string): void {
  editor
    .chain()
    .focus()
    .insertContent({
      type: specOf("image").name,
      attrs: { src: address.trim(), alt: description.trim() },
    })
    .run();
}

export interface ImageWindowProps {
  readonly editor: Editor;
  readonly conversion: Conversion;
  readonly imageHosts: readonly string[];
  readonly labels: PageEditorLabels;
  readonly isOpen: boolean;
  readonly onClose: () => void;
}

/**
 * Adds an image where the cursor stands: its address and its description. An address the page
 * would not show (not our own files and not an image host of the organization) is refused here,
 * with the reason, before it is in the page.
 */
export function ImageWindow({
  editor,
  conversion,
  imageHosts,
  labels,
  isOpen,
  onClose,
}: ImageWindowProps) {
  const [address, setAddress] = useState("");
  const [description, setDescription] = useState("");
  const close = () => {
    setAddress("");
    setDescription("");
    onClose();
  };
  const closeWhenShut = (open: boolean) => {
    if (!open) {
      close();
    }
  };
  return (
    <Overlay isOpen={isOpen} onOpenChange={closeWhenShut} label={labels.imageTitle}>
      <Form
        onSubmit={() => {
          addImage(editor, address, description);
          close();
        }}
      >
        <TextField
          label={labels.imageAddress}
          value={address}
          onChange={setAddress}
          requiredMessage={labels.imageRefused}
          check={(typed) =>
            conversion.imageAllowed(typed.trim(), imageHosts) ? null : labels.imageRefused
          }
        />
        <TextField label={labels.imageDescription} value={description} onChange={setDescription} />
        <Button type={buttonType.submit} look={buttonLook.primary}>
          {labels.imageAdd}
        </Button>
        <Button look={buttonLook.quiet} onPress={close}>
          {labels.cancel}
        </Button>
      </Form>
    </Overlay>
  );
}
