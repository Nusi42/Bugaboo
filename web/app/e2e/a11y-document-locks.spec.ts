import { t } from "@bugaboo/messages";

import { ada, bob } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { lockedFileAddress, prepareLocks } from "./support/document-files-scene.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The accessibility suite for the badge of a lock on a file (TEST-A11Y, DOC-07, UX §4.8): who holds it, and *Ask … to
// finish* reached and used with the keys alone, in the four themes, on a computer and on a phone (the file is run for
// both).

test.use({ preparation: { run: prepareLocks } });

test("a11y the badge of a lock by keys", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(lockedFileAddress());
  const badge = page.getByRole("region", { name: t("documents.lock.name") });
  await expect(badge).toBeVisible();
  await expectGoodInEveryLook(page);
  const ask = badge.getByRole("button", {
    name: t("documents.lock.ask", { name: bob.name }),
  });
  await ask.focus();
  await page.keyboard.press("Enter");
  // The answer is in the badge, a live part, so a screen reader says it.
  await expect(badge.getByText(t("documents.lock.asked", { name: bob.name }))).toBeVisible();
  await expectGoodInEveryLook(page);
});
