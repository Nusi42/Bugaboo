import { type Page } from "@playwright/test";

import { benchLabels } from "./editor-bench/labels.ts";
import { expectNoViolations, putOnTheme, themes } from "./support/checks.ts";
import { answerChips, benchText, openBench } from "./support/editor-bench.ts";
import { expect, test } from "./support/fixtures.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";
import { inOrder } from "./support/sequence.ts";

// The page editor in a real browser, under the content security policy of the server (DOC-01,
// DOC-04, SEC-RICHTEXT, ADR-0011 amendment 2026-12-04). The screen of a page shows the same editor.

/** The text box of the page. */
function textBox(page: Page) {
  return page.getByRole("textbox", { name: benchLabels.text, exact: true });
}

/** Puts a paste with HTML and its plain text on the text box, as the browser hands one over. */
async function paste(page: Page, html: string, text: string): Promise<void> {
  await textBox(page).evaluate(
    (box, given: { readonly html: string; readonly text: string }) => {
      const data = new DataTransfer();
      data.setData("text/html", given.html);
      data.setData("text/plain", given.text);
      box.dispatchEvent(
        new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }),
      );
    },
    { html, text },
  );
}

test("doc_01_pasted_html_keeps_only_its_text_and_the_nodes_of_the_schema", async ({
  page,
}, info) => {
  await openBench(page, info.parallelIndex, { text: "" });
  await textBox(page).click();
  // A part of a web page: its HTML is never read, only the text the browser gives beside it.
  await paste(
    page,
    '<h1 onclick="window.attacked = true">Plan</h1><script>window.attacked = true</script><img src="https://evil.example/x.png" onerror="window.attacked = true"><p style="color:red">Some <b>bold</b> words</p>',
    "Plan\n\nSome bold words",
  );
  await expect(textBox(page).getByText("Some bold words")).toBeVisible();
  await expect(textBox(page).locator("script, img, h1, b, strong, [onclick], [style]")).toHaveCount(
    0,
  );
  expect(await benchText(page)).toBe("Plan\n\nSome bold words");
  // Markdown text (a copy out of a page) brings the nodes of the schema with it.
  await page.keyboard.press("Enter");
  await paste(page, "", "## Steps\n\n- [ ] write the plan");
  await expect(textBox(page).getByRole("heading", { name: "Steps" })).toBeVisible();
  await expect(textBox(page).getByRole("checkbox")).toHaveCount(1);
  // A text with raw HTML goes in as the text it is.
  await page.keyboard.press("Enter");
  await paste(page, "", "<b>raw</b>");
  await expect(textBox(page).locator("b")).toHaveCount(0);
  expect(await benchText(page)).toContain("\\<b>raw\\</b>");
  expect(await page.evaluate(() => "attacked" in window)).toBe(false);
});

test("doc_04_a_typed_issue_id_becomes_a_chip_only_for_an_issue_the_reader_sees", async ({
  page,
}, info) => {
  await openBench(page, info.parallelIndex, {
    text: "",
    chips: { "WEB-142": { group: "in-progress", status: "In progress", title: "Login fails" } },
  });
  await textBox(page).click();
  await page.keyboard.type("Known problem: WEB-142 and PAY-12 ");
  const ids = textBox(page).locator('[data-part="issue-id"]');
  const statuses = textBox(page).locator('[data-part="status-pill"]');
  await expect(ids).toHaveText(["WEB-142", "PAY-12"]);
  await expect(statuses).toHaveCount(0);
  // Nothing moves while the chips wait for the server: each is its ID alone.
  const landmarks = [
    partLandmark("toolbar", "markdown.toolbar"),
    partLandmark("text", "markdown.preview"),
    partLandmark("chip", "issue-id"),
  ];
  const waiting = await movementWhile(page, landmarks, async () => {
    await page.keyboard.type("See");
    await expect(statuses).toHaveCount(0);
  });
  expectStill(waiting);
  await answerChips(page);
  // Only the issue the reader sees shows its status and title; the other stays its ID.
  await expect(statuses).toHaveText(["In progress"]);
  await expect(textBox(page)).toContainText("WEB-142In progressLogin fails and PAY-12 See");
  expect(await benchText(page)).toBe("Known problem: WEB-142 and PAY-12 See");
});

test("doc_01_a_text_the_editor_cannot_hold_opens_as_text_and_is_saved_as_it_is", async ({
  page,
}, info) => {
  const text = "Some <b>raw</b> HTML\n\n##### Deep";
  await openBench(page, info.parallelIndex, { text });
  await expect(page.getByText(benchLabels.unheld.raw_html)).toBeVisible();
  await expect(textBox(page)).toHaveValue(text);
  await textBox(page).press("Control+End");
  await textBox(page).pressSequentially(" more");
  expect(await benchText(page)).toBe(`${text} more`);
});

test("doc_01_a_page_changed_back_gives_the_text_it_started_from_byte_for_byte", async ({
  page,
}, info) => {
  const text = "Title\n=====\n\n* one\n* two";
  await openBench(page, info.parallelIndex, { text });
  await textBox(page).getByText("one").click();
  await page.keyboard.type("x");
  expect(await benchText(page)).toBe("# Title\n\n- onex\n- two");
  await page.keyboard.press("Backspace");
  expect(await benchText(page)).toBe(text);
});

test("ux_04_the_toolbar_and_the_text_box_work_by_keys_in_the_four_themes", async ({
  page,
}, info) => {
  await openBench(page, info.parallelIndex, { text: "A page" });
  const toolbar = page.getByRole("toolbar", { name: benchLabels.toolbar, exact: true });
  await expect(toolbar).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(
    toolbar.getByRole("button", { name: benchLabels.heading, exact: true }),
  ).toBeFocused();
  await page.keyboard.press("ArrowRight");
  const bold = toolbar.getByRole("button", { name: benchLabels.bold, exact: true });
  await expect(bold).toBeFocused();
  await expect(bold).toHaveAttribute("aria-keyshortcuts", "Control+B Meta+B");
  await page.keyboard.press("Tab");
  await expect(textBox(page)).toBeFocused();
  await page.keyboard.press("End");
  await page.keyboard.press("Control+b");
  await page.keyboard.type(" strong");
  await expect(bold).toHaveAttribute("aria-pressed", "true");
  expect(await benchText(page)).toBe("A page **strong**");
  await inOrder(
    themes.map((theme) => async () => {
      await putOnTheme(page, theme);
      await expectNoViolations(page);
    }),
  );
});
