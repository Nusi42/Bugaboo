import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { addresses, handbook, payroll, prepareReach } from "./support/documents-reach-scene.ts";
import { test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectOneCurrentInDrawer, pinProjectPage } from "./support/pins-many.ts";

// On a tablet the menu is a drawer, wide, also on a documents page: it marks one item there (UX §4.3, CFG-05).

test.use({ preparation: { run: prepareReach } });

test("cfg_05 the drawer of a tablet marks a pinned page once, as its pin", async ({
  page,
  server,
}) => {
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
  await signIn(page, ada);
  await expectOneCurrentInDrawer(
    page,
    documentAddress(DOCUMENTS_PROJECT, addresses.payroll, payroll.name),
  );
});
