import { t } from "@bugaboo/messages";
import { type Locator, type Page } from "@playwright/test";

import { openAppearance } from "./support/appearance.ts";
import { expect, test } from "./support/fixtures.ts";
import { layoutOf } from "./support/layout.ts";
import { openList, prepareLook } from "./support/list-look.ts";
import { openBar, openSearch, showAsChoice, showAsGroup } from "./support/search-bar.ts";
import { partIn } from "./support/parts.ts";
import { inOrder } from "./support/sequence.ts";
import { focusByKeyboard, inEveryLook, resolved } from "./support/styles.ts";

// M5 exit, package T (S11, L21, A6, S10): the controls above a list are one family. One height (the
// control height of the theme: 36 with a mouse), one text size, one baseline, and the label of every
// control is the one muted label color. The unselected choice of *Spacing* (My settings ›
// Appearance) has the edge of a control, not the faint divider (nearly invisible in Daylight and
// Paper). Group by and Customize above a list are quiet words in that family (UX §4.2): no box,
// the color of a link, the name of Group by beside its choice.

test.use({ preparation: { run: prepareLook } });

interface Measured {
  readonly left: number;
  readonly middle: number;
  readonly height: number;
  readonly bottom: number;
  readonly fontSize: string;
}

/** What the browser draws for a control: where it starts, how high, where its middle and bottom are, and the size of its text. */
function measure(control: Locator): Promise<Measured> {
  return control.evaluate((node) => {
    const box = node.getBoundingClientRect();
    return {
      left: box.left,
      middle: box.top + box.height / 2,
      height: box.height,
      bottom: box.bottom,
      fontSize: getComputedStyle(node).fontSize,
    };
  });
}

/** The select *Group by* of the options row above a list, by its name. */
function selectsOf(options: Locator): readonly (readonly [string, Locator])[] {
  return [[t("issues.group-by"), options.getByLabel(t("issues.group-by"), { exact: true })]];
}

/** The group of buttons *Show as* above a list on a computer (UX §4.3). */
function showAsOf(page: Page): Locator {
  return showAsGroup(page);
}

/** The name of *Show as*: a label of its select in the sheet of a phone, and the name of its group on a computer. */
function showAsNameOf(page: Page, options: Locator): Locator {
  return layoutOf(page) === "phone"
    ? partIn(options, "field.label").filter({ hasText: t("timeline.show-as") })
    : partIn(showAsOf(page), "choice-group.legend");
}

/** The five choices of *Show as*, as the buttons a person sees, each with its icon. */
function showAsChoices(page: Page): Locator {
  return partIn(showAsOf(page), "choice-group.label");
}

/** The controls of the options row and of the search bar that a person presses or picks from, by name. */
function controlsOf(page: Page): readonly (readonly [string, Locator])[] {
  const options = partIn(page, "list-options");
  return [
    ...selectsOf(options),
    ...[0, 1, 2, 3, 4].map(
      (at) => [`Show as, choice ${String(at + 1)}`, showAsChoices(page).nth(at)] as const,
    ),
    ["Customize", options.getByRole("button")],
    ["filter", partIn(page, "search-filter").first()],
    ["Add filter", partIn(page, "search-filters.action").getByRole("button").first()],
  ];
}

test("ux_7_3 the selects and the buttons of a list are as high as a control and as big in text", async ({
  page,
}) => {
  test.skip(layoutOf(page) === "phone", "a phone's controls are the subject of the phone list");
  await openSearch(page, "priority is high");
  const height = Number((await resolved(page, "height", "var(--size-control)")).replace("px", ""));
  const text = await resolved(page, "font-size", "var(--fs-ui)");
  expect(height).toBe(36);
  await inOrder(
    controlsOf(page).map(([name, control]) => async () => {
      const seen = await measure(control);
      expect(seen.height, `${name} is one control high`).toBeCloseTo(height, 0);
      expect(seen.fontSize, `${name} has the text size of a control`).toBe(text);
    }),
  );
});

test("ux_7_3 the select and Customize stand level, bottoms on one line", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "Customize is for a computer");
  await openList(page);
  const options = partIn(page, "list-options");
  const customize = await measure(options.getByRole("button"));
  await inOrder(
    [...selectsOf(options), [t("timeline.show-as"), showAsOf(page)] as const].map(
      ([name, control]) =>
        async () => {
          const select = await measure(control);
          expect(customize.bottom, name).toBeCloseTo(select.bottom, 0);
        },
    ),
  );
});

test("ux_4_2 Group by and Customize are quiet words with no box, the name beside the choice, in every theme", async ({
  page,
}) => {
  test.skip(layoutOf(page) === "phone", "a phone has Group by in the sheet of the filters");
  await openList(page);
  const options = partIn(page, "list-options");
  const selects = selectsOf(options);
  const customize = options.getByRole("button", {
    name: t("issues.customize"),
    exact: true,
  });
  // Each name stands before its choice on the same line, not above it.
  await inOrder(
    selects.map(([word, select]) => async () => {
      const label = partIn(options, "field.label").filter({ hasText: word });
      const [name, choice] = await Promise.all([measure(label), measure(select)]);
      expect(name.left, word).toBeLessThan(choice.left);
      expect(Math.abs(name.middle - choice.middle), word).toBeLessThanOrEqual(2);
    }),
  );
  // *Show as* is a row of buttons with an icon each, its name before the first of them on the same line.
  const showAs = showAsOf(page);
  const [showAsName, firstChoice] = await Promise.all([
    measure(partIn(showAs, "choice-group.legend")),
    measure(showAsChoices(page).first()),
  ]);
  expect(showAsName.left, t("timeline.show-as")).toBeLessThan(firstChoice.left);
  expect(
    Math.abs(showAsName.middle - firstChoice.middle),
    t("timeline.show-as"),
  ).toBeLessThanOrEqual(2);
  await expect(showAsChoices(page).locator("svg")).toHaveCount(5);
  // Customize has its icon before its word.
  await expect(partIn(customize, "icon")).toHaveCount(1);
  await inEveryLook(page, async (look) => {
    const link = await resolved(page, "color", "var(--accent-fg)");
    const none = await resolved(page, "background-color", "transparent");
    await inOrder(
      [...selects.map(([, select]) => select), customize].map((control) => async () => {
        await expect(control, look).toHaveCSS("color", link);
        await expect(control, look).toHaveCSS("background-color", none);
        await expect(control, look).toHaveCSS("border-top-color", none);
      }),
    );
  });
});

test("ux_4_2 the keyboard focus on Group by and Customize shows the ring", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "a phone has no keyboard");
  await openList(page);
  const options = partIn(page, "list-options");
  // The ring of *Show as* stands on the button of the chosen choice, which holds the focus of the group.
  const chosen = showAsOf(page).getByRole("radio", { checked: true });
  await focusByKeyboard(page, chosen);
  await expect(chosen).toBeFocused();
  await expect(
    showAsChoice(page, t("timeline.show-as-list")).locator("xpath=following-sibling::*[1]"),
  ).not.toHaveCSS("outline-style", "none");
  await inOrder(
    [...selectsOf(options).map(([, select]) => select), options.getByRole("button")].map(
      (control) => async () => {
        await focusByKeyboard(page, control);
        await expect(control).toBeFocused();
        await expect(control).not.toHaveCSS("outline-style", "none");
      },
    ),
  );
});

test("ux_7_3 every label above a control is the one muted color and size, in every theme", async ({
  page,
}) => {
  await openList(page);
  // On a phone Group by is in the sheet of the filters (M5 exit D2).
  await openBar(page);
  const options = partIn(page, "list-options");
  const labels = [
    ...selectsOf(options).map(([word]) => partIn(options, "field.label").filter({ hasText: word })),
    showAsNameOf(page, options),
  ];
  await inEveryLook(page, async (look) => {
    const muted = await resolved(page, "color", "var(--fg-muted)");
    // UX §7.3: field names and control labels are 13.
    const size = await resolved(page, "font-size", "var(--fs-sm)");
    await inOrder(
      labels.map((label) => async () => {
        await expect(label, look).toHaveCSS("color", muted);
        expect((await measure(label)).fontSize, look).toBe(size);
      }),
    );
  });
});

test("ux_7_3 the segment of Spacing that is not chosen has the edge of a control and a control's size, in every theme", async ({
  page,
}) => {
  await openAppearance(page);
  const spacing = partIn(page, "choice-group").filter({
    has: page.getByText(t("appearance.spacing.legend"), { exact: true }),
  });
  const legend = partIn(spacing, "choice-group.legend");
  const unchosen = partIn(spacing, "choice-group.label").filter({
    hasText: t("appearance.spacing.compact"),
  });
  await inEveryLook(page, async (look) => {
    const edge = await resolved(page, "border-top-color", "var(--border-control)");
    await expect(unchosen, look).toHaveCSS("border-top-color", edge);
    await expect(legend, look).toHaveCSS("color", await resolved(page, "color", "var(--fg-muted)"));
    const seen = await measure(unchosen);
    expect(seen.fontSize, look).toBe(await resolved(page, "font-size", "var(--fs-ui)"));
  });
});
