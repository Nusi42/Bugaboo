import { dataOf } from "@bugaboo/api-client";

import { doNothing } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import {
  pause,
  sendFile,
  stopWith,
  uploadParts,
  type Sized,
  type Transport,
} from "../files/index.ts";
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
  finish: async (upload, { note, keepLocked }, signal) =>
    dataOf(
      await api.client.POST("/api/v1/document-uploads/{upload}/finish", {
        params: { path: { upload } },
        body: {
          ...(note === undefined || note === "" ? {} : { note }),
          ...(keepLocked === true ? { keep_locked: true } : {}),
        },
        ...stopWith(signal),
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
  course: {
    /** Called with the number of bytes the server has, after each part. */
    readonly sent: (bytes: number) => void;
    /** Called with the ID of the upload as soon as it is there. */
    readonly started?: (upload: string) => void;
    /** Aborted when the person gives up: the sending stops before its next step. */
    readonly signal?: Readonly<AbortSignal>;
  },
): Promise<DocumentShown> {
  return sendFile(connection, { ...delivery, name: file.name, size: file.size }, file, {
    wait: pause,
    progress: course.sent,
    started: course.started ?? doNothing,
    ...(course.signal === undefined ? {} : { signal: course.signal }),
  });
}

/** Throws away an upload that was started and not finished: the server does not mind one that is gone. */
export function dropDocumentUpload(upload: string): Promise<void> {
  return connection.cancel(upload);
}
