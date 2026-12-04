import { t } from "@bugaboo/messages";
import type { Locator } from "@playwright/test";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { onThisLayout } from "./support/layout.ts";

// *Organization settings › People* (SEC-02, UX §5.1): on a computer a table, a column each for the name, the e-mail
// address, the groups and the roles under the heads of the columns; a phone and a tablet keep the card of each person.

test.use({ preparation: { run: prepareWeb } });

/** Where a text starts and ends across, and where its top is. */
function leftAndTop(
  found: Locator,
): Promise<{ readonly left: number; readonly right: number; readonly top: number }> {
  return found.evaluate((node) => {
    const box = node.getBoundingClientRect();
    return { left: box.left, right: box.right, top: box.top };
  });
}

test("ux_wide the people are a table on a computer and cards on a phone", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.people);
  const row = page.getByRole("option", { name: new RegExp(ada.name, "u") });
  await expect(row).toBeVisible();
  const head = page
    .locator("[data-part~='people-head']")
    .getByText(t("people.column-email"), { exact: true });
  const nothing = async (): Promise<void> => {
    await expect(head).toHaveCount(0);
  };
  await onThisLayout(page, {
    phone: nothing,
    tablet: nothing,
    computer: async () => {
      await expect(head).toBeVisible();
      // The name and the e-mail address stand side by side in their columns, on one line.
      const [name, email] = await Promise.all([
        leftAndTop(row.getByText(ada.name, { exact: true })),
        leftAndTop(row.getByText(ada.email, { exact: true })),
      ]);
      expect(email.left).toBeGreaterThan(name.right);
      expect(Math.abs(email.top - name.top)).toBeLessThan(8);
    },
  });
});
