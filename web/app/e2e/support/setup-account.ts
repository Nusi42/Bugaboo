import { t } from "@bugaboo/messages";
import { type Locator, type Page } from "@playwright/test";

import { type Person } from "./accounts.ts";

/** Types a new password into both boxes of a form that asks for it twice (AUTH-01). */
export async function fillNewPassword(
  scope: Page | Locator,
  password: string,
  again = password,
): Promise<void> {
  await scope.getByLabel(t("field.password"), { exact: true }).fill(password);
  await scope.getByLabel(t("field.password-again"), { exact: true }).fill(again);
}

/** Fills in the account of the second step of the setup and sends it. */
export async function sendSetupAccount(
  page: Page,
  person: Person,
  password = person.password,
): Promise<void> {
  await page.getByLabel(t("field.name")).fill(person.name);
  await page.getByLabel(t("field.email")).fill(person.email);
  await fillNewPassword(page, password);
  await page.getByRole("button", { name: t("first-run.account.submit") }).click();
}
