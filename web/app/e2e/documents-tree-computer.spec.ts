import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  chooseInRow,
  documentIds,
  documents,
  folderOf,
  openFolder,
  prepareDocuments,
  rowLine,
  rowLink,
  rowOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { carryOnto, holdAndRead, letGoOn, takeUp } from "./support/hand-drag.ts";

// The tree of the documents (DOC-01, UX §4.8, TEST-A11Y): a document is moved by a drag and by *Move to …*, the typed
// way of the drag; a folder that cannot take it fades and says why while the pointer is over it.

test.use({ preparation: { run: prepareDocuments } });
test.describe.configure({ mode: "serial" });

test("doc_01 a document is moved by drag and by move to", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  // By drag: *Release checklist* onto *How-tos*.
  await takeUp(page, rowLine(page, documents.checklist));
  await letGoOn(page, rowOf(page, documents.howTos));
  await expect.poll(() => folderOf(admin, documentIds.checklist)).toBe(documentIds.howTos);
  await openFolder(page, documents.howTos);
  await expect(rowLink(page, documents.checklist)).toBeVisible();
  // By *Move to …*: back to the top of the documents.
  await chooseInRow(page, documents.checklist, t("documents.move-to"));
  const window = page.getByRole("dialog", {
    name: t("documents.move-title", { name: documents.checklist }),
  });
  const moveHere = window.getByRole("button", { name: t("documents.move-here"), exact: true });
  // Where it is already, *Move here* is off and the window says so.
  await window
    .getByRole("button", { name: t("documents.open-folder", { name: documents.howTos }) })
    .click();
  await expect(window.getByText(t("documents.drop-same"))).toBeVisible();
  await expect(moveHere).toBeDisabled();
  await expect(moveHere).toHaveAccessibleDescription(t("documents.drop-same"));
  await window
    .getByRole("button", { name: t("documents.up", { name: t("documents.top") }) })
    .click();
  await moveHere.click();
  await expect(window).toBeHidden();
  await expect.poll(() => folderOf(admin, documentIds.checklist)).toBeUndefined();
  await admin.dispose();
});

test("doc_01 a drop that is not allowed fades with its reason", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await openFolder(page, documents.specs);
  // *Specs* cannot go into *Drafts*, which is inside it.
  await takeUp(page, rowLine(page, documents.specs));
  const drafts = rowOf(page, documents.drafts);
  await carryOnto(page, drafts);
  await holdAndRead(page, async () => {
    await expect(drafts).toHaveAttribute("data-state", /faded/u);
    await expect(drafts.getByText(t("error.document.into-itself"))).toBeVisible();
  });
  await page.mouse.up();
  expect(await folderOf(admin, documentIds.specs)).toBeUndefined();
  await admin.dispose();
});
