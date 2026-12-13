import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { issueAddress, paths } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  documentIds,
  documents,
  openDocument,
  pageTextBox,
  prepareDocuments,
  readyMade,
  showInfo,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// What stands around a page (DOC-04, DOC-06, ISS-07, CF-08, UX §4.8, §4.4): its chips and the issue's *Documents*,
// *Follow*, an own field in *Details*, and a page that starts from a ready-made page an administrator changed.

test.use({ preparation: { run: prepareDocuments } });
test.describe.configure({ mode: "serial" });

test("doc_04 a chip shows the status and an issue lists the page under documents", async ({
  page,
}) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  const chip = page.locator('[data-part="document-page.text"] [data-part="status-pill"]');
  await expect(chip.first()).toBeVisible();
  await page.goto(issueAddress("WEB-1"));
  const block = page.getByRole("region", { name: t("documents.of-issue") });
  await expect(block.getByRole("link", { name: documents.login })).toBeVisible();
  await expect(block.getByText(t("documents.issue-mentioned-in"))).toBeVisible();
});

test("iss_07 following a page", async ({ page, server }) => {
  await signIn(page, ada);
  await openDocument(page, "checklist");
  await showInfo(page);
  // The maker of a page follows it from the start.
  await page
    .getByRole("button", { name: t("followers.stop"), exact: true })
    .first()
    .click();
  await expect(
    page.getByRole("button", { name: t("followers.follow"), exact: true }).first(),
  ).toBeVisible();
  const admin = await signInThroughApi(server, ada);
  const found = dataOf(
    await admin.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document: documentIds.checklist } },
    }),
  );
  expect(found.following).toBe(false);
  await admin.dispose();
});

test("cf_08 an own field set on a page", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  const field = dataOf(
    await admin.client.POST("/api/v1/fields", {
      body: { name: "Audience", kind: "text", applies_to: "documents" },
    }),
  );
  await signIn(page, ada);
  await openDocument(page, "checklist");
  await showInfo(page);
  const box = page.getByLabel("Audience", { exact: true });
  await box.fill("Support");
  await box.press("Enter");
  await expect
    .poll(async () => {
      const found = dataOf(
        await admin.client.GET("/api/v1/projects/{project}/documents/{document}", {
          params: { path: { project: DOCUMENTS_PROJECT, document: documentIds.checklist } },
        }),
      );
      return found.own_fields[field.id];
    })
    .toBe("Support");
  await admin.dispose();
});

test("doc_06 an administrator changes a ready-made page and a new page starts from it", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  await page.goto(paths.readyMadePages);
  await page
    .getByRole("link", { name: t("documents.ready-made.edit-named", { name: readyMade.name }) })
    .click();
  const box = pageTextBox(page, readyMade.name);
  await box.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("Who was told");
  await page.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(page.getByText(t("save.saved"), { exact: false }).first()).toBeVisible();
  const admin = await signInThroughApi(server, ada);
  const made = dataOf(
    await admin.client.POST("/api/v1/projects/{project}/documents", {
      params: { path: { project: DOCUMENTS_PROJECT } },
      body: { kind: "page", name: "Incident of Monday", ready_made: readyMade.id },
    }),
  );
  expect(made.page?.text).toContain("Who was told");
  await admin.dispose();
});
