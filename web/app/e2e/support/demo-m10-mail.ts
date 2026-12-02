import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { paths, savedSearchAddress } from "../../src/shared/paths.ts";
import { signInThroughApi } from "./accounts.ts";
import { savedIdOf } from "./board.ts";
import {
  adaThroughApi,
  ben,
  good,
  type Instance,
  views,
  withoutATimer,
} from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { startMailbox, turnMailOn } from "./mailbox.ts";
import { closeBar, openBar } from "./search-bar.ts";

// Step 9 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Ben gets his saved search by e-mail every
// Monday at 8:00. The browser step opens *E-mail me this search* on his saved search and reads the
// schedule there and on his list of e-mailed searches. The e-mail itself is not read here: the server
// has no clock a test can move, and the round that sends e-mailed searches comes once an hour at the
// hour Ben chose, so no e-mail comes while a browser test runs. That the job sends it at its hour, to
// the test mailbox and to Ben only, with his issues and nothing he may not see, is `exit_demo_m10.rs`
// of `bb-server`, on both databases.

/** Switches e-mail on with the mail server of the test, so the screens show e-mail as sending. */
export async function turnTheTestMailOn(server: Instance): Promise<void> {
  const mailbox = await startMailbox();
  const admin = await adaThroughApi(server);
  await turnMailOn(admin, mailbox);
  await admin.dispose();
}

/** The weekday boxes of the window, as they are named: Monday is the one the plan of the sample ticks. */
const MONDAY = "Mon";

/** Step 9: Ben's weekly search is set to be e-mailed every Monday at 8:00. */
export async function benGetsHisWeeklySearchByEMail(page: Page, server: Instance): Promise<void> {
  const name = views.mail.name;
  const session = await signInThroughApi(server, ben());
  const search = await savedIdOf(session, name);
  await session.dispose();
  await withoutATimer(server, ben());
  await signIn(page, ben());
  await page.goto(savedSearchAddress(search));
  await openBar(page);
  await page.getByRole("button", { name: t("search.mail-me"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("search.mail-title", { name }) });
  await expect(window).toBeVisible();
  // Monday and nothing else, at 8:00, also when nothing changed.
  await expect(window.getByRole("checkbox", { name: MONDAY, exact: true })).toBeChecked();
  await expect(window.getByRole("checkbox", { checked: true })).toHaveCount(1);
  await expect(window.getByLabel(t("search.mail-hour"), { exact: true })).toHaveValue(
    String(views.mail.hour),
  );
  await good(page, "09-e-mail-me-this-search");
  await window.getByRole("button", { name: t("search.mail-me"), exact: true }).click();
  await expect(window).toBeHidden();
  await closeBar(page);
  await page.goto(paths.notificationSettings);
  const list = page.getByRole("list", { name: t("search.mails-title") });
  await expect(list.getByText(name, { exact: true })).toBeVisible();
  await expect(list.getByText(new RegExp(`^${MONDAY} at `, "u"))).toBeVisible();
  // His list stands further down the page of the notification settings: it is brought into view.
  await list.scrollIntoViewIfNeeded();
  await expect(list).toBeInViewport();
  await good(page, "09-his-e-mailed-searches");
}
