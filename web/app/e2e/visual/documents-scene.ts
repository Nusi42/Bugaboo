import { dataOf } from "@bugaboo/api-client";
import { type Page } from "@playwright/test";

import { signInThroughApi, type ApiSession, type Instance } from "../support/accounts.ts";
import { createDocument, DOCUMENTS_PROJECT } from "../support/documents.ts";
import { createIssue } from "../support/issues.ts";
import { deleteDocument, savePage, textFile, uploadFile } from "../support/document-files-scene.ts";
import { sampleAdministrator } from "../support/sample.ts";
import { picturedAt } from "./clock.ts";

// What the pictures of the document screens are taken of (architecture §11, *Visual tests*): a few folders, pages and a
// file of the project Website of the fixed sample, made through the API with invented people's work only, a page with
// two versions, a page in the trash, and a word that one page holds. The sample has documents of its own (part 10): the
// pages of the pictures go into its folder *Specs* beside them, under names of their own.

/** The word of the page *Sign-in plan*, which the picture of *Search documents* looks for. */
export const searchWord = "passkey";

/** The names of the documents of the pictures. */
export const named = {
  specs: "Specs",
  drafts: "Drafts",
  howTos: "How-tos",
  login: "Sign-in plan",
  checklist: "Release steps",
  notes: "Old notes",
  file: "wireframes.txt",
} as const;

/** The text of *Sign-in plan*: headings, a list, a table and two chips of the issues the scene makes. */
function loginText(first: string, second: string): string {
  return [
    "## Sign in with a passkey",
    `People sign in with a passkey first and with a password only when their device has none. Known problem: ${first}, also ${second}.`,
    "- [x] Write the plan\n- [ ] Ask the support team",
    "| Step | Owner |\n| --- | --- |\n| Review | Ana |\n| Release | Ben |",
  ].join("\n\n");
}

/** The first text of *Sign-in plan*, before its second version. */
function loginFirstText(first: string): string {
  return `## Sign in with a password\n\nPeople sign in with a password first. Known problem: ${first}.\n`;
}

/** The address of each document of the pictures, once they are made. */
export const made = { login: "", file: "" };

/** The folder of the sample at the top of the project with this name. */
async function folderAtTheTop(admin: ApiSession, name: string): Promise<string> {
  const entries = dataOf(
    await admin.client.GET("/api/v1/projects/{project}/documents", {
      params: { path: { project: DOCUMENTS_PROJECT } },
    }),
  ).items;
  const id = entries.find((entry) => entry.kind === "folder" && entry.name === name)?.id;
  if (id === undefined || id === null) {
    throw new RangeError(`The fixed sample has no folder ${name} in ${DOCUMENTS_PROJECT}.`);
  }
  return id;
}

/** The folders and pages of the project, with the issues the page names; the address of the page is kept in `made`. */
async function createPages(admin: ApiSession): Promise<string> {
  const first = await createIssue(admin, DOCUMENTS_PROJECT, "Login fails after a password reset");
  const second = await createIssue(admin, DOCUMENTS_PROJECT, "Passkeys on phones");
  const specs = await folderAtTheTop(admin, named.specs);
  await createDocument(admin, { kind: "folder", name: named.drafts, folder: specs });
  made.login = await createDocument(admin, {
    kind: "page",
    name: named.login,
    folder: specs,
    text: loginFirstText(first.key),
  });
  await savePage(admin, made.login, loginText(first.key, second.key), "Passkey first");
  await createDocument(admin, {
    kind: "page",
    name: named.checklist,
    text: "## Before the release\n\n- [ ] Run the tests\n- [ ] Write the notes\n",
  });
  return createDocument(admin, { kind: "folder", name: named.howTos });
}

/** Makes the documents of the pictures as the administrator of the fixed sample. */
export async function createDocumentsOfPictures(server: Instance): Promise<void> {
  const admin = await signInThroughApi(server, sampleAdministrator("fixed"));
  try {
    const howTos = await createPages(admin);
    made.file = await uploadFile(admin, textFile(named.file, "Wireframes of the sign-in screen."), {
      folder: howTos,
    });
    await uploadFile(
      admin,
      textFile(named.file, "Wireframes of the sign-in and sign-up screens."),
      {
        document: made.file,
        note: "Sign-up added",
      },
    );
    const notes = await createDocument(admin, {
      kind: "page",
      name: named.notes,
      text: "Nothing of this is used any more.\n",
    });
    await deleteDocument(admin, notes);
  } finally {
    await admin.dispose();
  }
}

const MS_PER_HOUR = 3_600_000;
/** How long before the fixed moment of the browser the documents of the pictures were last changed. */
const CHANGED_HOURS_BEFORE = 26;
/** More versions than any document of the pictures has: the moment of a version counts back from it. */
const MOST_VERSIONS = 10;

/** A version of a document: it has a number and the moment it was saved (`VersionItem`), and nothing else has both. */
function numberOfVersion(value: object): number | undefined {
  const { number, saved_at: savedAt } = value as { number?: unknown; saved_at?: unknown };
  return typeof number === "number" && typeof savedAt === "string" ? number : undefined;
}

/**
 * The value with every moment (a member that ends in `_at`) set to a fixed one: a version one hour apart from the next, in
 * the order of the numbers, so two versions never stand at one moment; everything else at one moment.
 */
function atTheFixedMoment(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map((item) => atTheFixedMoment(item));
  }
  if (typeof value === "object" && value !== null) {
    const hours = CHANGED_HOURS_BEFORE + MOST_VERSIONS - (numberOfVersion(value) ?? MOST_VERSIONS);
    const fixed = new Date(picturedAt() - hours * MS_PER_HOUR).toISOString();
    const moved: Record<string, unknown> = {};
    for (const [key, member] of Object.entries(value)) {
      moved[key] =
        key.endsWith("_at") && typeof member === "string" ? fixed : atTheFixedMoment(member);
    }
    return moved;
  }
  return value;
}

/** The reads of documents: an address of the API with the path segment `documents` in it, not only a name that contains it. */
const readsOfDocuments = /\/api\/v1\/(?:[^/?]+\/)*documents(?:[/?]|$)/u;

/**
 * Makes what the server read of documents stand at one fixed moment before the clock of the browser: the server stamps
 * a save, a change and a deletion with the real moment of the run, which would change the pictures with the day.
 */
export async function atFixedTimes(page: Page): Promise<void> {
  await page.route(readsOfDocuments, async (route) => {
    if (route.request().method() !== "GET") {
      await route.fallback();
      return;
    }
    const response = await route.fetch();
    if (!(response.headers()["content-type"] ?? "").includes("json")) {
      await route.fulfill({ response });
      return;
    }
    await route.fulfill({
      response,
      json: atTheFixedMoment(await response.json()),
    });
  });
}
