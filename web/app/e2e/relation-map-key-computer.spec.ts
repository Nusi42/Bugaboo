import { t } from "@bugaboo/messages";

import { issueAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { mapped, prepareRelationMap } from "./support/relation-map.ts";

// The key `m` on an open issue (UX §8, UX-05): the relation map of the issue, as *Show relation map*
// under *Related issues* opens it.

test.use({ preparation: { run: prepareRelationMap } });

test("ux_05_m_on_an_issue_opens_its_relation_map", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(issueAddress(mapped.start));
  // The visible link that does the same (principle 9) stands once the block is drawn.
  await expect(page.getByRole("link", { name: t("relation-map.show"), exact: true })).toBeVisible();
  await page.keyboard.press("m");
  await expect(
    page.getByRole("heading", { name: t("relation-map.title", { key: mapped.start }), level: 1 }),
  ).toBeVisible();
});
