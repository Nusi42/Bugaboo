import { t } from "@bugaboo/messages";
import { type Browser, expect, type Page } from "@playwright/test";

import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { dayOf, dragToDay, weekDays } from "./calendar-places.ts";
import { dueOf, openProjectCalendar } from "./calendar.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { changeUntilKept, crowdOfTen, signedIn } from "./crowd-plan.ts";
import { ben, viewIssues } from "./crowd-views.ts";
import { openIssueWithDetails } from "./flows.ts";
import { conflictNote, keepTheirs } from "./saved.ts";

// A scenario of ten people on the views (architecture §11, PLAN-09): a day dragged on the calendar
// and the same due date typed on the issue page ask *Keep Ben's change* or *Use mine*. The rules
// are judged by `bb-load-check` (crates/bb-load-check/src/views.rs) and the test of the server of
// the same name.

/** The field of the due date on the issue page. */
function dueField(page: Page) {
  return page.getByLabel(t("issue-field.due-date"), { exact: true });
}

/** Types a due date on the issue page, as a person does. */
async function typeDue(page: Page, day: string): Promise<void> {
  const field = dueField(page);
  await field.fill(day);
  await field.blur();
}

/** A change of a due date that was kept: the issue, the day and the version it made. */
interface KeptDay {
  readonly key: string;
  readonly day: string;
  readonly version: number;
}

/** The day of the change kept last of each issue. */
function lastDays(keys: readonly string[], kept: readonly KeptDay[]): readonly (string | null)[] {
  return keys.map((key) => {
    let last: KeptDay | undefined;
    for (const each of kept) {
      if (each.key === key && (last === undefined || each.version > last.version)) {
        last = each;
      }
    }
    return last?.day ?? null;
  });
}

/** Eight more people move the other due dates at the same moments: each has the day kept last. */
async function eightMoreMove(
  server: Instance,
  admin: ApiSession,
  others: readonly string[],
): Promise<void> {
  const { crowded, other } = weekDays();
  const sessions = await signedIn(server, crowdOfTen.slice(2));
  const sent: readonly Omit<KeptDay, "version">[] = sessions.map((_, at) => ({
    key: others[at % others.length] ?? "",
    day: at % 2 === 0 ? crowded : other,
  }));
  const landed = await Promise.all(
    sessions.map((session, at) =>
      changeUntilKept(session, sent[at]?.key ?? "", { due_date: sent[at]?.day }),
    ),
  );
  expect(landed.map((each) => each.answer)).toEqual(landed.map(() => "kept"));
  const kept = sent.map(({ key, day }, at) => ({ key, day, version: landed[at]?.version ?? 0 }));
  expect(await Promise.all(others.map((key) => dueOf(admin, key)))).toEqual(lastDays(others, kept));
  await Promise.all(sessions.map((session) => session.dispose()));
}

/** A day dragged on the calendar and a due date typed on the page ask who keeps the date. */
export async function aCalendarDragAndAPageEdit(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const [dragged = "", typed = "", ...others] = viewIssues.dated;
  const { crowded, other } = weekDays();
  const admin = await signInThroughApi(server, ada);
  const calendar = await signedInPage(browser, server, ada, look);
  const page = await signedInPage(browser, server, ben, look);
  await openProjectCalendar(calendar);
  await openIssueWithDetails(page, dragged);
  await expect(dueField(page)).toBeVisible();
  // Ada drags the day first; Ben types the date on the page he opened before, is told and uses his.
  await dragToDay(calendar, dragged, dayOf(calendar, other));
  await expect.poll(() => dueOf(admin, dragged)).toBe(other);
  await typeDue(page, crowded);
  await expect(keepTheirs(page, ada.name)).toBeVisible();
  await conflictNote(page).click();
  await expect.poll(() => dueOf(admin, dragged)).toBe(crowded);
  // Ben types the date of another issue first; Ada drags it on the calendar she read before, is
  // told and keeps his.
  await openIssueWithDetails(page, typed);
  await expect(dueField(page)).toBeVisible();
  await typeDue(page, crowded);
  await expect.poll(() => dueOf(admin, typed)).toBe(crowded);
  await dragToDay(calendar, typed, dayOf(calendar, other));
  await keepTheirs(calendar, ben.name).click();
  await expect.poll(() => dueOf(admin, typed)).toBe(crowded);
  await eightMoreMove(server, admin, others);
  await Promise.all([admin.dispose(), calendar.context().close(), page.context().close()]);
}
