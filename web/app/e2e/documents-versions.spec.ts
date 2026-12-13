import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada, bob, signInThroughApi } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import {
  holdPageEditLock,
  prepareVersions,
  savePage,
  versionedFile,
} from "./support/document-files-scene.ts";
import {
  createDocument,
  DOCUMENTS_PROJECT,
  documentIds,
  documents,
  showInfo,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { setBox } from "./support/list-keys.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";

// The versions of a page and of a file (DOC-02, M11-Q8, UX §4.8): the list, *Compare* of two, *Restore* and *Delete this
// version*.

test.use({ preparation: { run: prepareVersions } });

/** The side of the open document with its versions. */
function versionsOf(page: import("@playwright/test").Page) {
  return page.getByRole("list", { name: t("documents.versions.title") });
}

test("doc_02 two versions of a page are compared and an old one restored", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
  await showInfo(page);
  const list = versionsOf(page);
  await expect(list.getByRole("listitem")).toHaveCount(2);
  await expectGoodInEveryLook(page);
  await setBox(
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) }),
    true,
  );
  await setBox(
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) }),
    true,
  );
  const landmarks = [
    await landmarkOf(page.locator('[data-part="document-head.name"]'), "heading"),
    await landmarkOf(list, "versions"),
  ];
  const movement = await movementWhile(page, landmarks, async () => {
    await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
    await expect(
      page.getByRole("dialog", { name: t("documents.compare.title", { older: 1, newer: 2 }) }),
    ).toBeVisible();
  });
  // The window opens over the page: nothing under it moves.
  expectStill(movement);
  const window = page.getByRole("dialog", {
    name: t("documents.compare.title", { older: 1, newer: 2 }),
  });
  await expect(window.locator("mark")).not.toHaveCount(0);
  // One Close only: the head of the window has it on a computer, the footer on a phone.
  await expect(window.getByRole("button", { name: t("common.close"), exact: true })).toHaveCount(1);
  await window
    .getByRole("button", { name: t("documents.versions.restore-named", { number: 1 }) })
    .click();
  await expect(window).toBeHidden();
  await expect(list.getByRole("listitem")).toHaveCount(3);
  await expect(list.getByRole("listitem").first()).toContainText(
    t("documents.restored-from", { number: 1 }),
  );
});

test("doc_02 two versions of a file are compared side by side", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
  await showInfo(page);
  const list = versionsOf(page);
  await setBox(
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) }),
    true,
  );
  await setBox(
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) }),
    true,
  );
  await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
  const window = page.getByRole("dialog", {
    name: t("documents.compare.title", { older: 1, newer: 2 }),
  });
  await expect(window.getByText(new RegExp(`^${versionedFile.name} · `, "u"))).toHaveCount(2);
  // The server read both as plain words: they are called text files, and their words are compared with the marks.
  await expect(window.getByText(new RegExp(t("documents.file-kind.text"), "u"))).toHaveCount(2);
  await expect(window.locator("mark")).not.toHaveCount(0);
  // The words that went (the older version's "one") are struck through, whole; the words that came are underlined, whole.
  await expect(window.locator("del")).toHaveText("one");
  await expect(window.locator("mark")).toHaveText("two, a little longer");
});

test("doc_02 the picks of two versions are not carried over to another document", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
  await showInfo(page);
  const list = versionsOf(page);
  const pick = (number: number) =>
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number }) });
  await setBox(pick(1), true);
  await setBox(pick(2), true);
  await expect(pick(1)).toBeChecked();
  // Another document, opened inside the app as a link of the tree does: nothing of the first is picked.
  await page.evaluate(
    (address) => {
      window.history.pushState({}, "", address);
      window.dispatchEvent(new PopStateEvent("popstate"));
    },
    documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name),
  );
  await expect(page.locator('[data-part="document-head.name"]')).toHaveText(versionedFile.name);
  await showInfo(page);
  await expect(pick(1)).not.toBeChecked();
  await expect(pick(2)).not.toBeChecked();
});

test("doc_02 Restore is the bordered action of a version and Delete this version the quiet one", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
  await showInfo(page);
  const list = versionsOf(page);
  const restore = list.getByRole("button", {
    name: t("documents.versions.restore-named", { number: 1 }),
  });
  const remove = list.getByRole("button", {
    name: t("documents.versions.delete-named", { number: 1 }),
  });
  await expect(restore).not.toHaveAttribute("data-variant", /quiet/u);
  await expect(remove).toHaveAttribute("data-variant", /quiet/u);
});

test("doc_02 a version is deleted with manage versions after a question", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
  await showInfo(page);
  const list = versionsOf(page);
  await expect(list.getByRole("listitem")).toHaveCount(3);
  // The newest version is neither restored nor deleted.
  await expect(
    list
      .getByRole("listitem")
      .first()
      .getByRole("button", { name: t("documents.versions.delete-named", { number: 3 }) }),
  ).toHaveCount(0);
  await list
    .getByRole("button", { name: t("documents.versions.delete-named", { number: 1 }) })
    .click();
  const question = page.getByRole("alertdialog");
  await expect(question).toContainText(t("documents.versions.delete-text", { number: 1 }));
  await question.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await expect(list.getByRole("listitem")).toHaveCount(3);
  await list
    .getByRole("button", { name: t("documents.versions.delete-named", { number: 1 }) })
    .click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: t("documents.versions.delete-confirm", { number: 1 }) })
    .click();
  await expect(list.getByRole("listitem")).toHaveCount(2);
});

test("doc_02 a text file is called a text file and Download is its one main button", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
  await expect(page.getByText(t("documents.file-kind.text")).first()).toBeVisible();
  await expect(
    page.getByRole("button", { name: t("documents.download-named", { name: versionedFile.name }) }),
  ).toHaveAttribute("data-variant", /primary/u);
  await expect(page.getByRole("button", { name: t("documents.lock.lock") })).not.toHaveAttribute(
    "data-variant",
    /primary/u,
  );
});

test("doc_02 restoring a page that somebody is editing says who is editing it", async ({
  page,
  server,
}) => {
  const name = "Being edited";
  const admin = await signInThroughApi(server, ada);
  const id = await createDocument(admin, { kind: "page", name, text: "One.\n" });
  await savePage(admin, id, "Two.\n", "Second");
  await admin.dispose();
  const editor = await signInThroughApi(server, bob);
  await holdPageEditLock(editor, id);
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await showInfo(page);
  await versionsOf(page)
    .getByRole("button", { name: t("documents.versions.restore-named", { number: 1 }) })
    .click();
  // The answer names the person and the page, not a request that is "not valid".
  const said = new RegExp(`${bob.name}.*${t("editing.this-page")}`, "u");
  await expect(page.getByText(said)).toBeVisible();
  await expect(page.getByText(t("error.request.invalid"))).toHaveCount(0);
  await editor.dispose();
});
