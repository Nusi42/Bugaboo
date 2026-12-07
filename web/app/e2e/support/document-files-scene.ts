import { dataOf } from "@bugaboo/api-client";

import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { DOCUMENTS_PROJECT, documentIds, prepareDocuments } from "./documents.ts";
import { type Pictured } from "./files.ts";

// The scene of the tests of the files, versions, locks and the trash of documents (DOC-02, DOC-03, DOC-07, DOC-08,
// ATT-05): the scene of the documents (`documents.ts`), with files and the trash on top.

/**
 * Uploads a file into WEB: a new file in `folder` (none: at the top), or a new version of `document`. The upload is sent
 * in one part and finished with the note, as the window of *Upload new version* does. Gives the address of the file.
 */
export async function uploadFile(
  session: ApiSession,
  file: Pictured,
  target: { readonly folder?: string; readonly document?: string; readonly note?: string } = {},
): Promise<string> {
  const project = DOCUMENTS_PROJECT;
  const started = dataOf(
    await session.client.POST("/api/v1/projects/{project}/documents/uploads", {
      params: { path: { project } },
      body: {
        name: file.name,
        size: file.buffer.length,
        ...(target.folder === undefined ? {} : { folder: target.folder }),
        ...(target.document === undefined ? {} : { document: target.document }),
      },
    }),
  );
  dataOf(
    await session.client.PUT("/api/v1/uploads/{upload}", {
      params: { path: { upload: started.id }, query: { offset: 0 } },
      // The route takes the bytes as they are: the serializer hands over the part itself.
      body: "",
      bodySerializer: () => file.buffer,
      headers: { "content-type": "application/octet-stream" },
    }),
  );
  return dataOf(
    await session.client.POST("/api/v1/document-uploads/{upload}/finish", {
      params: { path: { upload: started.id } },
      body: target.note === undefined ? {} : { note: target.note },
    }),
  ).id;
}

/** Puts a folder or a document of WEB into the trash. */
export async function deleteDocument(session: ApiSession, document: string): Promise<void> {
  dataOf(
    await session.client.DELETE("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
    }),
  );
}

/** A plain text file of the tests, with the type a device gives it. */
export function textFile(name: string, text: string): Pictured {
  return { name, mimeType: "text/plain", buffer: Buffer.from(text, "utf8") };
}

/**
 * Gets the server ready for the tests of the trash: the scene of the documents, with the page *Release checklist* and
 * then the folder *Specs* (and what is inside it) put into the trash.
 */
export async function prepareTrash(server: Instance): Promise<void> {
  await prepareDocuments(server);
  const admin = await signInThroughApi(server, ada);
  await deleteDocument(admin, documentIds.checklist);
  await deleteDocument(admin, documentIds.specs);
  await admin.dispose();
}
