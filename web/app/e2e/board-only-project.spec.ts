import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { projectIssuesAddress } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  boardOn,
  cardOf,
  cards,
  prepareBoard,
  saveBoard,
  shareWithWeb,
  webProjectId,
} from "./support/board.ts";
import { nextProjectName, resetBoard } from "./support/board-reset.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { createIssue } from "./support/issues.ts";
import { createProject } from "./support/projects.ts";

// *Only this project* in *Customize* of the board of a project (PLAN-06, PRJ-06, UX §4.6): the board
// covers the sub-projects until the switch is on, and the switch is kept with the saved search the
// project shows as its list.

test.use({ preparation: { run: prepareBoard } });

test.beforeEach(async ({ server }) => {
  await resetBoard(server);
});

test("plan_06 only this project narrows the board of a project", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  const sub = nextProjectName();
  await createProject(admin, sub, "Subsite", await webProjectId(admin));
  const below = await createIssue(admin, sub, "A card of the sub-project");
  const list = await saveBoard(
    admin,
    "Project board",
    { columns: null, rows: null, card_limits: [] },
    "priority is not critical",
  );
  await shareWithWeb(admin, list);
  dataOf(
    await admin.client.PUT("/api/v1/projects/{project}/list", {
      params: { path: { project: "WEB" } },
      body: { search: list },
    }),
  );
  await signIn(page, ada);
  await page.goto(`${projectIssuesAddress("WEB")}?show=board`);
  await expect(boardOn(page)).toBeVisible();
  // The board of the project covers its sub-projects.
  await expect(cardOf(page, cards.open)).toBeVisible();
  await expect(cardOf(page, below.key)).toBeVisible();
  // The switch narrows it, and the narrowing is kept.
  await page.getByRole("button", { name: t("board.customize"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("board.customize-title") });
  const only = window.getByRole("switch", { name: t("board.only-this-project") });
  await window.getByText(t("board.only-this-project"), { exact: true }).click();
  await expect(only).toBeChecked();
  await window.getByRole("button", { name: t("board.save") }).click();
  await expect(window).toBeHidden();
  await expect(cardOf(page, cards.open)).toBeVisible();
  await expect(cardOf(page, below.key)).toHaveCount(0);
  await page.reload();
  await expect(cardOf(page, cards.open)).toBeVisible();
  await expect(cardOf(page, below.key)).toHaveCount(0);
  await admin.dispose();
});
