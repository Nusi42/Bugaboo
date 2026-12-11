import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expectDividerSeenInEveryTheme } from "./support/divider.ts";
import { chooseInRow, documents, openById, openDocumentsOfWeb } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { holdRestrictionSave } from "./support/held-requests.ts";
import { setBox } from "./support/list-keys.ts";
import {
  freshFolder,
  GROUP,
  groupsOf,
  OTHER_GROUP,
  prepareRestricted,
  restrictBehindTheScreen,
} from "./support/restricted-scene.ts";

// The window of *Restricted* (DOC-03, M11-Q1, UX §4.8): it starts from what the server says now, lists only the groups the
// folder above allows, keeps from AI only a restricted folder, and sends its save once.

test.use({ preparation: { run: prepareRestricted } });

test("doc_03 only a restricted folder is kept from AI: the choice waits for a group and is set apart", async ({
  page,
}) => {
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await chooseInRow(page, documents.howTos, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", {
    name: t("documents.restricted.title", { name: documents.howTos }),
  });
  const group = window.getByRole("checkbox", { name: GROUP });
  const kept = window.getByRole("checkbox", { name: t("documents.restricted.kept-from-ai") });
  const apart = window.locator('[data-part="documents.option"]').filter({
    has: page.getByRole("checkbox", { name: t("documents.restricted.kept-from-ai") }),
  });
  await expect(kept).toBeDisabled();
  await expect(window.getByText(t("documents.restricted.kept-needs-group"))).toBeVisible();
  await setBox(group, true);
  await expect(kept).toBeEnabled();
  await expect(window.getByText(t("documents.restricted.kept-needs-group"))).toHaveCount(0);
  // The line that sets the choice apart is seen in all four themes, not only in the light ones.
  await expectDividerSeenInEveryTheme(page, apart);
});

test("doc_03 the window starts from what the server says now, not from what the screen held", async ({
  page,
  server,
  hasTouch,
}) => {
  test.skip(hasTouch, "A phone shows the title of the page only, without the list of its folder.");
  const name = "Read before restricting";
  const id = await freshFolder(server, name);
  await signIn(page, ada);
  await openById(page, id, name);
  // The folder is open and read: it is not restricted. Somebody else restricts it meanwhile.
  await expect(page.getByRole("heading", { level: 1, name })).toBeVisible();
  await restrictBehindTheScreen(server, id);
  await chooseInRow(page, name, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", { name: t("documents.restricted.title", { name }) });
  // The window shows the group that was set, so a save that changes nothing else does not undo it.
  await expect(window.getByRole("checkbox", { name: GROUP })).toBeChecked();
  await window.getByRole("button", { name: t("common.save"), exact: true }).click();
  await expect(window).toBeHidden();
  expect(await groupsOf(server, id)).toEqual([GROUP]);
});

test("doc_03 a folder inside a restricted folder lists only the groups of the folder above", async ({
  page,
  server,
  hasTouch,
}) => {
  test.skip(hasTouch, "A phone shows the title of the page only, without the list of its folder.");
  const outer = await freshFolder(server, "Outer");
  const inner = await freshFolder(server, "Inner", outer);
  await restrictBehindTheScreen(server, outer);
  await signIn(page, ada);
  await openById(page, inner, "Inner");
  await chooseInRow(page, "Inner", t("documents.restricted.menu"));
  const window = page.getByRole("dialog", {
    name: t("documents.restricted.title", { name: "Inner" }),
  });
  await expect(window.getByRole("checkbox", { name: GROUP })).toBeVisible();
  await expect(window.getByRole("checkbox", { name: OTHER_GROUP })).toHaveCount(0);
});

test("doc_03 Save of Restricted waits while it is sent and is sent once", async ({
  page,
  server,
}) => {
  const name = "Saved once";
  await freshFolder(server, name);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  const held = await holdRestrictionSave(page);
  await chooseInRow(page, name, t("documents.restricted.menu"));
  const window = page.getByRole("dialog", { name: t("documents.restricted.title", { name }) });
  await setBox(window.getByRole("checkbox", { name: GROUP }), true);
  const save = window.getByRole("button", { name: t("common.save"), exact: true });
  await save.click();
  await expect(save).toHaveAttribute("data-state", "busy");
  await save.click({ force: true });
  held.release();
  await expect(window).toBeHidden();
  expect(held.count()).toBe(1);
});
