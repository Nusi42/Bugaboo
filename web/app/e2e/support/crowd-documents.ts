import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { type Page } from "@playwright/test";

import { addToGroup, createGroup } from "./access.ts";
import { ada, ownId, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { crowd, prepareCrowd } from "./crowd.ts";
import { answerOf } from "./crowd-plan.ts";
import { savePage, textFile, uploadFile } from "./document-files-scene.ts";
import { createDocument, DOCUMENTS_PROJECT } from "./documents.ts";

// Ten people on documents at the same time (architecture §11, "Ten people on documents", DOC-02,
// DOC-03, DOC-07, DOC-08): the crowd of the project WEB with folders, pages and a file, and the
// group *Design* of Ada and Ben. The rules of the run are judged by `bb-load-check`
// (crates/bb-load-check/src/documents.rs) and the tests of the server of the same names, on both
// databases; what each person sees is checked here.

/** The names of the folders, pages and the file of the crowd. */
export const crowdDocuments = {
  specs: "Specs",
  oldSpecs: "Old specs",
  login: "Login flow",
  search: "Search language",
  checklist: "Release checklist",
  notes: "Meeting notes",
  monday: "Notes of Monday",
  design: "Design",
  colors: "Colors",
  plan: "plan.txt",
} as const;

/** The addresses of what the preparation made, and the ID of the group, for the scenarios. */
export const crowdDocumentIds = {
  specs: "",
  oldSpecs: "",
  login: "",
  search: "",
  checklist: "",
  notes: "",
  monday: "",
  design: "",
  colors: "",
  plan: "",
  group: "",
};

/** The first two texts of *Release checklist*, restored while somebody edits it. */
export const checklistTexts = ["The first list.\n", "The second list.\n"] as const;

/** Gets the crowd ready with the documents the scenarios work on. */
export async function prepareDocumentsCrowd(server: Instance): Promise<void> {
  await prepareCrowd(server);
  const admin = await signInThroughApi(server, ada);
  const ids = crowdDocumentIds;
  const names = crowdDocuments;
  ids.specs = await createDocument(admin, { kind: "folder", name: names.specs });
  ids.oldSpecs = await createDocument(admin, { kind: "folder", name: names.oldSpecs });
  ids.notes = await createDocument(admin, { kind: "folder", name: names.notes });
  ids.design = await createDocument(admin, { kind: "folder", name: names.design });
  const page = (name: string, folder?: string, text?: string) =>
    createDocument(admin, {
      kind: "page",
      name,
      ...(folder === undefined ? {} : { folder }),
      ...(text === undefined ? {} : { text }),
    });
  ids.login = await page(names.login, ids.specs, "How a person signs in.\n");
  ids.search = await page(names.search, ids.specs);
  ids.checklist = await page(names.checklist, undefined, checklistTexts[0]);
  await savePage(admin, ids.checklist, checklistTexts[1], "Second");
  ids.monday = await page(names.monday, ids.notes);
  ids.colors = await page(names.colors, ids.design, "Blue and grey.\n");
  ids.plan = await uploadFile(admin, textFile(names.plan, "The first plan."));
  ids.group = await createGroup(admin, names.design);
  const ben = await signInThroughApi(server, crowd[1] ?? ada);
  await addToGroup(admin, ids.group, await ownId(admin));
  await addToGroup(admin, ids.group, await ownId(ben));
  await Promise.all([ben.dispose(), admin.dispose()]);
}

/** What the edit lock of a page names. */
export interface PageTarget {
  readonly record: { readonly kind: "document"; readonly id: string };
  readonly part: "page";
}

/** The version of a document of WEB, what the edit lock of a page names and the text of a page. */
export async function readDocument(
  session: ApiSession,
  document: string,
): Promise<{ readonly version: number; readonly target: PageTarget; readonly text?: string }> {
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
    }),
  );
  return {
    version: read.version,
    target: { record: { kind: "document", id: read.record_id }, part: "page" },
    ...(read.page === undefined || read.page === null ? {} : { text: read.page.text }),
  };
}

/** The edit lock of a page for a tab of its own: its token, or none while somebody else holds it. */
export async function takeLock(
  session: ApiSession,
  target: PageTarget,
  anyway = false,
): Promise<string | undefined> {
  const body = { target, editor_id: crypto.randomUUID() };
  const taken = anyway
    ? await session.client.POST("/api/v1/edit-locks/edit-anyway", { body })
    : await session.client.POST("/api/v1/edit-locks", { body });
  const answer = dataOf(taken);
  return answer.kind === "taken" ? (answer.lock_token ?? undefined) : undefined;
}

/** Lets go of the edit lock of a page; somebody may have taken it over already. */
export async function letGo(session: ApiSession, target: PageTarget, token: string): Promise<void> {
  await session.client.POST("/api/v1/edit-locks/let-go", { body: { target, lock_token: token } });
}

/** What the server answered to a save of a page: the version it kept, or the code of its refusal. */
export type SaveAnswer = { readonly kept: number } | { readonly refused: string };

/** Saves a text into a page under a lock on a version. */
export async function saveUnder(
  session: ApiSession,
  page: string,
  { version, token }: { readonly version: number; readonly token: string },
  text: string,
): Promise<SaveAnswer> {
  const request = session.client.PUT("/api/v1/projects/{project}/documents/{document}/page", {
    params: { path: { project: DOCUMENTS_PROJECT, document: page } },
    body: { version, lock_token: token, text },
  });
  const code = await answerOf(request);
  return code === "kept" ? { kept: dataOf(await request).version } : { refused: code };
}

/** How often a person of the crowd tries to save one text before the text counts as lost. */
const TRIES = 500;

/**
 * Saves a text into a page the way a person does: reads it, takes its edit lock when it is free, saves on the version
 * read and lets go; a save that was refused is sent again on the newer version. Gives the version it was kept as.
 */
export async function saveUntilKept(
  session: ApiSession,
  page: string,
  text: string,
  tried = 0,
): Promise<number> {
  if (tried === TRIES) {
    throw new Error(`a text was not kept after ${String(TRIES)} tries: ${text}`);
  }
  const { version, target } = await readDocument(session, page);
  const token = await takeLock(session, target);
  if (token !== undefined) {
    const answer = await saveUnder(session, page, { version, token }, text);
    await letGo(session, target, token);
    if ("kept" in answer) {
      return answer.kept;
    }
  }
  return saveUntilKept(session, page, text, tried + 1);
}

/** The draft of the person for a page, if the server gives one; none while the page is in the trash. */
export async function draftOf(
  session: ApiSession,
  target: PageTarget,
): Promise<string | undefined> {
  const request = session.client.GET("/api/v1/drafts", {
    params: {
      query: { record_kind: "document", record_id: target.record.id, part: target.part },
    },
  });
  if ((await answerOf(request)) !== "kept") {
    return undefined;
  }
  return (await request).data?.draft?.text ?? undefined;
}

/** The versions of a document of WEB, newest first. */
export async function versionsOf(session: ApiSession, document: string) {
  return dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}/versions", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
    }),
  ).items;
}

/** Presses *Save* of the open page and gives the change note it asks for. */
export async function pressSave(page: Page, name: string, note: string): Promise<void> {
  await page
    .getByRole("button", { name: t("common.save"), exact: true })
    .first()
    .click();
  const window = page.getByRole("dialog", { name: t("documents.save-title", { name }) });
  await window.getByRole("textbox", { name: t("documents.change-note") }).fill(note);
  await window.getByRole("button", { name: t("common.save"), exact: true }).click();
}
