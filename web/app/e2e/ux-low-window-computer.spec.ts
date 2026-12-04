import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareManyWeb } from "./support/issues.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";
import { projectIssuesAddress } from "../src/shared/paths.ts";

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
