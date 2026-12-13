import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { prepareLocks } from "./support/document-files-scene.ts";
import { openById } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import {
  failedRequests,
  holdUploadFinish,
  holdUploadStart,
  settle,
  waitForUploadDropped,
} from "./support/held-requests.ts";
import { addLockedFile, lockAndVersions } from "./support/locked-files.ts";

// Giving up an upload at the two moments the first tests did not reach (DOC-02, DOC-07): before the server has said the ID
// of the upload, and while the finish is on its way.

test.use({ preparation: { run: prepareLocks } });

/** How long the page is left to do what it should not, in milliseconds. */
const SETTLE_MS = 500;

/** Opens *Upload new version* of the file and presses *Upload* with a file chosen. */
async function startUpload(page: Page, name: string) {
  await page.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
  const window = page.getByRole("dialog");
  await window
    .locator('input[type="file"]')
    .setInputFiles({ name, mimeType: "text/plain", buffer: Buffer.from("A file on its way.") });
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  return window;
}

test("doc_07 closing the window before the server has said the ID of the upload still throws that upload away", async ({
  page,
  server,
}) => {
  const name = "before-the-id.txt";
  const id = await addLockedFile(server, name, ada);
  await signIn(page, ada);
  const held = await holdUploadStart(page);
  await openById(page, id, name);
  const window = await startUpload(page, name);
  await held.reached;
  await window.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await expect(window).toBeHidden();
  // The server makes the upload and answers; the page learns its ID only now, and throws it away.
  const dropped = waitForUploadDropped(page);
  held.release();
  await dropped;
  await settle(page, SETTLE_MS);
  expect(await lockAndVersions(server, id)).toEqual({ mine: true, versions: 2 });
});

test("doc_07 closing the window while the finish is on its way gives up that request too", async ({
  page,
  server,
}) => {
  const name = "while-finishing.txt";
  const id = await addLockedFile(server, name, ada);
  await signIn(page, ada);
  const failed = failedRequests(page);
  const held = await holdUploadFinish(page);
  await openById(page, id, name);
  const window = await startUpload(page, name);
  await held.reached;
  const dropped = waitForUploadDropped(page);
  await window.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await expect(window).toBeHidden();
  await dropped;
  await settle(page, SETTLE_MS);
  expect(failed.some((url) => url.includes("/finish"))).toBe(true);
  // The held finish never reached the server, so the file has the versions it had.
  expect(await lockAndVersions(server, id)).toEqual({ mine: true, versions: 2 });
});
