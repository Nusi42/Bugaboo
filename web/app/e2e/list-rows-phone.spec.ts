import { expectNoOverlap } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { partIn } from "./support/parts.ts";
import { cutWords, linesOfEach } from "./support/phone-list.ts";
import { sampleAdministrator } from "./support/sample.ts";
import { inOrder } from "./support/sequence.ts";
import { boxOf } from "./support/geometry.ts";
import { paths, projectIssuesAddress } from "../src/shared/paths.ts";

// M5 exit, package O: a row of a list on a phone that has only its name (an issue type with its icon before the name, a
// kind of relation) is one line, and the line is in the middle of the row.

test.use({ sample: true });

/** Where on the screen of the phone the finger scrolls the rows, and how far it goes each time. */
const SCROLL_AT = { x: 180, y: 500 } as const;
const SCROLL_STEP = 150;

test("ux_5 a row with only its name is one line in the middle of the row", async ({ page }) => {
  await signIn(page, sampleAdministrator());
  await inOrder(
    [paths.issueTypes, paths.relationKinds].map((address) => async () => {
      await page.goto(address);
      const row = await boxOf(partIn(page, "list-editor.open").first());
      const name = await boxOf(partIn(page, "list-editor.name").first());
      const middle = Math.abs(name.y + name.height / 2 - (row.y + row.height / 2));
      expect(
        middle,
        `${address}: the name is level with the middle of its row`,
      ).toBeLessThanOrEqual(2);
    }),
  );
});

test("ux_4_2 the people of a row on a phone are written out on more lines, never cut with dots (M5 exit F-A3)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await signIn(page, sampleAdministrator());
  // The rows of a project have the box to tick, so the least room; Freya Rossi shares some issues with a second person.
  await page.goto(
    `${projectIssuesAddress("SHOP")}?s=${encodeURIComponent('assigned to is "Freya Rossi"')}`,
  );
  const rows = page.locator("[data-part='list-row'][data-variant~='phone']");
  await expect(rows.first()).toBeVisible();
  const people = rows.locator("[data-part='list-row.cell'][data-variant~='person']");
  // The rows are drawn as they come into view: a person scrolls down to the row of two people, which is not among the first.
  const pair = people.filter({ hasText: /\sand\s/u });
  await page.mouse.move(SCROLL_AT.x, SCROLL_AT.y);
  await expect
    .poll(async () => {
      await page.mouse.wheel(0, SCROLL_STEP);
      return pair.count();
    })
    .toBeGreaterThan(0);
  // Every line of people that is drawn shows all of its words, and the rows still stand one under the other.
  await expect(pair.first()).toBeVisible();
  const cut = await cutWords(people);
  expect(cut).toEqual([]);
  await expectNoOverlap(page);
  // A line breaks only between two names, never inside one ("Freya / Rossi"): each name is one piece on one line.
  const two = people.filter({ hasText: /\sand\s/u }).first();
  const names = partIn(two, "unbroken-word");
  await expect(names).toHaveCount(2);
  expect(await linesOfEach(names)).toEqual([1, 1]);
  // The date stands on the line of the last name.
  const [last, date] = await Promise.all([
    boxOf(names.last()),
    boxOf(partIn(two.locator(".."), "list-row.cell", "changed")),
  ]);
  expect(Math.abs(last.y + last.height - (date.y + date.height))).toBeLessThanOrEqual(3);
});
