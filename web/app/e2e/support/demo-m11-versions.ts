import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { signInThroughApi } from "./accounts.ts";
import { documentOf, good, lea, openDocumentAt, plan, type Instance } from "./demo-m11-common.ts";
import { showInfo } from "./documents.ts";
import { signIn } from "./flows.ts";
import { setBox } from "./list-keys.ts";
import { readDocument, versionsOf } from "./page-edits.ts";

// Step 4 of the exit demo of M11 (`m11-exit-demo.spec.ts`): Lea compares versions 5 and 7 of *Login
// flow*, and *Restore* makes version 8 from version 5.

/** The two versions Lea compares, and the one she restores. */
const OLDER = 5;
const NEWER = 7;

/** Step 4: Lea compares versions 5 and 7 of *Login flow*, and restores version 5 as version 8. */
export async function leaComparesTwoVersionsAndRestoresOne(
  page: Page,
  server: Instance,
): Promise<void> {
  const flow = plan.page;
  const id = await documentOf(server, flow.project, flow.folder, flow.name);
  const session = await signInThroughApi(server, lea());
  expect(await versionsOf(session, id)).toHaveLength(flow.lines.length);
  await signIn(page, lea());
  await openDocumentAt(page, flow.project, id, flow.name);
  await showInfo(page);
  const list = page.getByRole("list", { name: t("documents.versions.title") });
  const pick = (number: number) =>
    list.getByRole("checkbox", { name: t("documents.versions.pick", { number }) });
  await setBox(pick(OLDER), true);
  await setBox(pick(NEWER), true);
  await good(page, "04-a-two-versions-picked");
  await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
  const window = page.getByRole("dialog", {
    name: t("documents.compare.title", { older: OLDER, newer: NEWER }),
  });
  const changed = window.locator("mark");
  await expect(changed).not.toHaveCount(0);
  // On a phone the words that changed stand below the fold of the window: the picture shows them.
  await changed.first().scrollIntoViewIfNeeded();
  await good(page, "04-b-the-words-that-changed");
  await window
    .getByRole("button", { name: t("documents.versions.restore-named", { number: OLDER }) })
    .click();
  await expect(window).toBeHidden();
  await expect(list.getByRole("listitem").first()).toContainText(
    t("documents.restored-from", { number: OLDER }),
  );
  await good(page, "04-c-restored-as-a-new-version");
  // Nothing is lost: the eight versions are there, and the newest holds the text of version 5.
  const versions = await versionsOf(session, id);
  expect(versions).toHaveLength(flow.lines.length + 1);
  const { text } = await readDocument(session, id);
  for (const line of flow.lines.slice(1, OLDER)) {
    expect(text).toContain(line);
  }
  for (const line of flow.lines.slice(OLDER)) {
    expect(text).not.toContain(line);
  }
  await session.dispose();
}
