import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { addToGroup, createGroup } from "./access.ts";
import { ada, ownId, signInThroughApi, type Instance } from "./accounts.ts";
import { restrictFolder } from "./document-files-scene.ts";
import { chooseInRow, createDocument, DOCUMENTS_PROJECT, prepareDocuments } from "./documents.ts";
import { expect } from "./fixtures.ts";
import { prepareVersions } from "./document-files-scene.ts";
import { failRestrictionSave } from "./held-requests.ts";
import { setBox } from "./list-keys.ts";

// The scene of the tests of *Restricted* (DOC-03): the scene of the documents, with two groups that Ada is in.

/** The group that the folders are restricted to in the tests. */
export const GROUP = "Design";
/** A group that is none of the folder's. */
export const OTHER_GROUP = "Legal";

/** The IDs of the groups of the scene, once it is made. */
export const groups = { design: "", legal: "" };

/** Gets the server ready: the documents of WEB and the groups *Design* and *Legal*, with Ada in both. */
export async function prepareRestricted(server: Instance): Promise<void> {
  await prepareDocuments(server);
  await prepareGroups(server);
}

/** Makes the groups *Design* and *Legal* with Ada in both, on top of whatever scene the server has. */
export async function prepareGroups(server: Instance): Promise<void> {
  const admin = await signInThroughApi(server, ada);
  groups.design = await createGroup(admin, GROUP);
  groups.legal = await createGroup(admin, OTHER_GROUP);
  await addToGroup(admin, groups.design, await ownId(admin));
  await addToGroup(admin, groups.legal, await ownId(admin));
  await admin.dispose();
}

/** Makes a folder of its own for a test (the tests of a file share one server), in `parent` if one is given. */
export async function freshFolder(
  server: Instance,
  name: string,
  parent?: string,
): Promise<string> {
  const admin = await signInThroughApi(server, ada);
  const id = await createDocument(admin, {
    kind: "folder",
    name,
    ...(parent === undefined ? {} : { folder: parent }),
  });
  await admin.dispose();
  return id;
}

/** Restricts a folder to the group *Design* as another person of the project does, behind the back of an open screen. */
export async function restrictBehindTheScreen(server: Instance, folder: string): Promise<void> {
  const other = await signInThroughApi(server, ada);
  await restrictFolder(other, folder, [groups.design]);
  await other.dispose();
}

/** The names of the groups a folder is restricted to, as the server says. */
export async function groupsOf(server: Instance, folder: string): Promise<(string | undefined)[]> {
  const check = await signInThroughApi(server, ada);
  const read = dataOf(
    await check.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document: folder } },
    }),
  );
  await check.dispose();
  return (read.restriction.own?.groups ?? []).map((each) => each.name);
}

/** Gets the server ready for the pictures of the states: the scene of the versions, and the groups on top of it. */
export async function prepareStates(server: Instance): Promise<void> {
  await prepareVersions(server);
  await prepareGroups(server);
}

/** Opens *Restricted* of the folder `name` in the tree, chooses a group and presses *Save* while the server refuses it. */
export async function restrictWhileRefused(page: Page, name: string): Promise<void> {
  await failRestrictionSave(page);
  await chooseInRow(page, name, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", { name: t("documents.restricted.title", { name }) });
  await setBox(window.getByRole("checkbox", { name: GROUP }), true);
  await window.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(window.getByRole("alert")).toBeVisible();
}
