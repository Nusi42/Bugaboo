import { dataOf } from "@bugaboo/api-client";

import { doNothing } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { pause, sendFile, uploadParts, type Sized, type Transport } from "../files/index.ts";
import type { DocumentShown } from "./documents.ts";

/** A file to send into a project's documents: a new file in a folder, or a new version of a file. */
export interface DocumentDelivery extends Sized {
  readonly project: string;
  readonly name: string;
  /** The address of the folder a new file goes into; none for the top, or for a new version. */
  readonly folder?: string;
  /** The address of the file a new version is for; none for a new file. */
  readonly document?: string;
  /** The *Change note* of the version. */
  readonly note?: string;
  /** For the holder of the file's lock: keep it after this version (*Keep it locked*). */
  readonly keepLocked?: boolean;
}

/** The start and the finish of an upload of the documents; the parts are those of every upload. */
const connection: Transport<DocumentDelivery, DocumentShown> = {
  ...uploadParts,
  start: async ({ project, name, size, folder, document }) =>
    dataOf(
      await api.client.POST("/api/v1/projects/{project}/documents/uploads", {
        params: { path: { project } },
        body: {
          name,
          size,
          ...(folder === undefined ? {} : { folder }),
          ...(document === undefined ? {} : { document }),
        },
      }),
    ),
  finish: async (upload, { note, keepLocked }) =>
    dataOf(
      await api.client.POST("/api/v1/document-uploads/{upload}/finish", {
        params: { path: { upload } },
        body: {
          ...(note === undefined || note === "" ? {} : { note }),
          ...(keepLocked === true ? { keep_locked: true } : {}),
        },
      }),
    ),
};

/**
 * Sends a file into the documents, in parts that go on after a lost connection, and gives the new version's document
 * back. `sent` says how many bytes the server has, after each part. A refusal of the server rejects at once.
 */
export function sendDocumentFile(
  file: File,
  delivery: Omit<DocumentDelivery, "name" | "size">,
  sent: (bytes: number) => void,
): Promise<DocumentShown> {
  return sendFile(connection, { ...delivery, name: file.name, size: file.size }, file, {
    wait: pause,
    progress: sent,
    started: doNothing,
  });
}
