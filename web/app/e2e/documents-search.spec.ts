import { t } from "@bugaboo/messages";
import { expect } from "@playwright/test";

import { paths, projectAddress } from "../src/shared/paths.ts";
import { ada, bob } from "./support/accounts.ts";
import {
  handbook,
  payroll,
  payrollWord,
  handbookWord,
  pdf,
  prepareReach,
  restrictedFolder,
  searchBox,
} from "./support/documents-reach-scene.ts";
import { DOCUMENTS_PROJECT, documents } from "./support/documents.ts";
import { test } from "./support/fixtures.ts";
import { TEXT_READ_WAIT_MS } from "./support/files.ts";
import { signIn } from "./support/flows.ts";
import { ask, dialog } from "./support/quick-search.ts";

// Finding documents (DOC-05, UX §6.2): quick search by name, *Search documents* in a project and across projects, and what
// a restricted folder keeps from a person outside its group.

test.use({ preparation: { run: prepareReach } });

test("doc_05 quick search finds a document by its name", async ({ page }) => {
  await signIn(page, ada);
  await ask(page, "checklist");
  const results = dialog(page).getByRole("listbox", { name: t("search.results") });
  await expect(results.getByRole("group", { name: t("search.documents-heading") })).toBeVisible();
  const option = results.getByRole("option", { name: new RegExp(documents.checklist, "u") });
  await expect(option).toBeVisible();
  await option.click();
  await expect(page.getByRole("heading", { level: 1, name: documents.checklist })).toBeVisible();
});

test("doc_05 a word inside a page is found in search documents", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(handbookWord);
  const hit = page.getByRole("link", { name: handbook.name, exact: true });
  await expect(hit).toBeVisible();
  await expect(page.getByText(t("documents.found-in-page"), { exact: true })).toBeVisible();
  await hit.click();
  await expect(page.getByRole("heading", { level: 1, name: handbook.name })).toBeVisible();
});

test("doc_05 a word inside a pdf is found in search documents", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(pdf.word);
  // The text of a file is read by a job, a moment after the upload.
  await expect(page.getByRole("link", { name: pdf.name, exact: true })).toBeVisible({
    timeout: TEXT_READ_WAIT_MS,
  });
  await expect(page.getByText(t("documents.found-in-file"), { exact: true })).toBeVisible();
});

test("doc_05 search documents works at the top of a project's documents", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(projectAddress(DOCUMENTS_PROJECT) + "/docs");
  await searchBox(page).fill(handbookWord);
  await expect(page.getByRole("link", { name: handbook.name, exact: true })).toBeVisible();
  // The tree stands where it was once the box is empty again.
  await searchBox(page).fill("");
  await expect(
    page.getByRole("navigation", { name: t("documents.tree-label") }).getByRole("link", {
      name: documents.specs,
    }),
  ).toBeVisible();
});

test("doc_05 bob does not find what a restricted folder holds", async ({ page }) => {
  await signIn(page, bob);
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(payrollWord);
  await expect(page.getByText(t("documents.search-nothing"))).toBeVisible();
  await expect(page.getByRole("link", { name: payroll.name })).toHaveCount(0);
});

test("doc_05 the same words find it for ada, who is in the group", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(payrollWord);
  await expect(page.getByRole("link", { name: payroll.name, exact: true })).toBeVisible();
  // The hit names the folder it is in.
  await expect(page.getByText(new RegExp(restrictedFolder, "u"))).toBeVisible();
});
