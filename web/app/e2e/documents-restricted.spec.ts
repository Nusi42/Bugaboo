import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { addressInProject, paths } from "../src/shared/paths.ts";
import { addToGroup, createGroup } from "./support/access.ts";
import { ada, bob, ownId, signInThroughApi } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import {
  chooseInRow,
  DOCUMENTS_PROJECT,
  documentIds,
  documents,
  prepareDocuments,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { setBox } from "./support/list-keys.ts";

// *Restricted* of a folder (DOC-03, M11-Q1, UX §4.8): set for a group in its window, and gone for a person outside it.

const GROUP = "Design";

test.use({
  preparation: {
    run: async (server) => {
      await prepareDocuments(server);
      const admin = await signInThroughApi(server, ada);
      const group = await createGroup(admin, GROUP);
      await addToGroup(admin, group, await ownId(admin));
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
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await chooseInRow(page, documents.specs, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", {
    name: t("documents.restricted.title", { name: documents.specs }),
  });
  await setBox(window.getByRole("checkbox", { name: GROUP }), true);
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

test("doc_03 the choice to keep a folder from AI is set apart from the groups", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await chooseInRow(page, documents.howTos, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", {
    name: t("documents.restricted.title", { name: documents.howTos }),
  });
  const group = window.getByRole("checkbox", { name: GROUP });
  const kept = window.getByRole("checkbox", { name: t("documents.restricted.kept-from-ai") });
  const apart = window
    .locator('[data-part="documents.option"]')
    .filter({ has: page.getByRole("checkbox", { name: t("documents.restricted.kept-from-ai") }) });
  await expect(apart).toBeVisible();
  await expect(apart).toHaveCSS("border-top-style", "solid");
  const topOf = (control: typeof group) => control.evaluate((el) => el.getBoundingClientRect().top);
  expect(await topOf(kept)).toBeGreaterThan(await topOf(group));
});
