import { documentAddress } from "../src/shared/document-address.ts";
import { projectAddress } from "../src/shared/paths.ts";
import { projectPageAddress, projectPages } from "../src/shared/project-pages.ts";
import { ada } from "./support/accounts.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { addresses, handbook, payroll, prepareReach } from "./support/documents-reach-scene.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";
import {
  expectFoldedPinPageMarked,
  expectOneCurrent,
  expectOneCurrentInDrawer,
  pinned,
  pinProjectPage,
  pinProjects,
  pinWebProject,
  project,
  putPagePinLast,
} from "./support/pins-many.ts";

// The sidebar marks one item as the place the person is at (UX §4.3), also when that place is pinned (CFG-05) and on every
// page inside a project, wide and narrowed to icons.

test.use({ preparation: { run: prepareReach } });

test("cfg_05 a pinned project that is open is marked once", async ({ page, server }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await pinWebProject(page, server);
  await page.goto(projectAddress(project.shortName));
  await expect(pinned(page).getByRole("link", { name: project.name })).toBeVisible();
  await expectOneCurrent(page, projectAddress(project.shortName), { narrowsItself: false });
});

test("cfg_05 a pinned page that is open is marked once, as its pin", async ({ page, server }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await pinProjectPage(page, server, addresses.handbook);
  const address = documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name);
  await expectOneCurrent(page, address, { narrowsItself: true });
});

test("cfg_05 a page that is not pinned is marked once, as its project", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await expectOneCurrent(
    page,
    documentAddress(DOCUMENTS_PROJECT, addresses.payroll, payroll.name),
    {
      narrowsItself: true,
    },
  );
});

test("cfg_05 the issues of a project are marked once", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await expectOneCurrent(page, projectPageAddress(projectPages.issues, DOCUMENTS_PROJECT), {
    narrowsItself: false,
  });
});

test("cfg_05 the settings of a project are marked once", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await expectOneCurrent(page, projectPageAddress(projectPages.settings, DOCUMENTS_PROJECT), {
    narrowsItself: false,
  });
});

test("cfg_05 a page whose pin is folded away is marked once, as its project", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  await pinProjects(page, 24, "FOLD", server);
  await pinProjectPage(page, server, addresses.handbook);
  await putPagePinLast(page, server, addresses.handbook);
  const address = documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name);
  await expectFoldedPinPageMarked(page, address);
});

test("cfg_05 the drawer of a tablet marks a pinned page once, as its pin", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) !== "tablet", "only a tablet has the wide menu on a documents page");
  await signIn(page, ada);
  await pinProjectPage(page, server, addresses.handbook);
  await expectOneCurrentInDrawer(
    page,
    documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name),
  );
});

test("cfg_05 the drawer of a tablet marks a page that is not pinned once, as the Documents", async ({
  page,
}) => {
  test.skip(layoutOf(page) !== "tablet", "only a tablet has the wide menu on a documents page");
  await signIn(page, ada);
  await expectOneCurrentInDrawer(
    page,
    documentAddress(DOCUMENTS_PROJECT, addresses.payroll, payroll.name),
  );
});
