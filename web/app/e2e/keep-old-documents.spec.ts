import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, createAdmin } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { recordRequests } from "./support/list-keys.ts";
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
