import { useState } from "react";

import { refreshDocuments } from "../../shared/document-keys.ts";
import type { DocumentShown } from "./documents.ts";
import { sendDocumentFile } from "./upload.ts";

/**
 * The boxes and the sending of *Upload new version*: the file chosen, the *Change note*, *Keep it locked* for the holder
 * of the lock, how far the server has the file, and what it refused. The server judges the lock, the type and the size.
 */
export function useUploadForm(project: string, file: DocumentShown, onClose: () => void) {
  const [chosen, setChosen] = useState<File>();
  const [note, setNote] = useState("");
  const [keepLocked, setKeepLocked] = useState(false);
  const [sent, setSent] = useState<number>();
  const [problem, setProblem] = useState<unknown>();
  const holds = file.lock?.mine === true;
  const send = (): void => {
    if (chosen === undefined || sent !== undefined) {
      return;
    }
    setProblem(undefined);
    setSent(0);
    sendDocumentFile(
      chosen,
      { project, document: file.id, note: note.trim(), keepLocked: holds && keepLocked },
      setSent,
    )
      .then(() => {
        void refreshDocuments();
        onClose();
      })
      .catch((error: unknown) => {
        setSent(undefined);
        setProblem(error);
      });
  };
  return {
    chosen,
    setChosen,
    note,
    setNote,
    keepLocked,
    setKeepLocked,
    holds,
    sent,
    problem,
    send,
  };
}
