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
  // The count of the list and the time of its project stand on one line.
  const tops = await page.evaluate(() => {
    const found = new Set<number>();
    for (const line of document.querySelectorAll("[data-part~='list-info'] > *")) {
      found.add(Math.round(line.getBoundingClientRect().top));
    }
    return found.size;
  });
  expect(tops).toBe(1);
});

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
