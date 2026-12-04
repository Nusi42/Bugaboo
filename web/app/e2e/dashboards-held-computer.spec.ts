import { dataOf } from "@bugaboo/api-client";

import { bodyOf } from "../src/shared/box-body.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import { boxOnScreen, createDashboard, resultsBox } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import {
  dashboardAddress,
  expectHeld,
  held,
  keptIssues,
  moreHeld,
  onDashboard,
  onHome,
  searchOf,
  showAllOf,
  titlesOf,
  under,
} from "./support/held-box.ts";
import { openHome } from "./support/home-boxes.ts";
import { prepareWeb } from "./support/issues.ts";

// A box keeps the height its first read gave it (CFG-03, UX §6.4 and §6.5, M10-F131): a later read that holds more
// does not grow it and does not move the boxes under it; the box shows what fits and ends with *Show all*, which
// opens the search it reads. Measured with a read again, on a dashboard and on *Home*.

test.use({ preparation: { run: prepareWeb } });

test("cfg_03 a box keeps its span after a read again on a dashboard", async ({ page, server }) => {
  const scene = onDashboard;
  const admin = await signInThroughApi(server, ada);
  await keptIssues(admin, scene);
  await moreHeld(admin, scene, 0, 2);
  const made = await createDashboard(admin, "Held", [
    {
      ...resultsBox(held, { column: 0, row: 0, width: 12, height: 2 }),
      search_text: searchOf(scene.grows),
    },
    {
      ...resultsBox(under, { column: 0, row: 2, width: 12, height: 2 }),
      search_text: searchOf(scene.keeps),
    },
  ]);
  await signIn(page, ada);
  await page.goto(dashboardAddress(made.id));
  await expect(boxOnScreen(page, held).getByText(titlesOf(scene))).toHaveCount(2);
  await moreHeld(admin, scene, 2, 9);
  await admin.dispose();
  await expectHeld(page, scene);
  // *Show all* opens the search the box reads, with every issue it holds.
  await showAllOf(boxOnScreen(page, held)).click();
  await expect(page).toHaveURL(/\/search/u);
  await expect(page.getByText(`${scene.grows} 9`, { exact: true }).first()).toBeVisible();
});

test("cfg_03 a box on Home keeps its span after a read again", async ({ page, server }) => {
  const scene = onHome;
  const admin = await signInThroughApi(server, ada);
  await keptIssues(admin, scene);
  await moreHeld(admin, scene, 0, 2);
  const home = dataOf(await admin.client.GET("/api/v1/dashboards/home"));
  const below = Math.max(0, ...home.boxes.map((box) => box.row + box.height));
  dataOf(
    await admin.client.PATCH("/api/v1/dashboards/{dashboard}", {
      params: { path: { dashboard: home.id } },
      body: {
        version: home.version,
        boxes: [
          ...home.boxes.map(bodyOf),
          {
            ...resultsBox(held, { column: 0, row: below, width: 12, height: 2 }),
            search_text: searchOf(scene.grows),
          },
          {
            ...resultsBox(under, { column: 0, row: below + 2, width: 12, height: 2 }),
            search_text: searchOf(scene.keeps),
          },
        ],
      },
    }),
  );
  await signIn(page, ada);
  await openHome(page);
  await expect(boxOnScreen(page, held).getByText(titlesOf(scene))).toHaveCount(2);
  await moreHeld(admin, scene, 2, 9);
  await admin.dispose();
  await expectHeld(page, scene);
});
