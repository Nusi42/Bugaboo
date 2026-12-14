import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { addressInProject, paths } from "../../src/shared/paths.ts";
import { closeTheSheet } from "./demo.ts";
import {
  ana,
  documentOf,
  good,
  lea,
  openDocumentAt,
  plan,
  type Instance,
} from "./demo-m11-common.ts";
import { chooseInRow, rowLink } from "./documents.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { ask, dialog } from "./quick-search.ts";

// Steps 10 and 11 of the exit demo of M11 (`m11-exit-demo.spec.ts`): Lea deletes the folder *Old
// specs* of the handbook, finds it in its trash with its pages and files, and restores it; Ana pins
// *Login flow*, and it stands under *Pinned*, under *Recently opened* on *Home*, and in quick search.

/** The folder Lea deletes and restores. */
const OLD_SPECS = "Old specs";

/** The project of the folder: the handbook. */
const HANDBOOK = plan.handbook;

/** The number of pages and of files the folder holds in the plan. */
function heldIn(folder: string): { readonly pages: number; readonly files: number } {
  const inside = (entry: { readonly project: string; readonly folder: string | null }) =>
    entry.project === HANDBOOK && entry.folder === folder;
  return { pages: plan.pages.filter(inside).length, files: plan.files.filter(inside).length };
}

/** Step 10: Lea deletes *Old specs*, finds it in the trash with what it holds, and restores it. */
export async function aDeletedFolderComesBack(page: Page): Promise<void> {
  await signIn(page, lea());
  await page.goto(addressInProject(paths.projectDocuments, HANDBOOK));
  await chooseInRow(page, OLD_SPECS, t("documents.delete"));
  await expect(page.getByText(t("documents.deleted", { name: OLD_SPECS }))).toBeVisible();
  await good(page, "10-a-the-folder-is-deleted");
  await page.goto(addressInProject(paths.projectDocumentsTrash, HANDBOOK));
  const list = page.getByRole("table", { name: t("documents.trash.list") });
  const row = list.getByRole("row").filter({ hasText: OLD_SPECS });
  await expect(row).toContainText(t("documents.trash.inside", heldIn(OLD_SPECS)));
  await good(page, "10-b-in-the-trash-with-its-pages-and-files");
  await list
    .getByRole("button", { name: t("documents.trash.restore-named", { name: OLD_SPECS }) })
    .click();
  await expect(row).toHaveCount(0);
  await page.goto(addressInProject(paths.projectDocuments, HANDBOOK));
  await expect(rowLink(page, OLD_SPECS)).toBeVisible();
  await good(page, "10-c-the-folder-is-back");
}

/** Where *Pinned* is: the section of the sidebar, or the first section of the sheet *More* of a phone, opened. */
async function pinnedOn(page: Page): Promise<Locator> {
  if (layoutOf(page) === "computer") {
    return page.getByRole("region", { name: t("pins.heading") });
  }
  await page.getByRole("button", { name: t("shell.more"), exact: true }).click();
  return page
    .getByRole("dialog", { name: t("shell.more") })
    .getByRole("region", { name: t("pins.heading") });
}

/** Step 11: Ana pins *Login flow*; it is under *Pinned*, under *Recently opened*, and in quick search. */
export async function anaReachesHerDocumentsFast(page: Page, server: Instance): Promise<void> {
  const flow = plan.page;
  const id = await documentOf(server, flow.project, flow.folder, flow.name);
  await signIn(page, ana());
  await openDocumentAt(page, flow.project, id, flow.name);
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  await expect(page.getByRole("button", { name: t("pins.unpin"), exact: true })).toBeVisible();
  await page.goto(paths.home);
  const pinned = await pinnedOn(page);
  await expect(pinned.getByRole("link", { name: flow.name, exact: true })).toBeVisible();
  await good(page, "11-a-pinned");
  await closeTheSheet(page);
  const recent = page.getByRole("region", { name: t("home.recent"), exact: true });
  await expect(recent.getByRole("link", { name: flow.name, exact: true })).toBeVisible();
  await good(page, "11-b-recently-opened-on-home");
  await ask(page, flow.name);
  const option = dialog(page)
    .getByRole("group", { name: t("search.documents-heading") })
    .getByRole("option", { name: new RegExp(`^${flow.name}`, "u") });
  await expect(option).toBeVisible();
  await good(page, "11-c-quick-search-finds-it");
  await option.click();
  await expect(page.getByRole("heading", { level: 1, name: flow.name })).toBeVisible();
}
