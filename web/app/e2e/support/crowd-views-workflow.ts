import { t } from "@bugaboo/messages";
import { type Browser, expect } from "@playwright/test";

import { ada, signInThroughApi, type Instance } from "./accounts.ts";
import { statusNames } from "./board.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { changeUntilKept, crowdOfTen, signedIn } from "./crowd-plan.ts";
import { statusKeyOf, viewIssues } from "./crowd-views.ts";
import { dropOn, expectInColumn, openViewsBoard } from "./crowd-views-board.ts";
import { changeOwnWorkflow, copyWorkflowFor } from "./workflows.ts";

// Cards dropped while the workflow of their project changes (architecture §11, PLAN-06): a drop
// sent after the change is judged by the newer workflow. The rule is judged by `bb-load-check`
// (crates/bb-load-check/src/views.rs) and the test of the server
// `plan_06_a_move_while_the_workflow_changes_is_judged_by_the_newer_workflow`.

/** The code of a status change the workflow of the issue does not have any more. */
const NO_SUCH_CHANGE = "workflow.no-such-change";

/** Where the person at this place of the nine drops their card: every other one on *Done*. */
function target(at: number): string {
  return at % 2 === 0 ? "done" : "in-progress";
}

/** Ada's board offers *Done*; the administrator takes *Open* to *Done* away; the drops that follow. */
export async function aMoveWhileTheWorkflowChanges(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const admin = await signInThroughApi(server, ada);
  await copyWorkflowFor(admin, "WEB");
  const [mine = "", ...others] = viewIssues.workflow;
  const page = await signedInPage(browser, server, ada, look);
  await openViewsBoard(page, mine);
  await changeOwnWorkflow(admin, "WEB", (content) => ({
    ...content,
    changes: content.changes.filter((each) => !(each.from === "open" && each.to === "done")),
  }));
  // Ada drops her card on *Done* from the board she read before: the newer workflow refuses it, the
  // screen says why, and the card stays in *Open*.
  await dropOn(page, mine, statusNames.done);
  await expect(page.getByText(t("error.workflow.no-such-change"), { exact: true })).toBeVisible();
  await expectInColumn(page, mine, statusNames.open);
  expect(await statusKeyOf(admin, mine)).toBe("open");
  // Nine more drop at the same moments: *Done* is refused for each, *In progress* is kept.
  const sessions = await signedIn(server, crowdOfTen.slice(1));
  const landed = await Promise.all(
    sessions.map((session, at) =>
      changeUntilKept(session, others[at] ?? "", { status: target(at) }),
    ),
  );
  expect(landed.map((each) => each.answer)).toEqual(
    landed.map((_, at) => (target(at) === "done" ? NO_SUCH_CHANGE : "kept")),
  );
  expect(await Promise.all(others.map((key) => statusKeyOf(admin, key)))).toEqual(
    others.map((_, at) => (target(at) === "done" ? "open" : "in-progress")),
  );
  await Promise.all([
    ...sessions.map((session) => session.dispose()),
    admin.dispose(),
    page.context().close(),
  ]);
}
