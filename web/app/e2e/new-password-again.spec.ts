import { t } from "@bugaboo/messages";
import { type Locator, type Page, type Request } from "@playwright/test";

import { ada, bob, invite, signInThroughApi } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { anotherBrowser, enterSetupCode, expectHome, signIn } from "./support/flows.ts";
import { fillNewPassword } from "./support/setup-account.ts";
import { paths } from "../src/shared/paths.ts";

test.describe.configure({ mode: "serial" });

const other = "Not-The-Same-Password-0";

/** Counts the requests the page sends to a path, so a test can say none went out. */
function countRequests(page: Page, path: string): () => number {
  let sent = 0;
  page.on("request", (request: Readonly<Request>) => {
    if (request.method() === "POST" && request.url().endsWith(path)) {
      sent += 1;
    }
  });
  return () => sent;
}

/**
 * The form asks for the password twice: while the two differ the message stands under the second
 * box (once it was left or the form was sent) and nothing goes to the server; when they match, it does.
 */
async function expectAskedTwice(
  form: Page | Locator,
  page: Page,
  password: string,
  send: Locator,
  sent: () => number,
): Promise<void> {
  const message = page.getByText(t("error.password.not-the-same"));
  const again = form.getByLabel(t("field.password-again"), { exact: true });
  await fillNewPassword(form, password, other);
  await expect(message).toBeHidden();
  await form.getByLabel(t("field.password"), { exact: true }).focus();
  await expect(message).toBeVisible();
  await send.click();
  await expect(message).toBeVisible();
  expect(sent()).toBe(0);
  await again.fill(password);
  await again.blur();
  await expect(message).toBeHidden();
}

test("auth_01 the first administrator types the password twice", async ({ page, server }) => {
  const sent = countRequests(page, "/api/v1/auth/setup");
  await page.goto(paths.setup);
  await enterSetupCode(page, server.setupCode());
  await page.getByLabel(t("field.name")).fill(ada.name);
  await page.getByLabel(t("field.email")).fill(ada.email);
  const send = page.getByRole("button", { name: t("first-run.account.submit") });
  await expectAskedTwice(page, page, ada.password, send, sent);
  await send.click();
  await expect(
    page.getByRole("heading", { level: 1, name: t("first-run.safer.title") }),
  ).toBeVisible();
  expect(sent()).toBe(1);
});

test("auth_01 a person who is invited types the password twice", async ({ browser, server }) => {
  const admin = await signInThroughApi(server, ada);
  const link = await invite(admin, bob.email);
  const guest = await anotherBrowser(browser, server);
  const sent = countRequests(guest, "/api/v1/auth/invitations/accept");
  await guest.goto(link);
  await guest.getByLabel(t("field.name")).fill(bob.name);
  const send = guest.getByRole("button", { name: t("invitation.submit") });
  await expectAskedTwice(guest, guest, bob.password, send, sent);
  await send.click();
  await expectHome(guest, bob);
  expect(sent()).toBe(1);
});

test("auth_01 Change password asks for the new password twice", async ({ page }) => {
  const sent = countRequests(page, "/api/v1/auth/password");
  await signIn(page, ada);
  await page.goto(paths.security);
  const form = page.getByRole("region", { name: t("security.password.title") });
  await form.getByLabel(t("security.password.current")).fill(ada.password);
  const send = form.getByRole("button", { name: t("security.password.submit") });
  const first = form.getByLabel(t("security.password.new"), { exact: true });
  const again = form.getByLabel(t("field.password-again"), { exact: true });
  const message = form.getByText(t("error.password.not-the-same"));
  const next = "Fresh-Meadow-Lantern-4471";
  await first.fill(next);
  await again.fill(other);
  await first.focus();
  await expect(message).toBeVisible();
  await send.click();
  expect(sent()).toBe(0);
  await again.fill(next);
  await again.blur();
  await expect(message).toBeHidden();
  await send.click();
  await expect(form.getByText(t("security.password.changed"))).toBeVisible();
  expect(sent()).toBe(1);
  await expect(again).toHaveValue("");
});
