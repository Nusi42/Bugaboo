import { t } from "@bugaboo/messages";
import type { Locator } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareManyWeb } from "./support/issues.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";
import { issueAddress, projectIssuesAddress } from "../src/shared/paths.ts";

// A low window of a computer (UX §6.5, `bp-window-low`): a laptop of 1280 by 720 at 150 % gives the room over a list
// to its rows. The legend stands behind its button and the count and the time share one line.

test.use({ preparation: { run: (server) => prepareManyWeb(server, 30) } });

/** A screen of 1920 by 1080 at 150 %. */
const LAPTOP = { width: 1280, height: 720 } as const;

test("ux_wide a low window shows the legend behind its button and the lines over the list as one", async ({
  page,
}) => {
  await page.setViewportSize(LAPTOP);
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  await expect(page.locator("[data-part~='list-scroll'] [role=row]").nth(5)).toBeVisible();
  await expect(page.getByRole("button", { name: t("issues.legend-button") })).toBeVisible();
  await expect(page.locator("[data-part~='legend']")).toHaveCount(0);
  // *New issue* and *Legend* stand on the line of the heading, and the count at the end of the line of *Show as*.
  const heading = page.getByRole("heading", {
    level: 1,
    name: t("issues.page-title", { project: "Website" }),
  });
  await expectOnOneLine(heading, page.getByRole("button", { name: t("issues.new") }).first());
  await expectOnOneLine(heading, page.getByRole("button", { name: t("issues.legend-button") }));
  await expectOnOneLine(
    page.locator("[data-part~='list-options']"),
    page.locator("[data-part~='list-info']"),
  );
  // So the rows get the room: at least eight issues stand whole in the box of the list (six before).
  const whole = await wholeIssues(page.locator("[data-part~='list-scroll']"));
  expect(whole).toBeGreaterThanOrEqual(8);
});

/** How many issues stand whole in the box of a list (the head of the list and of a group are no issue). */
function wholeIssues(box: Locator): Promise<number> {
  return box.evaluate((node) => {
    const room = node.getBoundingClientRect();
    let count = 0;
    for (const row of node.querySelectorAll("[role=row]")) {
      const line = row.getBoundingClientRect();
      const whole = line.top >= room.top && line.bottom <= room.bottom;
      count += whole && /WEB-\d+/u.test(row.textContent) ? 1 : 0;
    }
    return count;
  });
}

/** Whether two things share a line: their heights overlap (two lines never do, with the room between them). */
async function expectOnOneLine(first: Locator, second: Locator): Promise<void> {
  const [one, two] = await Promise.all([first.boundingBox(), second.boundingBox()]);
  const top = Math.max(one?.y ?? 0, two?.y ?? 0);
  const bottom = Math.min((one?.y ?? 0) + (one?.height ?? 0), (two?.y ?? 0) + (two?.height ?? 0));
  expect(one).not.toBeNull();
  expect(two).not.toBeNull();
  expect(bottom - top).toBeGreaterThan(0);
}

test("ux_wide a folded head opens again by its button, with the pointer and the keys", async ({
  page,
}) => {
  await page.setViewportSize(LAPTOP);
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  const rows = page.locator("[data-part~='list-scroll']");
  await expect(rows.locator("[role=row]").nth(5)).toBeVisible();
  const tools = page.getByRole("button", { name: t("common.show-tools") });
  // A head never starts folded: no button before the list scrolls.
  await expect(tools).toHaveCount(0);
  await rows.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  await expect(tools).toBeVisible();
  await expect(tools).toHaveAttribute("aria-expanded", "false");
  // Pressed, the head opens; the sidebar and the bar of the app stay where they are.
  const opening = await movementWhile(
    page,
    [partLandmark("sidebar", "sidebar"), partLandmark("top bar", "top-bar")],
    async () => {
      await tools.click();
      await expect(tools).toHaveAttribute("aria-expanded", "true");
    },
  );
  expectStill(opening);
  await expect(page.getByRole("button", { name: t("issues.new") }).first()).toBeInViewport();
  // With the keys: Enter folds it, Space opens it, and the focus stays on the button.
  await tools.focus();
  await page.keyboard.press("Enter");
  await expect(tools).toHaveAttribute("aria-expanded", "false");
  await expect(tools).toBeFocused();
  await page.keyboard.press("Space");
  await expect(tools).toHaveAttribute("aria-expanded", "true");
  await expect(tools).toBeFocused();
});

/** The controls of the page that stand under the button, whether the head is folded or opened: there must be none. */
function controlsUnder(button: Locator): Promise<readonly string[]> {
  return button.evaluate((node) => {
    const box = node.getBoundingClientRect();
    const found = new Set<string>();
    for (const x of [box.left + 2, box.left + box.width / 2, box.right - 2]) {
      for (const y of [box.top + 2, box.top + box.height / 2, box.bottom - 2]) {
        for (const under of document.elementsFromPoint(x, y)) {
          const control = under.closest("button, a, input, select, textarea, [role=button]");
          if (control !== null && control !== node && !node.contains(control)) {
            found.add(control.textContent ?? control.tagName);
          }
        }
      }
    }
    return [...found];
  });
}

for (const [where, address, box, window] of [
  ["a list", projectIssuesAddress("WEB"), "list-scroll", LAPTOP],
  ["an issue", issueAddress("WEB-1"), "issue-main", { width: 1280, height: 420 }],
] as const) {
  test(`ux_wide the button of a folded head covers no control of ${where}, folded or opened`, async ({
    page,
  }) => {
    await page.setViewportSize(window);
    await signIn(page, ada);
    await page.goto(address);
    const scroller = page.locator(`[data-part~='${box}']`).first();
    await expect(scroller).toBeVisible();
    await scroller.evaluate((node) => {
      node.scrollTop = node.scrollHeight;
    });
    const tools = page.getByRole("button", { name: t("common.show-tools") });
    await expect(tools).toBeVisible();
    expect(await controlsUnder(tools)).toEqual([]);
    await tools.click();
    await expect(tools).toHaveAttribute("aria-expanded", "true");
    expect(await controlsUnder(tools)).toEqual([]);
  });
}

test("ux_wide a head that opens by scrolling to the top keeps the focus of its button in the head", async ({
  page,
}) => {
  await page.setViewportSize(LAPTOP);
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  const rows = page.locator("[data-part~='list-scroll']");
  await expect(rows.locator("[role=row]").nth(5)).toBeVisible();
  await rows.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  const tools = page.getByRole("button", { name: t("common.show-tools") });
  await tools.focus();
  await rows.evaluate((node) => {
    node.scrollTop = 0;
  });
  await expect(tools).toHaveCount(0);
  // Not on the page as a whole: on a control of the head of the list.
  await expect(page.locator("[data-part~='pane-head'] :focus")).toHaveCount(1);
});
