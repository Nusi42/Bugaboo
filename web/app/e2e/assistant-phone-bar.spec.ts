import { paths } from "../src/shared/paths.ts";
import { ada, createAdmin } from "./support/accounts.ts";
import { assistantButton, assistantPanel, setUpAssistant } from "./support/assistant.ts";
import { startFakeModel } from "./support/fake-model.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { boxOf, wordsSplitOverLines } from "./support/geometry.ts";
import { layoutOf } from "./support/layout.ts";
import { partIn } from "./support/parts.ts";

// *Assistant* in the top bar of a phone (UX §3.4, M9-F143): only its symbol, so the title beside it has the room for
// its words. It keeps its name for screen readers and a target a finger can take.

test.use({
  preparation: {
    run: async (server) => {
      await (await createAdmin(server)).dispose();
    },
  },
});

/** The least size of a target for a finger (UX-02), in pixels. */
const FINGER = 44;

test("ux_3_4 on a phone Assistant in the top bar is its symbol only and the title keeps its words whole", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) !== "phone", "only a phone has the title beside Assistant");
  const model = await startFakeModel();
  await setUpAssistant(server, model);
  await signIn(page, ada);
  await page.goto(paths.notifications);
  const button = assistantButton(page);
  await expect(button).toBeVisible();
  // The symbol only: no words drawn, the name for screen readers kept.
  await expect(button).toHaveText("");
  const target = await boxOf(button);
  expect(target.width).toBeGreaterThanOrEqual(FINGER);
  expect(target.height).toBeGreaterThanOrEqual(FINGER);
  // No word of the title is split over two lines: each stands on one.
  const title = partIn(page, "top-bar.title");
  await expect(title).toBeVisible();
  expect(await wordsSplitOverLines(title)).toStrictEqual([]);
  await button.click();
  await expect(assistantPanel(page)).toBeVisible();
  await model.close();
});
