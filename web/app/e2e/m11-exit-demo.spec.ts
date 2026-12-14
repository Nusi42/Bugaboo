import { theAssistantAnswersFromTheHandbook } from "./support/demo-m11-assistant.ts";
import { putTheTimersAway, STEP_TIMEOUT_MS } from "./support/demo-m11-common.ts";
import {
  benAndLeaEditOnePage,
  leaComparesTwoVersionsAndRestoresOne,
} from "./support/demo-m11-editing.ts";
import {
  aFileWaitsForItsVirusCheck,
  anaFindsTextInsideAPdf,
  leaLocksAFile,
  theFilesLiveInS3CompatibleStorage,
} from "./support/demo-m11-files.ts";
import {
  benSeesNoChipForAHiddenIssue,
  leaWritesAPageThatMentionsIssues,
} from "./support/demo-m11-pages.ts";
import { aDeletedFolderComesBack, anaReachesHerDocumentsFast } from "./support/demo-m11-reach.ts";
import { test } from "./support/fixtures.ts";

// The exit demo of M11 (docs/04-milestones.md, broken into steps in docs/milestones/M11/README.md) on
// the sample organization, as it can be repeated by hand with `cargo xtask dev --sample`: a page that
// names issues, as Lea writes it and as Ben reads it; two people on one page; compare and restore; the
// lock of a file; a word inside a PDF; the virus check; S3-compatible storage; the assistant on the
// handbook; the trash; and the ways back to a page. Every step is good in the four themes on a phone
// and on a computer, and with `BB_SCREENSHOT_DIR` set the same run takes the pictures
// (`<folder>/M11/exit-demo/<step>-<phone|computer>-<theme>.png`).
//
// Step 3 is Ben's and Lea's, not Ana's as the plan of the milestone wrote: in the sample Ana is a
// Contributor on *Website* through the group *External*, who sees documents but changes none, and the
// earlier demos rely on that role; for the same reason Lea, not Ana, has the assistant write the page
// of step 9. Step 1 writes a page of its own (*Password reset*): *Login flow* of the sample is the
// page with seven versions that steps 2 and 4 need. The sample left the wireframes locked by Lea, so
// in step 5 she lets go and locks them again. The server of the browser tests has no scanner and keeps
// its files on this computer: steps 7 and 8 show what the server answers with the scanner of the tests
// and on S3-compatible storage, which `exit_demo_m11.rs` and `exit_demo_m11_store.rs` of `bb-server`
// prove (see `demo-m11-files.ts`).

test.use({ sample: true, preparation: { run: putTheTimersAway } });
// A step signs in, works and takes its pictures in four themes; a step builds on the one before.
test.describe.configure({ mode: "serial", timeout: STEP_TIMEOUT_MS });

test("1. Lea writes a page that mentions issues", async ({ page }) => {
  await leaWritesAPageThatMentionsIssues(page);
});

test("2. Ben sees no chip for an issue he may not see", async ({ page, server }) => {
  await benSeesNoChipForAHiddenIssue(page, server);
});

test("3. Ana and Lea edit one page", async ({ page, browser, server }) => {
  await benAndLeaEditOnePage(page, browser, server);
});

test("4. Lea compares two versions and restores one", async ({ page, server }) => {
  await leaComparesTwoVersionsAndRestoresOne(page, server);
});

test("5. Lea locks a file", async ({ page, browser, server }) => {
  await leaLocksAFile(page, browser, server);
});

test("6. Ana finds text inside a PDF", async ({ page }) => {
  await anaFindsTextInsideAPdf(page);
});

test("7. A file waits for its virus check", async ({ page, server }) => {
  await aFileWaitsForItsVirusCheck(page, server);
});

test("8. The files live in S3-compatible storage", async ({ page, server }) => {
  await theFilesLiveInS3CompatibleStorage(page, server);
});

test("9. The assistant answers from the handbook", async ({ page, server }) => {
  await theAssistantAnswersFromTheHandbook(page, server);
});

test("10. A deleted folder comes back", async ({ page }) => {
  await aDeletedFolderComesBack(page);
});

test("11. Ana reaches her documents fast", async ({ page, server }) => {
  await anaReachesHerDocumentsFast(page, server);
});
