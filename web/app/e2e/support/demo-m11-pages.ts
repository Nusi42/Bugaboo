import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { addressInProject, issueAddress, paths } from "../../src/shared/paths.ts";
import { signInThroughApi } from "./accounts.ts";
import { pressSave } from "./crowd-documents.ts";
import {
  ada,
  ben,
  chainKey,
  documentOf,
  forget,
  good,
  lea,
  openDocumentAt,
  plan,
  type Instance,
  views,
} from "./demo-m11-common.ts";
import { chooseInRow, editButton, pageTextBox } from "./documents.ts";
import { signIn } from "./flows.ts";
import { readDocument } from "./page-edits.ts";

// Steps 1 and 2 of the exit demo of M11 (`m11-exit-demo.spec.ts`): Lea writes a page from the
// ready-made page *Specification* that names two issues, which show as chips with their status, and
// the issue lists the page under *Documents*; Ben reads *Login flow* of the sample, whose third Issue
// ID is of an issue he may not see: it stays plain text, and that issue does not exist for him.

/** The page Lea writes in step 1; the sample's own *Login flow* is the page of steps 2 and 4. */
export const NEW_PAGE = "Password reset";

/** The ready-made page that comes with the program and Lea starts from, as the server names it in English. */
const SPECIFICATION = "Specification";

/** The two issues Lea names, by their counting number in the chain of part 9. */
const NAMED = [142, 147] as const;

/** The chips of the text of the open page, as it is shown (not edited). */
function chipsShown(page: Page) {
  return page.locator('[data-part="document-page.text"] [data-part="status-pill"]');
}

/** The block *Documents* of an issue page. */
function documentsOfIssue(page: Page) {
  return page.getByRole("region", { name: t("documents.of-issue") });
}

/** Step 1: Lea writes a page from *Specification* that names two issues, and saves it with a change note. */
export async function leaWritesAPageThatMentionsIssues(page: Page): Promise<void> {
  const folder = plan.page.folder;
  await signIn(page, lea());
  await page.goto(addressInProject(paths.projectDocuments, views.project));
  await chooseInRow(page, folder, t("documents.new-page-here"));
  const window = page.getByRole("dialog", { name: t("documents.new-page-in", { folder }) });
  await window.getByRole("textbox", { name: t("documents.name") }).fill(NEW_PAGE);
  await window.getByRole("radio", { name: SPECIFICATION }).check();
  await window.getByRole("button", { name: t("documents.create-page") }).click();
  await expect(page.getByRole("heading", { name: NEW_PAGE, level: 1 })).toBeVisible();
  await editButton(page).click();
  const box = pageTextBox(page, NEW_PAGE);
  await box.click();
  await page.keyboard.press("Control+End");
  const [first, second] = NAMED.map((number) => chainKey(number));
  await page.keyboard.type(`A reset of the password fails (${first}) and holds up ${second} `);
  // The IDs become chips with their status while she types.
  await expect(box.locator('[data-part="status-pill"]')).toHaveCount(NAMED.length);
  await good(page, "01-a-chips-while-typing");
  await pressSave(page, NEW_PAGE, "Names the issues of the reset");
  await expect(box).toBeHidden();
  await expect(chipsShown(page)).toHaveCount(NAMED.length);
  await good(page, "01-b-the-saved-page");
  await page.goto(issueAddress(first ?? ""));
  const block = documentsOfIssue(page);
  await expect(block.getByRole("link", { name: NEW_PAGE, exact: true })).toBeVisible();
  await expect(block.getByText(t("documents.issue-mentioned-in")).first()).toBeVisible();
  await block.scrollIntoViewIfNeeded();
  await good(page, "01-c-the-issue-lists-the-page");
}

/** The Issue IDs *Login flow* names, as Ada reads its text: the two of the chain, then the hidden one. */
async function namedInLoginFlow(server: Instance, id: string): Promise<readonly string[]> {
  const session = await signInThroughApi(server, ada());
  const { text } = await readDocument(session, id);
  await session.dispose();
  return (text ?? "").split("\n")[0]?.match(/\b[A-Z]+-[A-Z0-9]+\b/gu) ?? [];
}

/** Step 2: on *Login flow* Ben sees chips for the two issues he may see, and the third ID as plain text. */
export async function benSeesNoChipForAHiddenIssue(page: Page, server: Instance): Promise<void> {
  const flow = plan.page;
  const id = await documentOf(server, flow.project, flow.folder, flow.name);
  const keys = await namedInLoginFlow(server, id);
  expect(keys).toHaveLength(3);
  const hidden = keys[2] ?? "";
  await signIn(page, ben());
  await openDocumentAt(page, flow.project, id, flow.name);
  await expect(chipsShown(page)).toHaveCount(2);
  const text = page.locator('[data-part="document-page.text"]');
  await expect(text).toContainText(hidden);
  await expect(text.getByRole("link", { name: new RegExp(hidden, "u") })).toHaveCount(0);
  await good(page, "02-a-no-chip-for-the-hidden-issue");
  // The issue does not exist for Ben, so nothing on it leads back to the page.
  await page.goto(issueAddress(hidden));
  await expect(
    page.getByRole("heading", { level: 1, name: t("page.not-found.title") }),
  ).toBeVisible();
  await expect(documentsOfIssue(page)).toHaveCount(0);
  await good(page, "02-b-the-hidden-issue-is-not-there");
  // Ada, who sees it, finds the page under its *Documents*.
  await forget(page);
  await signIn(page, ada());
  await page.goto(issueAddress(hidden));
  await expect(
    documentsOfIssue(page).getByRole("link", { name: flow.name, exact: true }),
  ).toBeVisible();
}
