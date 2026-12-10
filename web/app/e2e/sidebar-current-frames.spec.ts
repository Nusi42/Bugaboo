import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { addresses, handbook, prepareReach } from "./support/documents-reach-scene.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";
import { expectOneMarkedInEveryFrame, startCountingMarked } from "./support/marked-frames.ts";
import {
  pinned,
  pinProjectPage,
  pinProjects,
  pinsShownAt,
  putPagePinLast,
} from "./support/pins-many.ts";

// The sidebar marks one item in every frame, never two and never none, on first load and while the window folds and
// unfolds the pin of the open page (UX §4.3, §6.4; CFG-05).

test.use({ preparation: { run: prepareReach } });

test("cfg_05 every frame marks one item when the page loads with its pin", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await pinProjectPage(page, server, addresses.handbook);
  await page.setViewportSize({ width: 1280, height: 1000 });
  await startCountingMarked(page);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name));
  await expect(pinned(page).getByRole("link", { name: "Handbook" })).toBeVisible();
  await page.waitForTimeout(500);
  await expectOneMarkedInEveryFrame(page);
});

test("cfg_05 every frame marks one item while the window folds and unfolds the pin of the open page", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await pinProjects(page, 20, "FOLD", server);
  await pinProjectPage(page, server, addresses.handbook);
  await putPagePinLast(page, server, addresses.handbook);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await startCountingMarked(page);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name));
  const high = await pinsShownAt(page, 1400);
  const low = await pinsShownAt(page, 600);
  const again = await pinsShownAt(page, 1400);
  // The pin of the open page is the last: it is drawn in the tall window, folded away in the low one, and drawn again.
  expect([low < high, again]).toEqual([true, high]);
  await expectOneMarkedInEveryFrame(page);
});
