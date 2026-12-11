import { dataOf } from "@bugaboo/api-client";
import { expect } from "@playwright/test";

import { documentAddress } from "../../src/shared/document-address.ts";
import { ada, bob, ownId, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { addToGroup, createGroup } from "./access.ts";
import { DOCUMENTS_PROJECT, documentIds, prepareDocuments } from "./documents.ts";
import { screenshot, type Pictured } from "./files.ts";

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

/**
 * Saves a new version of a page of WEB as a person does: takes its edit lock, saves under the lock with the note, lets the
 * lock go. Gives the version of the page after the save.
 */
export async function savePage(
  session: ApiSession,
  page: string,
  text: string,
  note?: string,
): Promise<number> {
  const params = { path: { project: DOCUMENTS_PROJECT, document: page } };
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", { params }),
  );
  const target = { record: { kind: "document", id: read.record_id }, part: "page" } as const;
  const taken = dataOf(
    await session.client.POST("/api/v1/edit-locks", {
      body: { target, editor_id: crypto.randomUUID() },
    }),
  );
  if (taken.kind !== "taken") {
    throw new Error("the page is held by somebody else");
  }
  const saved = dataOf(
    await session.client.PUT("/api/v1/projects/{project}/documents/{document}/page", {
      params,
      body: {
        version: read.version,
        lock_token: taken.lock_token,
        text,
        ...(note === undefined ? {} : { note }),
      },
    }),
  );
  await session.client.POST("/api/v1/edit-locks/let-go", {
    body: { target, lock_token: taken.lock_token },
  });
  return saved.version;
}

/** Takes the edit lock of a page of WEB as the person behind `session` and keeps it: somebody is editing the page. */
export async function holdPageEditLock(session: ApiSession, page: string): Promise<void> {
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document: page } },
    }),
  );
  const target = { record: { kind: "document", id: read.record_id }, part: "page" } as const;
  const taken = dataOf(
    await session.client.POST("/api/v1/edit-locks", {
      body: { target, editor_id: crypto.randomUUID() },
    }),
  );
  expect(taken.kind).toBe("taken");
}

/** Locks a file of WEB for editing as the person behind `session`. */
export async function lockFile(session: ApiSession, file: string): Promise<void> {
  const params = { path: { project: DOCUMENTS_PROJECT, document: file } };
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", { params }),
  );
  dataOf(
    await session.client.POST("/api/v1/projects/{project}/documents/{document}/lock", {
      params,
      body: { version: read.version },
    }),
  );
}

/**
 * Waits until the server has read the words of the first two versions of a file: only then it says they are plain text,
 * which the kind of the file and the compare of its words rely on.
 */
async function waitForWords(session: ApiSession, file: string): Promise<void> {
  const params = {
    path: { project: DOCUMENTS_PROJECT, document: file },
    query: { from: 1, to: 2 },
  };
  await expect
    .poll(
      async () => {
        const { data } = await session.client.GET(
          "/api/v1/projects/{project}/documents/{document}/compare",
          { params },
        );
        return data?.from.file?.plain_text === true && data.to.file?.plain_text === true;
      },
      { message: "the words of the file were read", timeout: 20_000 },
    )
    .toBe(true);
}

/** The file of the scene of versions: its name and, once the scene is made, its address. */
export const versionedFile = { name: "wireframes.txt", id: "" };

/**
 * Gets the server ready for the tests of versions: the scene of the documents, with a second version of the page *Login
 * flow*, and a file of three versions (the second with a note).
 */
export async function prepareVersions(server: Instance): Promise<void> {
  await prepareDocuments(server);
  const admin = await signInThroughApi(server, ada);
  await savePage(
    admin,
    documentIds.login,
    "# Login flow\n\nPeople sign in with a password first.\n",
    "Password first",
  );
  const { name } = versionedFile;
  versionedFile.id = await uploadFile(admin, textFile(name, "one"));
  await uploadFile(admin, textFile(name, "two, a little longer"), {
    document: versionedFile.id,
    note: "Longer",
  });
  await uploadFile(admin, textFile(name, "three"), { document: versionedFile.id });
  await waitForWords(admin, versionedFile.id);
  await admin.dispose();
}

/** The file of the scene of locks and checks, once the scene is made. */
export const lockedFile = { name: "budget.txt", id: "", bobId: "" };

/** A file of the scene of locks that nobody holds the lock of: a test locks it itself. */
export const freeFile = { name: "free.txt", id: "" };

/** A picture of the scene of locks, which has a preview once it is made: the file of the virus check's tests. */
export const pictureFile = { name: "sketch.png", id: "" };

/** A file of the scene of locks that Ada herself holds the lock of, and its address once the scene is made. */
export const heldFile = { name: "mine.txt", id: "" };

/**
 * Gets the server ready for the tests of locks, restrictions and the virus check: the scene of the documents with a file
 * that Bob, a Team member of WEB, locks, a file that Ada locks, the group *Design* with Ada in it, and the folder *Specs*
 * restricted to that group.
 */
export async function prepareLocks(server: Instance): Promise<void> {
  await prepareDocuments(server);
  const admin = await signInThroughApi(server, ada);
  // Bob is a Team member of WEB from the scene of the issues.
  const bobSession = await signInThroughApi(server, bob);
  lockedFile.bobId = await ownId(bobSession);
  lockedFile.id = await uploadFile(admin, textFile(lockedFile.name, "Money."));
  await lockFile(bobSession, lockedFile.id);
  freeFile.id = await uploadFile(admin, textFile(freeFile.name, "Free."));
  pictureFile.id = await uploadFile(admin, screenshot(pictureFile.name));
  heldFile.id = await uploadFile(admin, textFile(heldFile.name, "Mine."));
  await lockFile(admin, heldFile.id);
  const design = await createGroup(admin, "Design");
  await addToGroup(admin, design, await ownId(admin));
  await restrictFolder(admin, documentIds.specs, [design]);
  await bobSession.dispose();
  await admin.dispose();
}

/** Restricts a folder of WEB to groups (by ID), as *Restricted* does. */
export async function restrictFolder(
  session: ApiSession,
  folder: string,
  groups: readonly string[],
): Promise<void> {
  const params = { path: { project: DOCUMENTS_PROJECT, document: folder } };
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", { params }),
  );
  dataOf(
    await session.client.PUT("/api/v1/projects/{project}/documents/{document}/restriction", {
      params,
      body: { version: read.version, groups: [...groups] },
    }),
  );
}

/** The address of the file of the scene of locks. */
export function lockedFileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, lockedFile.id, lockedFile.name);
}

/** The address of the file that Ada holds the lock of. */
export function heldFileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, heldFile.id, heldFile.name);
}
