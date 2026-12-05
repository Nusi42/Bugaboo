import { benchLabels } from "./editor-bench/labels.ts";
import { themes } from "./support/checks.ts";
import { answerChips, openBench } from "./support/editor-bench.ts";
import { expect, test } from "./support/fixtures.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder, shotWholeAs } from "./support/screenshots.ts";
import { inOrder } from "./support/sequence.ts";

// The page editor in the four themes on a computer and a phone (DOC-01, UX §4.8): the toolbar, the
// text with every kind of node, chips that resolved and one that stays text, and a page the editor
// cannot hold. Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/page-editor";

/** A page with every node the editor holds. */
const PAGE = [
  "## Login flow",
  "People sign in with a **passkey** first. Known problem: WEB-142, also WEB-147 and PAY-12.",
  "- [x] Write the plan\n- [ ] Ask the support team",
  "1. Open the page\n2. Choose *Sign in*",
  "| Step | Owner |\n| --- | --- |\n| Review | Ana |",
  "> Passkeys first, as agreed.",
  "```\nnpm run build\n```",
].join("\n\n");

const CHIPS = {
  "WEB-142": { group: "in-progress", status: "In progress", title: "Login fails on Safari" },
  "WEB-147": { group: "not-started", status: "Not started", title: "Passkeys on phones" },
};

test("the page editor in the four themes", async ({ page }, info) => {
  const layout = layoutOf(page);
  await inOrder(
    themes.map((theme) => async () => {
      await openBench(page, info.parallelIndex, { text: PAGE, look: theme.id, chips: CHIPS });
      await answerChips(page);
      await expect(page.locator('[data-part="status-pill"]')).toHaveCount(2);
      await shotWholeAs(page, `page-editor-${layout}`, MILESTONE, theme.id);
    }),
  );
});

test("a page the editor cannot hold, in the four themes", async ({ page }, info) => {
  const layout = layoutOf(page);
  await inOrder(
    themes.map((theme) => async () => {
      await openBench(page, info.parallelIndex, {
        text: "A note with <b>HTML</b> in it.",
        look: theme.id,
      });
      await expect(page.getByText(benchLabels.unheld.raw_html)).toBeVisible();
      await shotWholeAs(page, `page-editor-unheld-${layout}`, MILESTONE, theme.id);
    }),
  );
});
