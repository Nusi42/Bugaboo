import { t } from "@bugaboo/messages";
import { type Browser, expect, type Page } from "@playwright/test";

import { signInThroughApi } from "./accounts.ts";
import { letGo, pressSave, readDocument, saveUnder, takeLock } from "./crowd-documents.ts";
import { saveAfterTakeOver } from "./crowd-pages.ts";
import {
  ada,
  ben,
  documentOf,
  good,
  lea,
  openDocumentAt,
  plan,
  type Instance,
  views,
} from "./demo-m11-common.ts";
import { NEW_PAGE } from "./demo-m11-pages.ts";
import { editButton, pageTextBox } from "./documents.ts";
import { HEARTBEAT_WAIT_MS } from "./files.ts";
import { anotherBrowser, signIn } from "./flows.ts";

// Step 3 of the exit demo of M11 (`m11-exit-demo.spec.ts`), Ben's and Lea's on the page of step 1:
// Ben types, Lea sees that he is editing, asks him to finish and saves after him; and a save of hers
// on a version that changed under her gets *Compare and save*.

/** Types at the end of the text of the open page. */
async function typeAtTheEnd(page: Page, name: string, text: string): Promise<void> {
  await pageTextBox(page, name).click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(text);
}

/** Ben, in a browser of his own, opens the page and starts typing. */
async function benStartsTyping(browser: Browser, server: Instance, id: string): Promise<Page> {
  const his = await anotherBrowser(browser, server);
  await signIn(his, ben());
  await openDocumentAt(his, views.project, id, NEW_PAGE);
  await editButton(his).click();
  await typeAtTheEnd(his, NEW_PAGE, " Ben adds the steps.");
  return his;
}

/** Ada edits anyway and saves a text of her own: Lea's page is now on an older version. */
async function adaChangesItUnderLea(server: Instance, id: string): Promise<void> {
  const admin = await signInThroughApi(server, ada());
  const { version, target, text } = await readDocument(admin, id);
  const token = (await takeLock(admin, target, true)) ?? "";
  expect(await saveUnder(admin, id, { version, token }, `${text ?? ""}\nAda's line.\n`)).toEqual({
    kept: version + 1,
  });
  await letGo(admin, target, token);
  await admin.dispose();
}

/** Step 3: Ben and Lea edit one page, one after the other, and a stale save of hers is compared. */
export async function benAndLeaEditOnePage(
  page: Page,
  browser: Browser,
  server: Instance,
): Promise<void> {
  const id = await documentOf(server, views.project, plan.page.folder, NEW_PAGE);
  const his = await benStartsTyping(browser, server, id);
  await signIn(page, lea());
  await openDocumentAt(page, views.project, id, NEW_PAGE);
  await editButton(page).click();
  const ask = page.getByRole("button", {
    name: t("editing.ask-to-finish", { name: ben().name }),
    exact: true,
  });
  await expect(ask).toBeVisible();
  await good(page, "03-a-ben-is-editing");
  await ask.click();
  // Ben's page sends a heartbeat every 15 seconds and shows the note that comes back.
  const asked = his.getByRole("status").filter({
    hasText: t("issues.asked-to-finish", { name: lea().name }),
  });
  await expect(asked).toBeVisible({ timeout: HEARTBEAT_WAIT_MS });
  // He saves from the note that asks him.
  await asked.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(pageTextBox(his, NEW_PAGE)).toBeHidden();
  await his.context().close();
  // Lea saves after him, on his version.
  await openDocumentAt(page, views.project, id, NEW_PAGE);
  await expect(page.getByText("Ben adds the steps.")).toBeVisible();
  await editButton(page).click();
  await typeAtTheEnd(page, NEW_PAGE, " Lea checks the steps.");
  await pressSave(page, NEW_PAGE, "Checked");
  await expect(pageTextBox(page, NEW_PAGE)).toBeHidden();
  // Ada changes the page while Lea edits again: Lea's save is refused and she compares.
  await editButton(page).click();
  await typeAtTheEnd(page, NEW_PAGE, " Lea's last word.");
  await adaChangesItUnderLea(server, id);
  await saveAfterTakeOver(page, () => pressSave(page, NEW_PAGE, "The last word"));
  await page.getByRole("button", { name: t("issues.compare-and-save"), exact: true }).click();
  await expect(page.getByText(t("issues.compare-intro"))).toBeVisible();
  await good(page, "03-b-compare-and-save");
  await page.getByRole("button", { name: t("issues.compare-save-mine"), exact: true }).click();
  await expect(page.getByText("Lea's last word.")).toBeVisible();
}
