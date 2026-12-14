import { t } from "@bugaboo/messages";
import { type Browser, expect, type Page } from "@playwright/test";

import { addressInProject, paths } from "../../src/shared/paths.ts";
import {
  ada,
  ana,
  ben,
  documentOf,
  forget,
  good,
  lea,
  openDocumentAt,
  plan,
  previewOf,
  type Instance,
  views,
} from "./demo-m11-common.ts";
import { textPdf } from "./documents-pdf.ts";
import { searchBox } from "./documents-reach-scene.ts";
import { messageLike, showInfo } from "./documents.ts";
import { answerChecked, HELD_BACK, WAITING } from "./file-check-states.ts";
import { PREVIEW_WAIT_MS, screenshot, TEXT_READ_WAIT_MS } from "./files.ts";
import { anotherBrowser, signIn } from "./flows.ts";

// Steps 5 to 8 of the exit demo of M11 (`m11-exit-demo.spec.ts`): the lock of the wireframes, a word
// that stands only inside a PDF, the virus check of a new file and the file storage.
//
// The server of the browser tests has no scanner and keeps its files on this computer. Step 7 shows
// the states the server answers with the scanner of the tests on, as `files-check.spec.ts` does, and
// `exit_demo_m11.rs` of `bb-server` proves them on both databases with that scanner. Step 8 shows the
// page of the file storage as a server on S3-compatible storage answers it and the same file with its
// preview; `exit_demo_m11_store.rs` moves the files with `bugaboo files move` to the fake store of the
// tests, reads each one back and restores one from a backup.

/** The file of the plan that Lea locks and whose text holds the word only it holds. */
const wireframes =
  plan.files.find((file: { readonly name: string }) => file.name === plan.locked.file) ??
  plan.files[0];

/** The address of the wireframes, as Lea, who is in the group of their folder, finds it. */
function wireframesAddress(server: Instance): Promise<string> {
  return documentOf(
    server,
    wireframes?.project ?? "",
    wireframes?.folder ?? null,
    plan.locked.file,
    lea(),
  );
}

/** The badge of the lock of the open file. */
function badgeOf(page: Page) {
  return page.getByRole("region", { name: t("documents.lock.name") });
}

/** What a moment stands as in the words of a badge. */
const SINCE = "@@since@@";

/** Lea, in a browser of her own, uploads her new version of the wireframes; the upload ends her lock. */
async function leaUploadsHers(browser: Browser, server: Instance, id: string): Promise<void> {
  const hers = await anotherBrowser(browser, server);
  await signIn(hers, lea());
  await openDocumentAt(hers, views.project, id, plan.locked.file);
  await hers.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
  const window = hers.getByRole("dialog");
  await window.locator('input[type="file"]').setInputFiles({
    name: plan.locked.file,
    mimeType: "application/pdf",
    buffer: Buffer.from(textPdf([...(wireframes?.lines ?? []), "Lea moved the passkey button."])),
  });
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window).toBeHidden();
  // Her new version ends her lock: the file offers *Lock for editing* again.
  await expect(
    hers.getByRole("button", { name: t("documents.lock.lock"), exact: true }),
  ).toBeVisible();
  await hers.context().close();
}

/** Step 5: Lea locks the wireframes; Ana sees who holds the lock and has no upload; Lea uploads and lets go. */
export async function leaLocksAFile(page: Page, browser: Browser, server: Instance): Promise<void> {
  const id = await wireframesAddress(server);
  await signIn(page, lea());
  await openDocumentAt(page, views.project, id, plan.locked.file);
  // The sample left the file locked by her: she lets go and locks it again.
  await badgeOf(page)
    .getByRole("button", { name: t("documents.lock.unlock"), exact: true })
    .click();
  await page.getByRole("button", { name: t("documents.lock.lock"), exact: true }).click();
  await expect(badgeOf(page)).toContainText(
    messageLike(t("documents.lock.badge-mine", { since: SINCE }), SINCE),
  );
  await good(page, "05-a-lea-locks-the-wireframes");
  await forget(page);
  await signIn(page, ana());
  await openDocumentAt(page, views.project, id, plan.locked.file);
  await expect(badgeOf(page)).toContainText(
    messageLike(t("documents.lock.badge", { name: lea().name, since: SINCE }), SINCE),
  );
  await expect(
    page.getByRole("button", { name: t("documents.upload.open"), exact: true }),
  ).toHaveCount(0);
  await good(page, "05-b-ana-sees-who-holds-it");
  await leaUploadsHers(browser, server, id);
  await page.reload();
  await expect(badgeOf(page)).toHaveCount(0);
  await showInfo(page);
  const list = page.getByRole("list", { name: t("documents.versions.title") });
  await expect(list.getByRole("listitem")).toHaveCount(2);
  await good(page, "05-c-her-version-and-no-lock");
}

/** Searches the documents for the word only the PDF holds. */
async function searchForTheWord(page: Page): Promise<void> {
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(plan.insideOnly);
}

/** Step 6: Ana finds the word that stands only inside the PDF; Ben, outside the group *Design*, does not. */
export async function anaFindsTextInsideAPdf(page: Page): Promise<void> {
  await signIn(page, ana());
  await searchForTheWord(page);
  // The text of a new version is read by a job, a moment after the upload of step 5.
  await expect(page.getByRole("link", { name: plan.locked.file, exact: true })).toBeVisible({
    timeout: TEXT_READ_WAIT_MS,
  });
  await expect(page.getByText(t("documents.found-in-file"), { exact: true })).toBeVisible();
  await good(page, "06-a-ana-finds-the-word-in-the-pdf");
  await forget(page);
  await signIn(page, ben());
  await searchForTheWord(page);
  await expect(page.getByText(t("documents.search-nothing"))).toBeVisible();
  await expect(page.getByRole("link", { name: plan.locked.file })).toHaveCount(0);
  await good(page, "06-b-ben-finds-nothing");
}

/** The picture Lea uploads in step 7. */
const SKETCH = "login-sketch.png";

/** Lea uploads a picture to the top of the documents, from *New*. */
async function leaUploadsASketch(page: Page): Promise<void> {
  await page.getByRole("button", { name: t("documents.new"), exact: true }).click();
  await page.getByRole("button", { name: t("documents.upload-new"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("documents.upload-new-title") });
  await window.locator('input[type="file"]').setInputFiles(screenshot(SKETCH));
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window).toBeHidden();
}

/** Step 7: a new file waits for its check, then shows its preview; a held back file cannot be downloaded. */
export async function aFileWaitsForItsVirusCheck(page: Page, server: Instance): Promise<void> {
  await signIn(page, lea());
  await page.goto(addressInProject(paths.projectDocuments, views.project));
  await leaUploadsASketch(page);
  const id = await documentOf(server, views.project, null, SKETCH);
  let state: object | undefined = WAITING;
  await page.route(`**/api/v1/projects/${views.project}/documents/${id}`, (route) =>
    answerChecked(route, () => state),
  );
  const preview = page.getByRole("img", { name: t("files.preview-of", { name: SKETCH }) });
  const download = page.getByRole("button", {
    name: t("documents.download-named", { name: SKETCH }),
  });
  await openDocumentAt(page, views.project, id, SKETCH);
  await expect(page.getByText(t("files.waiting-for-check"))).toBeVisible();
  await expect(download).toHaveCount(0);
  await expect(preview).toHaveCount(0);
  await good(page, "07-a-waiting-for-its-check");
  // The check finds it clean: once the server has its preview, the page is read again.
  await expect
    .poll(() => previewOf(server, views.project, id, lea()), { timeout: PREVIEW_WAIT_MS })
    .toBe("ready");
  state = undefined;
  await page.reload();
  await expect(download).toBeVisible();
  await expect(preview).toBeVisible({ timeout: PREVIEW_WAIT_MS });
  await good(page, "07-b-checked-with-its-preview");
  state = HELD_BACK;
  await page.reload();
  await expect(page.getByText(t("files.held-back"))).toBeVisible();
  await expect(download).toHaveCount(0);
  await good(page, "07-c-held-back");
  await page.unrouteAll();
}

/** Step 8: the page of the file storage names S3-compatible storage, and the files open with their previews. */
export async function theFilesLiveInS3CompatibleStorage(
  page: Page,
  server: Instance,
): Promise<void> {
  await page.route("**/api/v1/admin/file-storage", (route) =>
    route.fulfill({ json: { store: "s3" } }),
  );
  await signIn(page, ada());
  await page.goto(paths.fileStorage);
  await expect(
    page.getByText(t("file-storage.held-in", { store: t("file-storage.s3") })),
  ).toBeVisible();
  await good(page, "08-a-the-files-are-in-s3-compatible-storage");
  await page.unrouteAll();
  await forget(page);
  await signIn(page, lea());
  const id = await wireframesAddress(server);
  await openDocumentAt(page, views.project, id, plan.locked.file);
  await expect(
    page.getByRole("img", { name: t("files.preview-of", { name: plan.locked.file }) }),
  ).toBeVisible({ timeout: PREVIEW_WAIT_MS });
  await good(page, "08-b-the-wireframes-open-with-their-preview");
}
