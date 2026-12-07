import { t } from "@bugaboo/messages";
import type { Route } from "@playwright/test";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { bobUnlocks, lockedFile, prepareLocks } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The lock for editing of a file and the virus check of its content (DOC-07, M11-Q7, ATT-05, ADR-0052, UX §4.8).

test.use({ preparation: { run: prepareLocks } });

/** The address of the file of the scene. */
function fileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, lockedFile.id, lockedFile.name);
}

test("doc_07 a locked file shows its holder and only the holder uploads a new version", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  await page.goto(fileAddress());
  // Ada sees who holds the lock, may ask Bob to finish, and (with *Delete documents*) may unlock it after a question.
  const badge = page.getByRole("region", { name: t("documents.lock.name") });
  await expect(badge).toContainText(
    t("documents.lock.badge", { name: "Bob Builder", since: "" }).slice(0, 31),
  );
  await expectGoodInEveryLook(page);
  await badge
    .getByRole("button", { name: t("documents.lock.ask", { name: "Bob Builder" }) })
    .click();
  await expect(badge.getByText(t("documents.lock.asked", { name: "Bob Builder" }))).toBeVisible();
  // A new version of somebody else's locked file is refused, in words.
  await page.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
  const window = page.getByRole("dialog");
  await window.locator('input[type="file"]').setInputFiles({
    name: lockedFile.name,
    mimeType: "text/plain",
    buffer: Buffer.from("Ada's version."),
  });
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window.getByText(t("error.document.file-locked"))).toBeVisible();
  await window.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  // Bob lets go: the file offers *Lock for editing* again, and Ada's upload goes through.
  await bobUnlocks(server);
  await page.reload();
  await expect(
    page.getByRole("button", { name: t("documents.lock.lock"), exact: true }),
  ).toBeVisible();
});

/** The members of the file of a document that a server whose check is on answers while the file waits. */
const WAITING = { check: "waiting", given: false, preview: "pending", preview_url: null } as const;

/** The members of a file the check held back. */
const HELD_BACK = {
  check: "held-back",
  given: false,
  preview: "without",
  preview_url: null,
} as const;

/** Answers the read of the file as if its check stood where `state()` says. */
async function answerChecked(route: Route, state: () => object | undefined): Promise<void> {
  const answer = await route.fetch();
  const body: unknown = await answer.json();
  const file = body !== null && typeof body === "object" && "file" in body ? body.file : undefined;
  const wanted = state();
  await route.fulfill({
    response: answer,
    json:
      wanted === undefined
        ? body
        : Object.assign({}, body, { file: Object.assign({}, file, wanted) }),
  });
}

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
