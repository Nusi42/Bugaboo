import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { documentAddress } from "../../src/shared/document-address.ts";
import { addressInProject, paths } from "../../src/shared/paths.ts";
import {
  DOCUMENTS_PROJECT,
  editButton,
  openFolder,
  showInfo,
  treeOf,
} from "../support/documents.ts";
import { type Opening } from "./openings.ts";
import { made, named, searchWord } from "./documents-scene.ts";

// What each reference picture of the document screens shows (architecture §11, *Visual tests*): where it opens and what
// a person does next. The names are the `documents` list of the settings.

/** One picture: where it opens and what a person does next. */
export interface Scene {
  readonly opening: Opening;
  readonly act?: (page: Page) => Promise<void>;
}

/** The chips of the page are answered: each issue ID of the text shows its status. */
async function chipsRead(page: Page): Promise<void> {
  await expect(
    page.locator('[data-part="document-page.text"] [data-part="status-pill"]'),
  ).toHaveCount(2);
}

/** Picks a version for *Compare*: its box is a hidden input with a label, so it is picked with the keys, as a person without a pointer does. */
async function pick(page: Page, number: number): Promise<void> {
  await page
    .getByRole("checkbox", { name: t("documents.versions.pick", { number }), exact: true })
    .focus();
  await page.keyboard.press("Space");
}

export const scenes: Readonly<Record<string, Scene>> = {
  documents: {
    opening: {
      address: () => addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT),
    },
    act: async (page) => {
      await openFolder(page, named.specs);
      await expect(
        treeOf(page).getByRole("link", { name: named.login, exact: true }),
      ).toBeVisible();
    },
  },
  "document-page": {
    opening: {
      address: () => documentAddress(DOCUMENTS_PROJECT, made.login, named.login),
    },
    act: async (page) => {
      await expect(page.getByRole("heading", { name: "Sign in with a passkey" })).toBeVisible();
      await chipsRead(page);
    },
  },
  "document-file": {
    opening: { address: () => documentAddress(DOCUMENTS_PROJECT, made.file, named.file) },
    act: async (page) => {
      await showInfo(page);
      await expect(
        page.getByRole("list", { name: t("documents.versions.title") }).getByRole("listitem"),
      ).toHaveCount(2);
    },
  },
  "document-editor": {
    opening: {
      address: () => documentAddress(DOCUMENTS_PROJECT, made.login, named.login),
    },
    act: async (page) => {
      await editButton(page).click();
      await expect(page.getByRole("toolbar", { name: t("documents.toolbar") })).toBeVisible();
    },
  },
  "document-compare": {
    opening: {
      address: () => documentAddress(DOCUMENTS_PROJECT, made.login, named.login),
    },
    act: async (page) => {
      await showInfo(page);
      await pick(page, 1);
      await pick(page, 2);
      await page
        .getByRole("button", {
          name: t("documents.versions.compare"),
          exact: true,
        })
        .click();
      await expect(
        page.getByRole("dialog", {
          name: t("documents.compare.title", { older: 1, newer: 2 }),
        }),
      ).toBeVisible();
    },
  },
  "document-trash": {
    opening: {
      address: () => addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT),
    },
    act: async (page) => {
      await expect(page.getByText(named.notes, { exact: true })).toBeVisible();
    },
  },
  "documents-search": {
    opening: { address: () => paths.searchDocuments },
    act: async (page) => {
      const box = page.getByRole("searchbox", {
        name: t("documents.search-label"),
        exact: true,
      });
      await box.fill(searchWord);
      await expect(
        page.getByRole("link", { name: named.login, exact: true }).first(),
      ).toBeVisible();
    },
  },
};
