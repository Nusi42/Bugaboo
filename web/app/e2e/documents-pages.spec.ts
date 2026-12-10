import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  chooseInRow,
  documentIds,
  documents,
  newestVersionOf,
  pageTextBox,
  prepareDocuments,
  readyMade,
  editButton,
  showInfo,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// A page is made from a ready-made page and saved with a change note (DOC-01, DOC-06, UX §4.8), on a computer and on a
// phone (the file runs for both): the tree, *New page here*, the editor in place, *Save* with its note, the versions.

test.use({ preparation: { run: prepareDocuments } });
test.describe.configure({ mode: "serial" });

test("doc_01 a page is made in a folder from a ready-made page and saved with a note", async ({
  page,
  server,
}) => {
  const name = "Release plan";
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await chooseInRow(page, documents.specs, t("documents.new-page-here"));
  const window = page.getByRole("dialog", {
    name: t("documents.new-page-in", { folder: documents.specs }),
  });
  await window.getByRole("textbox", { name: t("documents.name") }).fill(name);
  await window.getByRole("radio", { name: readyMade.name }).check();
  await window.getByRole("button", { name: t("documents.create-page") }).click();
  await expect(page.getByRole("heading", { name, level: 1 })).toBeVisible();
  // The new page is a copy of the ready-made page.
  await expect(page.getByRole("heading", { name: "What happened" })).toBeVisible();
  await editButton(page).click();
  const box = pageTextBox(page, name);
  await box.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("The release goes out on Friday.");
  await page
    .getByRole("button", { name: t("common.save"), exact: true })
    .first()
    .click();
  const save = page.getByRole("dialog", { name: t("documents.save-title", { name }) });
  await save.getByRole("textbox", { name: t("documents.change-note") }).fill("First plan");
  await save.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(page.getByText("The release goes out on Friday.")).toBeVisible();
  await expect(pageTextBox(page, name)).toBeHidden();
  await showInfo(page);
  await expect(
    page.getByText(t("documents.versions.note", { note: "First plan" })).first(),
  ).toBeVisible();
  // The server keeps the text and the note in the newest version.
  const admin = await signInThroughApi(server, ada);
  const newest = await newestVersionOf(admin, documentIds.specs, name);
  expect(newest?.note).toBe("First plan");
  await admin.dispose();
});
