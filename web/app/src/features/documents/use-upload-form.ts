import { doNothing } from "@bugaboo/ui";
import { useEffect, useRef, useState } from "react";

import { refreshDocuments } from "../../shared/document-keys.ts";
import { dropDocumentUpload, sendDocumentFile, type DocumentDelivery } from "./upload.ts";

/**
 * Where the file goes: a new version of the file `document`, whose lock the person may hold, or a new file in the folder
 * `folder` (none: the top of the documents).
 */
export type UploadInto =
  | { readonly document: string; readonly holdsLock: boolean }
  | { readonly folder: string | null };

/** The sending that is on its way: what stops it and the upload it made, so giving up leaves nothing behind. */
interface OnItsWay {
  readonly stop: AbortController;
  upload?: string;
}

/** What the server is told of the file: where it goes, the note and, for the holder of a lock, whether to keep it. */
function deliveryOf(
  project: string,
  into: UploadInto,
  note: string,
  keepLocked: boolean,
): Omit<DocumentDelivery, "name" | "size"> {
  if ("document" in into) {
    return { project, document: into.document, note, keepLocked: into.holdsLock && keepLocked };
  }
  return into.folder === null ? { project, note } : { project, note, folder: into.folder };
}

/**
 * The sending that is on its way, one at a time: it is stopped when the window goes away. Stopping the finish only gives up
 * the wait: a finish that had already reached the server still makes its version, so the documents are read again.
 */
function useOnItsWay() {
  const onItsWay = useRef<OnItsWay | null>(null);
  useEffect(
    () => () => {
      const going = onItsWay.current;
      onItsWay.current = null;
      going?.stop.abort();
      if (going?.upload !== undefined) {
        dropDocumentUpload(going.upload).catch(doNothing);
      }
    },
    [],
  );
  return {
    begin: (): OnItsWay => {
      const going: OnItsWay = { stop: new AbortController() };
      onItsWay.current = going;
      return going;
    },
    end: (): void => {
      onItsWay.current = null;
    },
  };
}

/** The boxes of the window: the file chosen, the *Change note*, *Keep it locked*, and whether it was pressed with no file. */
function useBoxes() {
  const [chosen, setChosenFile] = useState<File>();
  const [note, setNote] = useState("");
  const [keepLocked, setKeepLocked] = useState(false);
  const [missing, setMissing] = useState(false);
  return {
    chosen,
    setChosen: (file: File | undefined) => {
      setChosenFile(file);
      setMissing(false);
    },
    note,
    setNote,
    keepLocked,
    setKeepLocked,
    missing,
    setMissing,
  };
}

/**
 * The boxes and the sending of *Upload new version* and of a new file: the file chosen, the *Change note*, *Keep it
 * locked* for the holder of the lock, how far the server has the file, and what it refused. The server judges the lock,
 * the type and the size. Closing the window while the file is on its way stops the sending and throws the unfinished
 * upload away, so no version is made behind the person's back.
 */
export function useUploadForm(project: string, into: UploadInto, onClose: () => void) {
  const boxes = useBoxes();
  const [sent, setSent] = useState<number>();
  const [problem, setProblem] = useState<unknown>();
  const way = useOnItsWay();
  const { chosen, note, keepLocked, setMissing } = boxes;
  const send = (): void => {
    if (chosen === undefined) {
      setMissing(true);
      return;
    }
    if (sent !== undefined) {
      return;
    }
    const going = way.begin();
    setProblem(undefined);
    setSent(0);
    const course = {
      sent: setSent,
      started: (upload: string) => {
        going.upload = upload;
        // The window was closed while the server made the upload: it is thrown away now that it is known.
        if (going.stop.signal.aborted) {
          dropDocumentUpload(upload).catch(doNothing);
        }
      },
      signal: going.stop.signal,
    };
    sendDocumentFile(chosen, deliveryOf(project, into, note.trim(), keepLocked), course)
      .then(() => {
        way.end();
        void refreshDocuments();
        onClose();
      })
      .catch((error: unknown) => {
        if (going.stop.signal.aborted) {
          void refreshDocuments();
        } else {
          way.end();
          setSent(undefined);
          setProblem(error);
        }
      });
  };
  return { ...boxes, holds: "holdsLock" in into && into.holdsLock, sent, problem, send };
}
