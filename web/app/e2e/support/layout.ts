import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { layoutForWidth, type LayoutMode } from "../../../packages/ui/src/layout.ts";
import { viewports } from "../../../tooling/viewports.ts";
import { letGoOn, takeUp } from "./hand-drag.ts";

export { nothing } from "./sequence.ts";

/** Which layout the window of this page has. */
export function layoutOf(page: Page): LayoutMode {
  return layoutForWidth(page.viewportSize()?.width ?? viewports.computer.width);
}

/** *Back* from an open issue: *Back to list* of the focus view, or *Back* of the top bar on a phone (UX §4.4, L1). */
export function issueBackOf(page: Page): Locator {
  return layoutOf(page) === "phone"
    ? page.getByRole("banner").getByRole("button", { name: t("shell.back"), exact: true })
    : page.getByRole("button", { name: t("focus.back"), exact: true });
}

/** *Back* of a page of one thing (a person, a group, a role): its link above the title, or *Back* of the top bar on a phone. */
export function pageBackOf(page: Page, label: string): Locator {
  return layoutOf(page) === "phone"
    ? page.getByRole("banner").getByRole("button", { name: t("shell.back"), exact: true })
    : page.getByRole("link", { name: label, exact: true });
}

/**
 * *More* of an open issue: the one in its header, or on a phone the one of the bar of actions under
 * the page, the only one a phone has (UX §4.4, L1); not the *More* of the main menu.
 */
export function issueMoreOf(page: Page): Locator {
  const more = { name: t("issues.more"), exact: true } as const;
  return layoutOf(page) === "phone"
    ? page.getByRole("toolbar", { name: t("issues.bar"), exact: true }).getByRole("button", more)
    : page.locator("article").getByRole("button", more).first();
}

/** What to do on a screen of each size: the test runs once per size and does what fits it. */
export type PerLayout = Readonly<Record<LayoutMode, (page: Page) => Promise<void>>>;

/** Does the step of the layout this page has. */
export function onThisLayout(page: Page, steps: PerLayout): Promise<void> {
  return steps[layoutOf(page)](page);
}

/**
 * The handle that a mouse or a finger drags a thing by. It is hidden from screen readers and left
 * out of the tab order (the buttons next to it do the same things), so it is found by its part and
 * not by its role.
 */
export function handleIn(scope: Locator | Page, label: string): Locator {
  return scope.locator(`[data-part="draggable.handle"][aria-label="${label}"]`);
}

/** The places where a dragged thing can be dropped. */
export function slotsIn(scope: Locator): Locator {
  return scope.locator('[data-part="drop-slot"]');
}

/** The elements stand in one column and are as wide as each other (the choices of a list on a phone). */
export async function expectOneColumn(elements: readonly Locator[]): Promise<void> {
  const boxes = await Promise.all(elements.map((element) => element.boundingBox()));
  const first = boxes[0];
  if (first === null || first === undefined) {
    throw new TypeError("The first element has no box.");
  }
  for (const box of boxes) {
    expect(Math.abs((box?.x ?? Number.NaN) - first.x)).toBeLessThanOrEqual(2);
    expect(Math.abs((box?.width ?? Number.NaN) - first.width)).toBeLessThanOrEqual(2);
  }
}

/** The place where one item of a list is changed: the panel beside the list on a computer, its own screen on a phone. */
export function itemArea(page: Page, name: string): Locator {
  return layoutOf(page) === "phone"
    ? page.getByRole("region", { name, exact: true })
    : page.getByRole("complementary", { name });
}

/** The row of an issue starts with its button *Details*, which Tab stops at first: it is passed with Tab. */
export async function passDetailsButton(page: Page, issue: string): Promise<void> {
  const details = page.getByRole("button", { name: t("time.sheet.details-of", { issue }) });
  await expect(details).toBeFocused();
  await page.keyboard.press("Tab");
}

/**
 * Scrolls the box so that `target` stands right under the folded head of its pane, where nothing covers it, as a person
 * scrolls to what they mean to drop something on; what is dragged to it from further down then stands in sight too.
 * Playwright moves the pointer to the middle of a target that is only on screen, also where the head of the pane is laid
 * over it, and a drop there lands on the head.
 */
export async function inSightUnderHead(target: Locator): Promise<void> {
  await target.evaluate((node) => {
    node.scrollIntoView({ block: "start" });
  });
}

/**
 * Drags `handle` onto `slot` with the moves of a hand, also when the two stand further apart than a window shows: the
 * handle is taken where it is in sight, the box is scrolled with it held until the slot stands in sight under the head,
 * and it is let go there, as a person drags.
 */
export async function carryOnto(page: Page, handle: Locator, slot: Locator): Promise<void> {
  await handle.scrollIntoViewIfNeeded();
  await takeUp(page, handle);
  await inSightUnderHead(slot);
  await letGoOn(page, slot);
}

/** The topics of My settings, in their order: the same on every size of screen. */
export function ownTopics(): string[] {
  return [
    t("nav.appearance"),
    t("nav.region"),
    t("nav.start-page"),
    t("shortcut.title"),
    t("nav.work-times"),
    t("nav.notification-settings"),
    t("nav.handle"),
    t("nav.assistant-settings"),
    t("nav.profile"),
    t("nav.security"),
    t("nav.sessions"),
    t("nav.access-keys"),
    t("nav.connect-ai-app"),
    t("nav.connected-apps"),
    t("nav.my-data"),
    t("nav.about"),
  ];
}

/** The topics of Organization settings, in their order, by heading: the ones that exist for an administrator. */
export function organizationTopics(): string[] {
  return [
    t("nav.people"),
    t("nav.groups"),
    t("nav.roles"),
    t("nav.sign-in-rules"),
    t("nav.field-permissions"),
    t("nav.people-visibility"),
    t("nav.check-access"),
    t("nav.themes"),
    t("nav.projects"),
    t("nav.issue-types"),
    t("nav.fields"),
    t("nav.relation-kinds"),
    t("nav.labels"),
    t("layouts.nav"),
    t("workflows.nav"),
    t("nav.working-hours"),
    t("nav.ready-made-pages"),
    t("nav.mail-server"),
    t("nav.ai-apps"),
    t("nav.ai"),
    t("nav.organization-agents"),
    t("nav.keep-rules"),
    t("nav.data-exports"),
    t("nav.organization-security"),
    t("nav.virus-check"),
    t("nav.file-storage"),
    t("nav.backups"),
    t("nav.status"),
  ];
}
