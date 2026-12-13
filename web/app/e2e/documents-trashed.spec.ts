import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, signInThroughApi, type Instance } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { deleteDocument, prepareTrash } from "./support/document-files-scene.ts";
import {
  chooseInOpened,
  createDocument,
  DOCUMENTS_PROJECT,
  documents,
  editButton,
  expectInTree,
  failTrashRead,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// A page in the trash and the page of the trash (DOC-08, ADR-0051, decision 11, UX §4.8): what an open or saved-link page
// says once it is in the trash, Delete and Undo, a trash that cannot be read, and the words about how long it keeps.

test.use({ preparation: { run: prepareTrash } });

/** Makes a page of its own for a test (the tests of a file share one server); its address. */
async function freshPage(server: Instance, name: string): Promise<string> {
  const admin = await signInThroughApi(server, ada);
  const id = await createDocument(admin, { kind: "page", name, text: "Words.\n" });
  await admin.dispose();
  return id;
}

test("doc_08 a page that is in the trash says so when it is opened and offers Restore only", async ({
  page,
  server,
}) => {
  const name = "Thrown away";
  const id = await freshPage(server, name);
  const admin = await signInThroughApi(server, ada);
  await deleteDocument(admin, id);
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await expect(page.getByText(t("documents.trashed.notice"))).toBeVisible();
  await expect(
    page.getByRole("button", { name: t("documents.trash.restore"), exact: true }),
  ).toBeVisible();
  // Restore is the one action and the primary one: no menu of the page or of its row is offered, and nothing that changes
  // the page or pins it.
  await expect(
    page.getByRole("button", { name: t("documents.trash.restore"), exact: true }),
  ).toHaveAttribute("data-variant", /primary/u);
  // On a phone the bar of the page has no More (the More of the app's own bar is another button, in another place).
  await expect(
    page
      .locator('[data-part="page-bar"]')
      .getByRole("button", { name: t("documents.more"), exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: t("documents.more-of", { name }), exact: true }),
  ).toHaveCount(0);
  await expect(editButton(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: t("pins.pin"), exact: true })).toHaveCount(0);
  await expectGoodInEveryLook(page);
  await page.getByRole("button", { name: t("documents.trash.restore"), exact: true }).click();
  await expect(page.getByText(t("documents.trashed.notice"))).toHaveCount(0);
  await expect(editButton(page)).toBeVisible();
});

test("doc_08 Delete puts a page into the trash and Undo brings it back", async ({
  page,
  server,
}) => {
  const name = "Deleted and undone";
  const id = await freshPage(server, name);
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await chooseInOpened(page, name, t("documents.delete"));
  await expect(page.getByText(t("documents.deleted", { name }))).toBeVisible();
  // The open page now says it is in the trash, and the tree no longer lists it.
  await expect(page.getByText(t("documents.trashed.notice"))).toBeVisible();
  await expectInTree(page, name, false);
  await page.getByRole("button", { name: t("common.undo") }).click();
  await expect(page.getByText(t("documents.trashed.notice"))).toHaveCount(0);
  await expect(editButton(page)).toBeVisible();
  await expectInTree(page, name, true);
});

test("doc_08 a trash that cannot be read says so and does not say it is empty", async ({
  page,
}) => {
  await failTrashRead(page);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  await expect(page.getByRole("alert")).toHaveText(t("error.access.forbidden"));
  await expect(page.getByText(t("documents.trash.none"))).toHaveCount(0);
});

test("doc_08 a project that keeps its documents longer says where they are kept when the trash lets go", async ({
  page,
  server,
}) => {
  const admin = await signInThroughApi(server, ada);
  dataOf(
    await admin.client.PUT("/api/v1/projects/{project}/settings/{key}", {
      params: { path: { project: DOCUMENTS_PROJECT, key: "keeping.document-years" } },
      body: { value: 6 },
    }),
  );
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  await expect(
    page.getByText(t("documents.trash.kept", { period: t("keep-length.years", { count: 6 }) })),
  ).toBeVisible();
  await expect(
    page.getByText(t("documents.trash.stays", { period: t("keep-length.days", { count: 30 }) })),
  ).toBeVisible();
});

test("doc_08 a row of the trash has its icon and says who and when, not the word Deleted", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  const row = page
    .getByRole("table", { name: t("documents.trash.list") })
    .getByRole("row")
    .filter({ hasText: documents.checklist });
  await expect(row).not.toContainText(/Deleted by/u);
  await expect(row).toContainText(ada.name);
  await expect(row.locator("svg").first()).toBeVisible();
  // A folder says how many pages and files went into the trash with it; a page does not.
  await expect(row).not.toContainText(/\d+ files?/u);
  const folder = page
    .getByRole("table", { name: t("documents.trash.list") })
    .getByRole("row")
    .filter({ hasText: documents.specs });
  // Specs holds one page and no file: only the page is counted, and the none is not written out.
  await expect(folder).toContainText(/· 1 page(?!s)/u);
  await expect(folder).not.toContainText(/\d+ files?/u);
});
