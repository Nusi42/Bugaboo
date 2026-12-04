import { dataOf, type Schema, settingKeys } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { ada, bob, invite, signInThroughApi } from "./support/accounts.ts";
import { chooseTheme, expectLook, type Theme } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { anotherBrowser, enterSetupCode, expectHome } from "./support/flows.ts";
import { fillNewPassword, sendSetupAccount } from "./support/setup-account.ts";
import { paths } from "../src/shared/paths.ts";
import type { Instance } from "./support/server.ts";
import type { Person } from "./support/accounts.ts";

test.describe.configure({ mode: "serial" });

/** Neither is the standard theme of its kind, so a new account could not show it by itself. */
const midnight: Theme = { id: "midnight", label: t("theme.midnight") };
const paper: Theme = { id: "paper", label: t("theme.paper") };

/** What the server keeps of the person's choice of theme: the mode and the light and dark themes. */
async function themeOf(server: Instance, person: Person): Promise<readonly string[]> {
  const session = await signInThroughApi(server, person);
  const found: Schema<"SettingsBody"> = dataOf(await session.client.GET("/api/v1/me/settings"));
  await session.dispose();
  return [
    settingKeys.appearanceMode,
    settingKeys.appearanceLightTheme,
    settingKeys.appearanceDarkTheme,
  ].map((key) => `${key}=${String(found.settings.find((setting) => setting.key === key)?.value)}`);
}

test("thm_02 the theme chosen before the first sign-in is the theme of the first administrator", async ({
  page,
  server,
}) => {
  await page.goto(paths.setup);
  await expect(page.getByRole("heading", { level: 1, name: t("first-run.title") })).toBeVisible();
  await chooseTheme(page, midnight);
  await enterSetupCode(page, server.setupCode());
  await sendSetupAccount(page, ada);
  await expect(
    page.getByRole("heading", { level: 1, name: t("first-run.safer.title") }),
  ).toBeVisible();
  await expectLook(page, "midnight");
  await expect
    .poll(() => themeOf(server, ada))
    .toEqual([
      `${settingKeys.appearanceMode}=dark`,
      `${settingKeys.appearanceLightTheme}=daylight`,
      `${settingKeys.appearanceDarkTheme}=midnight`,
    ]);
});

test("thm_02 the theme chosen before the first sign-in carries over to an invitation", async ({
  browser,
  server,
}) => {
  const admin = await signInThroughApi(server, ada);
  const link = await invite(admin, bob.email);
  const guest = await anotherBrowser(browser, server);
  await guest.goto(link);
  await expect(guest.getByRole("heading", { level: 1, name: t("invitation.title") })).toBeVisible();
  await chooseTheme(guest, paper);
  await guest.getByLabel(t("field.name")).fill(bob.name);
  await fillNewPassword(guest, bob.password);
  await guest.getByRole("button", { name: t("invitation.submit") }).click();
  await expectHome(guest, bob);
  await expect
    .poll(() => themeOf(server, bob))
    .toEqual([
      `${settingKeys.appearanceMode}=light`,
      `${settingKeys.appearanceLightTheme}=paper`,
      `${settingKeys.appearanceDarkTheme}=dusk`,
    ]);
  await guest.reload();
  await expectHome(guest, bob);
  await expectLook(guest, "paper");
});

test("thm_02 an account made without a choice starts with the standard look", async ({
  browser,
  server,
}) => {
  const admin = await signInThroughApi(server, ada);
  const link = await invite(admin, "cleo@example.test");
  const guest = await anotherBrowser(browser, server);
  await guest.goto(link);
  await guest.getByLabel(t("field.name")).fill("Cleo Coder");
  await fillNewPassword(guest, "Granite-Orbit-Meadow-3047");
  await guest.getByRole("button", { name: t("invitation.submit") }).click();
  await expect(
    guest.getByRole("heading", { level: 1, name: t("home.title", { name: "Cleo Coder" }) }),
  ).toBeVisible();
  expect(
    await themeOf(server, {
      name: "Cleo Coder",
      email: "cleo@example.test",
      password: "Granite-Orbit-Meadow-3047",
    }),
  ).toEqual([
    `${settingKeys.appearanceMode}=device`,
    `${settingKeys.appearanceLightTheme}=daylight`,
    `${settingKeys.appearanceDarkTheme}=dusk`,
  ]);
});
