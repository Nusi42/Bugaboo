import { dataOf } from "@bugaboo/api-client";

import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  createTask,
  dashboardAddress,
  readyMadeBox,
  untilSearchFinds,
} from "./support/dashboard-issues.ts";
import { idInPeople } from "./support/dashboard-people.ts";
import { boxOnScreen, createDashboard, shareWithProject } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb, taskIssueType } from "./support/issues.ts";
import { createProject } from "./support/projects.ts";

// A dashboard shared with one project is that project's (CFG-03, ADR-0050, decision 3, amendment 2026-12-02): its
// ready-made boxes read the issues of the project, as far as the viewer sees them, not every project the viewer sees.

test.use({ preparation: { run: prepareWeb } });

test("cfg_03_a_dashboard_shared_with_one_project_reads_that_project", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  await createProject(admin, "OPS", "Operations");
  const me = await idInPeople(admin, ada);
  const [web, ops] = ["Shared web work", "Shared ops work"];
  await createTask(admin, web, { assigned_to: [me] });
  dataOf(
    await admin.client.POST("/api/v1/projects/{project}/issues", {
      params: { path: { project: "OPS" } },
      body: { issue_type: await taskIssueType(admin), title: ops, assigned_to: [me] },
    }),
  );
  await untilSearchFinds(admin, "title contains Shared", 2);
  const mine = await readyMadeBox(admin, "my-open-issues");
  const made = await createDashboard(admin, "Website", [mine]);
  await signIn(page, ada);
  await page.goto(dashboardAddress(made.id));
  // Private, it reads every project its maker sees.
  const box = boxOnScreen(page, mine.title);
  await expect(box.getByText(ops, { exact: true })).toBeVisible();
  await expect(box.getByText(web, { exact: true })).toBeVisible();
  // Shared with WEB, the same box reads WEB.
  await shareWithProject(admin, made.id, "WEB");
  await admin.dispose();
  await page.reload();
  await expect(box.getByText(web, { exact: true })).toBeVisible();
  await expect(box.getByText(ops, { exact: true })).toHaveCount(0);
});
