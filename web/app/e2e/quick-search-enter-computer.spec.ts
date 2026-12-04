import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { ask, list, prepareScene } from "./support/quick-search.ts";

// The result of Quick search that has the focus shows the key that opens it (UX §6.2), on a
// computer; a phone shows no key.

test.use({ preparation: { run: prepareScene } });

test("cfg_08 keyboard focus shows Enter on the focused result only", async ({ page }) => {
  await signIn(page, ada);
  await ask(page, "login");
  const focused = list(page).locator("[data-focused='true']");
  await expect(focused).toBeVisible();
  await expect(focused.locator("[data-part='quick-search.enter']")).toBeVisible();
  await expect(
    list(page)
      .locator(":not([data-focused='true']) > * > [data-part='quick-search.enter']")
      .first(),
  ).toBeHidden();
});
