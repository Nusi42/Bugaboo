import { t } from "@bugaboo/messages";

import { ada, type Instance, signInThroughApi } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { expectHome, signIn } from "./support/flows.ts";
import { boxOf } from "./support/geometry.ts";
import { newIssueDialog, prepareWeb, waitForNewIssueForm } from "./support/issues.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";
import { createProject } from "./support/projects.ts";
import { paths } from "../src/shared/paths.ts";

// The window New issue holds its height while the project is typed (UX §6.4, ISS-11): the suggestions
// open over the window and push nothing, and the fields that depend on the project wait for it.

/** More projects than the sheet of a phone has room for, so its list has to scroll. */
const projects = [
  ["ATL", "Atlas"],
  ["BEA", "Beacon"],
  ["COM", "Comet"],
  ["DEL", "Delta"],
  ["ECH", "Echo"],
  ["FOX", "Foxtrot"],
  ["GMM", "Gamma"],
  ["HOT", "Hotel"],
  ["IND", "India"],
  ["JUL", "Juliet"],
  ["KIL", "Kilo"],
  ["LIM", "Lima"],
] as const;

async function prepareProjects(server: Instance): Promise<void> {
  await prepareWeb(server);
  const admin = await signInThroughApi(server, ada);
  await Promise.all(projects.map(([short, name]) => createProject(admin, short, name)));
  await admin.dispose();
}

test.use({ preparation: { run: prepareProjects } });

test("ux_01 the window New issue keeps its height while the project is typed", async ({ page }) => {
  await signIn(page, ada);
  // The home page names no project, so the form asks which one.
  await page.goto(paths.home);
  await expectHome(page, ada);
  // On the home page the button carries the key that opens the window in its name.
  await page
    .getByRole("button", { name: t("issues.new") })
    .first()
    .click();
  await waitForNewIssueForm(page);
  const dialog = newIssueDialog(page);
  const window = await landmarkOf(dialog, "the window");
  const search = page.getByRole("searchbox", { name: t("projects.picker-search") });
  const before = await boxOf(dialog);
  await dialog.getByRole("button", { name: t("issues.choose-project"), exact: true }).click();
  await expect(search).toBeFocused();
  expect((await boxOf(dialog)).height, "opening the suggestions leaves the window as it was").toBe(
    before.height,
  );
  // The suggestions narrow letter by letter, to one project and then to none.
  // The sheet of a phone has slid in before the typing starts: its search box stands where it stays.
  let seenAt: number | undefined;
  await expect
    .poll(async () => {
      const at = (await boxOf(search)).y;
      const still = at === seenAt;
      seenAt = at;
      return still;
    })
    .toBe(true);
  const searchBox = await landmarkOf(search, "the search box");
  const movement = await movementWhile(page, [window, searchBox], async () => {
    await search.pressSequentially("Bez");
    await expect(page.getByText(t("projects.picker-nothing"))).toBeVisible();
  });
  expectStill(movement);
  // A project picked from the suggestions is the project of the form, which then asks for its fields once.
  await search.fill("Beacon");
  await page.getByRole("radio", { name: /Beacon/u }).click();
  await expect(dialog.getByText("Beacon", { exact: true })).toBeVisible();
  await expect(dialog.getByLabel(t("issues.type"), { exact: true })).toBeVisible();
});
