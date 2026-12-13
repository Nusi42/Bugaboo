import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, createAdmin } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { recordRequests, wasAsked } from "./support/list-keys.ts";
import { createProject } from "./support/projects.ts";

// The old documents of a project, on its settings (DOC-08, ADR-0045, amendment 2026-12-04): documents are kept
// per project, so the count and *Delete them* are the project's and name it.

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProject(admin, "WEB", "Website");
      await admin.dispose();
    },
  },
});

test("doc_08 the settings of a project count its old documents for that project", async ({
  page,
}) => {
  const asked = recordRequests(page);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectSettings, "WEB"));
  const card = page.getByRole("region", {
    name: t("old-records.title", { kind: t("keep-kind.name.documents") }),
  });
  // Nothing is older than the keep period in a new project; the count names the project.
  await expect(card.getByText(t("old-records.none"))).toBeVisible();
  expect(asked.some((url) => url.includes("/keep-rules/documents/past?project=WEB"))).toBe(true);
  // The page of the organization leaves documents to their project.
  await page.goto(paths.keepRules);
  await expect(
    page.getByRole("region", {
      name: t("old-records.title", { kind: t("keep-kind.name.documents") }),
    }),
  ).toHaveCount(0);
  await expectGoodInEveryLook(page);
});

test("doc_08 Delete them of a project's old documents asks the server to delete that project's", async ({
  page,
}) => {
  // No old documents can be made without a clock, so the server is told there are three; what is checked is what the
  // page sends when they are deleted.
  await page.route("**/api/v1/admin/keep-rules/documents/past*", (route) =>
    route.fulfill({
      json: {
        before: "2020-01-01",
        kind: "documents",
        people: [{ count: 3, id: "none", person: { shown: "someone" } }],
        period: { count: 6, unit: "years" },
        total: 3,
        truncated: false,
      },
    }),
  );
  await page.route("**/api/v1/admin/keep-rules/documents/delete-past*", (route) =>
    route.fulfill({ json: { deleted: 3 } }),
  );
  const asked = recordRequests(page);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectSettings, "WEB"));
  const card = page.getByRole("region", {
    name: t("old-records.title", { kind: t("keep-kind.name.documents") }),
  });
  await card.getByRole("button", { name: t("old-records.delete-all"), exact: true }).click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: t("old-records.delete"), exact: true })
    .click();
  await expect(card.getByText(/ were deleted\./u)).toBeVisible();
  expect(wasAsked(asked, "/keep-rules/documents/delete-past", "project=WEB")).toBe(true);
});
