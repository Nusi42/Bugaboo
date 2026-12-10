import { t } from "@bugaboo/messages";
import { documentAddress } from "../src/shared/document-address.ts";
import { ada, bob } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { lockedFile, prepareLocks } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, showInfo } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { answerChecked, HELD_BACK, WAITING } from "./support/file-check-states.ts";
import { signIn } from "./support/flows.ts";

// The lock for editing of a file and the virus check of its content (DOC-07, M11-Q7, ATT-05, ADR-0052, UX §4.8).

test.use({ preparation: { run: prepareLocks } });

/** The address of the file of the scene. */
function fileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, lockedFile.id, lockedFile.name);
}

/** The pattern a message matches, with what the app writes into `placeholder` (a moment) left open. */
function messageLike(text: string, placeholder: string): RegExp {
  const escaped = text.replaceAll(/[$()*+.?[\\\]^{|}]/gu, String.raw`\$&`);
  return new RegExp(escaped.replace(placeholder, ".+"), "u");
}

test("doc_07 a locked file shows its holder and only the holder uploads a new version", async ({
  page,
  browser,
  server,
}) => {
  await signIn(page, ada);
  await page.goto(fileAddress());
  // Ada sees who holds the lock, may ask Bob to finish, and has no *Upload new version*: it is for the holder.
  const badge = page.getByRole("region", { name: t("documents.lock.name") });
  const since = "@@since@@";
  await expect(badge).toContainText(
    messageLike(t("documents.lock.badge", { name: bob.name, since }), since),
  );
  await expect(badge).toContainText(
    t("documents.lock.rule", { name: bob.name, end: "" }).slice(0, 20),
  );
  await expect(
    page.getByRole("button", { name: t("documents.upload.open"), exact: true }),
  ).toHaveCount(0);
  await expectGoodInEveryLook(page);
  await badge.getByRole("button", { name: t("documents.lock.ask", { name: bob.name }) }).click();
  await expect(badge.getByText(t("documents.lock.asked", { name: bob.name }))).toBeVisible();
  // Bob, in a window of his own, holds the lock: it is his, and he ends it.
  const context = await browser.newContext({ baseURL: server.url, ignoreHTTPSErrors: true });
  const other = await context.newPage();
  await signIn(other, bob);
  await other.goto(fileAddress());
  const hers = other.getByRole("region", { name: t("documents.lock.name") });
  await expect(hers).toContainText(messageLike(t("documents.lock.badge-mine", { since }), since));
  await expect(
    other.getByRole("button", { name: t("documents.upload.open"), exact: true }),
  ).toBeVisible();
  await hers.getByRole("button", { name: t("documents.lock.unlock"), exact: true }).click();
  await expect(
    other.getByRole("button", { name: t("documents.lock.lock"), exact: true }),
  ).toBeVisible();
  await context.close();
  // Ada's page is out of date: asking Bob again is refused in words, in place.
  await badge.getByRole("button", { name: t("documents.lock.ask", { name: bob.name }) }).click();
  await expect(page.getByRole("alert")).not.toHaveCount(0);
});

test("doc_07 a person locks a free file, uploads a new version and sees it listed", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(fileAddress());
  await page.getByRole("button", { name: t("documents.lock.lock"), exact: true }).click();
  await page.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
  const window = page.getByRole("dialog");
  await window.locator('input[type="file"]').setInputFiles({
    name: lockedFile.name,
    mimeType: "text/plain",
    buffer: Buffer.from("Ada's version."),
  });
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window).toBeHidden();
  await showInfo(page);
  const list = page.getByRole("list", { name: t("documents.versions.title") });
  await expect(list.getByRole("listitem")).toHaveCount(2);
});

test("att_05 a document file waits for its check and then shows its preview", async ({ page }) => {
  await signIn(page, ada);
  let state: object | undefined = WAITING;
  await page.route(`**/api/v1/projects/${DOCUMENTS_PROJECT}/documents/${lockedFile.id}`, (route) =>
    answerChecked(route, () => state),
  );
  await page.goto(fileAddress());
  await expect(page.getByText(t("files.waiting-for-check"))).toBeVisible();
  await expect(
    page.getByRole("button", { name: t("documents.download-named", { name: lockedFile.name }) }),
  ).toHaveCount(0);
  await expectGoodInEveryLook(page);
  // The check finds it clean: the file is read again and *Download* comes without a reload.
  state = undefined;
  await page.reload();
  await expect(page.getByText(t("files.waiting-for-check"))).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: t("documents.download-named", { name: lockedFile.name }) }),
  ).toBeVisible();
});

test("att_05 a held back file cannot be downloaded", async ({ page }) => {
  await signIn(page, ada);
  await page.route(`**/api/v1/projects/${DOCUMENTS_PROJECT}/documents/${lockedFile.id}`, (route) =>
    answerChecked(route, () => HELD_BACK),
  );
  await page.goto(fileAddress());
  await expect(page.getByText(t("files.held-back"))).toBeVisible();
  await expect(
    page.getByRole("button", { name: t("documents.download-named", { name: lockedFile.name }) }),
  ).toHaveCount(0);
  await expectGoodInEveryLook(page);
});
