import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { type Browser, expect } from "@playwright/test";

import { issueAddress, paths } from "../../src/shared/paths.ts";
import { ada, type ApiSession, type Instance } from "./accounts.ts";
import { webProjectId } from "./board.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { answerOf, changeUntilKept, crowdOfTen, sessionAt, signedIn } from "./crowd-plan.ts";
import { ben, viewIds, viewIssues, viewNames } from "./crowd-views.ts";
import { detailRow } from "./parts.ts";

// Two more scenarios of ten people on the views (architecture §11): a release retired while people
// plan issues for it (ISS-08), and a saved search that stops being shared while its people set
// their e-mailed searches (QRY-07). The rules, the e-mails that go and the pauses among them, are
// judged by `bb-load-check` (crates/bb-load-check/src/views.rs) and the tests of the server of the
// same names, which let the hours of the e-mails pass; what each person sees is checked here.

/** The code of a choice of a release that is not offered any more. */
const NOT_OFFERED = "release.not-offered";

/** The release of the scenes as a person reads it in the list of WEB. */
async function releaseVersion(session: ApiSession): Promise<number> {
  const list = dataOf(
    await session.client.GET("/api/v1/projects/{project}/releases", {
      params: { path: { project: "WEB" } },
    }),
  );
  return list.items.find((each) => each.id === viewIds.release)?.version ?? 0;
}

/** A release is retired while nine people plan issues for it or change issues planned for it. */
export async function aReleaseRetiredUnderLoad(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const sessions = await signedIn(server, crowdOfTen);
  const admin = sessionAt(sessions, 0);
  const { free, planned, late } = viewIssues;
  const plan = { planned_for_release: viewIds.release };
  const retiring = answerOf(
    admin.client.PATCH("/api/v1/projects/{project}/releases/{release}", {
      params: { path: { project: "WEB", release: viewIds.release } },
      body: { version: await releaseVersion(admin), state: "retired" },
    }),
  );
  const working = sessions.slice(1).map((session, at) =>
    at < free.length
      ? changeUntilKept(session, free[at] ?? "", plan)
      : changeUntilKept(session, planned[at - free.length] ?? "", {
          title: `Changed while the release was retired ${String(at)}`,
        }),
  );
  const [retired, ...answers] = await Promise.all([retiring, ...working]);
  expect(retired).toBe("kept");
  // A choice made at the moment of the retirement is kept or refused; a change of a title is kept.
  for (const [at, each] of answers.entries()) {
    expect(at < free.length ? ["kept", NOT_OFFERED] : ["kept"]).toContain(each.answer);
  }
  // After it, a new choice is refused, and an issue planned for it changes and keeps it.
  const refused = await Promise.all(late.map((key) => changeUntilKept(admin, key, plan)));
  expect(refused.map((each) => each.answer)).toEqual(late.map(() => NOT_OFFERED));
  const [first = ""] = planned;
  expect((await changeUntilKept(admin, first, { title: "Changed after" })).answer).toBe("kept");
  const page = await signedInPage(browser, server, ada, look);
  await page.goto(issueAddress(first));
  await expect(
    detailRow(page, t("issue-field.planned-for-release")).getByText(viewNames.release),
  ).toBeVisible();
  await Promise.all([...sessions.map((session) => session.dispose()), page.context().close()]);
}

/** Sets the e-mailed search of the shared search of the scenes; `kept` or the code of the refusal. */
function mailMe(session: ApiSession): Promise<string> {
  return answerOf(
    session.client.PUT("/api/v1/saved-searches/{search}/mail", {
      params: { path: { search: viewIds.search } },
      body: { days: [true, true, true, true, true, true, true], hour: 8, only_when_changed: false },
    }),
  );
}

/** The name each e-mailed search of the person shows: `null` for a search they can no longer open. */
async function mailNames(session: ApiSession): Promise<readonly (string | null)[]> {
  const list = dataOf(await session.client.GET("/api/v1/search-mails"));
  const names: (string | null)[] = [];
  for (const mail of list.search_mails) {
    names.push(mail.name ?? null);
  }
  return names;
}

/** Ada stops sharing her search while the people set their e-mailed searches of it. */
export async function anUnsharedSearchPauses(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const sessions = await signedIn(server, crowdOfTen);
  const [admin, benSession] = [sessionAt(sessions, 0), sessionAt(sessions, 1)];
  expect(await mailMe(admin)).toBe("kept");
  expect(await mailMe(benSession)).toBe("kept");
  const stopping = answerOf(
    admin.client.DELETE("/api/v1/saved-searches/{search}/shares/{kind}/{id}", {
      params: { path: { search: viewIds.search, kind: "project", id: await webProjectId(admin) } },
    }),
  );
  const [stopped, ...set] = await Promise.all([
    stopping,
    ...sessions.slice(2).map((session) => mailMe(session)),
  ]);
  expect(stopped).toBe("kept");
  for (const answer of set) {
    expect(["kept", "resource.not-found"]).toContain(answer);
  }
  // After the stop nobody but Ada sets one; each that was kept names no search, Ada's names hers.
  expect(await mailMe(sessionAt(sessions, 2))).toBe("resource.not-found");
  expect(await mailNames(admin)).toEqual([viewNames.search]);
  const kept = sessions.slice(1).filter((_, at) => at === 0 || set[at - 1] === "kept");
  expect(await Promise.all(kept.map((session) => mailNames(session)))).toEqual(
    kept.map(() => [null]),
  );
  const page = await signedInPage(browser, server, ben, look);
  await page.goto(paths.notificationSettings);
  const list = page.getByRole("list", { name: t("search.mails-title") });
  await expect(list.getByText(t("search.mails-lost-search"), { exact: true })).toBeVisible();
  await Promise.all([...sessions.map((session) => session.dispose()), page.context().close()]);
}
