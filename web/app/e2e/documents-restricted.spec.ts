import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { addToGroup, createGroup, giveRole, roleName } from "./support/access.ts";
import { ada, bob, createPerson, ownId, signInThroughApi } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import {
  DOCUMENTS_PROJECT,
  documentIds,
  documents,
  prepareDocuments,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// *Restricted* of a folder (DOC-03, M11-Q1, UX §4.8): set for a group in its window, and gone for a person outside it.

const GROUP = "Design";

test.use({
  preparation: {
    run: async (server) => {
      await prepareDocuments(server);
      const admin = await signInThroughApi(server, ada);
      const bobSession = await createPerson(server, admin, bob);
      await giveRole(admin, await ownId(bobSession), roleName.teamMember, DOCUMENTS_PROJECT);
      const group = await createGroup(admin, GROUP);
      await addToGroup(admin, group, await ownId(admin));
      await bobSession.dispose();
      await admin.dispose();
    },
  },
});

test("doc_03 a restricted folder is set for a group and gone for a person outside it", async ({
  page,
  browser,
  server,
}) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.specs, documents.specs));
  await page
    .getByRole("button", { name: t("documents.more-of", { name: documents.specs }), exact: true })
    .first()
    .click();
  await page.getByRole("menuitem", { name: t("documents.restricted.menu") }).click();
  const window = page.getByRole("dialog", {
    name: t("documents.restricted.title", { name: documents.specs }),
  });
  await window.getByRole("checkbox", { name: GROUP }).check();
  await expectGoodInEveryLook(page);
  await window.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(window).toBeHidden();
  // The tree marks the folder quietly for a person who sees it.
  await expect(
    treeOf(page)
      .getByRole("listitem")
      .filter({ hasText: documents.specs })
      .first()
      .getByText(t("documents.restricted.mark")),
  ).toBeAttached();
  // Bob, who is not in the group, does not find the folder in the tree, and its address says *Not found*.
  const context = await browser.newContext({ baseURL: server.url, ignoreHTTPSErrors: true });
  const other = await context.newPage();
  await signIn(other, bob);
  await other.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.howTos, documents.howTos));
  await expect(treeOf(other).getByRole("link", { name: documents.specs })).toHaveCount(0);
  await other.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.specs, documents.specs));
  await expect(
    other.getByRole("heading", { level: 1, name: t("page.not-found.title") }),
  ).toBeVisible();
  await context.close();
});
