import { signInThroughApi } from "./support/accounts.ts";
import { boardOn, cardOf } from "./support/board.ts";
import { saveTheBoard } from "./support/demo-m10-cards.ts";
import { lea, withoutATimer } from "./support/demo-m10-common.ts";
import { expect, test } from "./support/fixtures.ts";
import { mediaFolder, samplePage, shootPicture } from "./support/readme-media.ts";
import { showReadmeTheme } from "./support/readme-organization.ts";

// The picture of the board on the front page (README.md): the board of *Website* of the sample
// organization (columns by status, a row for each person, a card limit on *In progress*), in the
// theme of the other pictures. Quillmoor Cycle Works has no board, so this picture is made on the
// sample, by Lea, a Team member of *Website*. `npm run readme-media` runs this file with
// `readme-media.spec.ts`.

test.skip(mediaFolder === undefined, "Set BB_README_MEDIA_DIR to make the pictures.");
test.use({ sample: true });

test("a picture of the board: cards in columns by status, a row for each person", async ({
  browser,
  server,
}) => {
  const person = lea();
  await withoutATimer(server, person);
  const session = await signInThroughApi(server, person);
  await showReadmeTheme(session);
  await session.dispose();
  const { address, plain } = await saveTheBoard(server, person);
  const page = await samplePage(browser, server, person);
  await page.goto(address);
  await expect(boardOn(page)).toBeVisible();
  await expect(cardOf(page, plain)).toBeVisible();
  await page.waitForLoadState("networkidle");
  await shootPicture(page, "board");
});
