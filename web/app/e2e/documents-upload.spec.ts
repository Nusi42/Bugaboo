import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { ada, bob } from "./support/accounts.ts";
import { prepareLocks } from "./support/document-files-scene.ts";
import {
  messageLike,
  openById,
  openDocumentsOfWeb,
  rowLink,
  showInfo,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { holdUploadParts, settle, waitForUploadDropped } from "./support/held-requests.ts";
import { recordRequests, setBox } from "./support/list-keys.ts";
import { addLockedFile, lockAndVersions } from "./support/locked-files.ts";

// Uploading into the documents and what a lock of somebody else leaves open (DOC-02, DOC-07, UX §4.8): giving up an
// upload, a first file, the badge in the tree, and *Restore* and *Upload new version* of a file somebody holds.

test.use({ preparation: { run: prepareLocks } });

/** How long the page is left to do what it should not (a request after the window was closed), in milliseconds. */
const SETTLE_MS = 500;

/** The window of *Upload new version* once it is open on the page. */
async function openUploadWindow(page: Page) {
  await page.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
  return page.getByRole("dialog");
}

/** A text file for the window to send. */
function someFile(name: string) {
  return { name, mimeType: "text/plain", buffer: Buffer.from("A file on its way.") };
}

test("doc_07 closing the upload window while the file is on its way makes no version and keeps the lock", async ({
  page,
  server,
}) => {
  const name = "on-its-way.txt";
  const id = await addLockedFile(server, name, ada);
  await signIn(page, ada);
  const asked = recordRequests(page);
  const held = await holdUploadParts(page);
  await openById(page, id, name);
  const window = await openUploadWindow(page);
  await window.locator('input[type="file"]').setInputFiles(someFile(name));
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await held.reached;
  // Giving up throws the unfinished upload away at once.
  const dropped = waitForUploadDropped(page);
  await window.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await expect(window).toBeHidden();
  await dropped;
  held.release();
  // Whatever the part did on its way, the sending does not go on to make a version.
  await settle(page, SETTLE_MS);
  expect(asked.filter((url) => url.includes("/finish"))).toEqual([]);
  expect(await lockAndVersions(server, id)).toEqual({ mine: true, versions: 2 });
});

test("doc_07 pressing Upload with no file chosen says to choose one", async ({ page, server }) => {
  const name = "no-file.txt";
  const id = await addLockedFile(server, name, ada);
  await signIn(page, ada);
  await openById(page, id, name);
  const window = await openUploadWindow(page);
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window.getByText(t("documents.upload.choose-first"))).toBeVisible();
  await window.locator('input[type="file"]').setInputFiles(someFile(name));
  await expect(window.getByText(t("documents.upload.choose-first"))).toHaveCount(0);
});

test("doc_07 a file locked by somebody else offers Restore and Upload to nobody else", async ({
  page,
  browser,
  server,
}) => {
  const name = "bobs-file.txt";
  const id = await addLockedFile(server, name, bob);
  await signIn(page, ada);
  await openById(page, id, name);
  await showInfo(page);
  const versions = page.getByRole("list", { name: t("documents.versions.title") });
  await expect(versions.getByRole("listitem")).toHaveCount(2);
  const restore = t("documents.versions.restore-named", { number: 1 });
  await expect(page.getByRole("button", { name: restore })).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: t("documents.upload.open"), exact: true }),
  ).toHaveCount(0);
  // The window that compares two versions offers no *Restore* either.
  await setBox(
    versions.getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) }),
    true,
  );
  await setBox(
    versions.getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) }),
    true,
  );
  await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
  const compare = page.getByRole("dialog", {
    name: t("documents.compare.title", { older: 1, newer: 2 }),
  });
  await expect(compare).toBeVisible();
  await expect(compare.getByRole("button", { name: restore })).toHaveCount(0);
  // Bob, who holds the lock, has *Upload new version*.
  const context = await browser.newContext({ baseURL: server.url, ignoreHTTPSErrors: true });
  const other = await context.newPage();
  await signIn(other, bob);
  await openById(other, id, name);
  await expect(
    other.getByRole("button", { name: t("documents.upload.open"), exact: true }),
  ).toBeVisible();
  await context.close();
});

test("doc_07 the tree shows the badge of a locked file with who holds it", async ({
  page,
  server,
}) => {
  const name = "badge-in-the-tree.txt";
  await addLockedFile(server, name, bob);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  const row = treeOf(page).getByRole("listitem").filter({ hasText: name }).first();
  const since = "@@since@@";
  await expect(row).toContainText(
    messageLike(t("documents.lock.badge", { name: bob.name, since }), since),
  );
  // The name is written in the row, as a phone has no pointer to hover over a pen.
  await expect(row.getByText(bob.name, { exact: true })).toBeVisible();
});

test("doc_07 the tree marks the lock the viewer holds in its own way and says You", async ({
  page,
  server,
}) => {
  const name = "my-badge-in-the-tree.txt";
  await addLockedFile(server, name, ada);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  const row = treeOf(page).getByRole("listitem").filter({ hasText: name }).first();
  await expect(row.getByText(t("documents.lock.mark-mine"), { exact: true })).toBeVisible();
  await expect(row.getByText(ada.name, { exact: true })).toHaveCount(0);
});

test("doc_02 a first file is uploaded from New and stands in the tree", async ({ page }) => {
  const name = "first-file.txt";
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await page.getByRole("button", { name: t("documents.new"), exact: true }).click();
  await page.getByRole("button", { name: t("documents.upload-new"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("documents.upload-new-title") });
  await window.locator('input[type="file"]').setInputFiles(someFile(name));
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window).toBeHidden();
  await expect(rowLink(page, name)).toBeVisible();
});
