import { prepareDocumentsCrowd } from "../support/crowd-documents.ts";
import {
  aFolderDeletedWhileAPageInItIsEdited,
  aRestrictionUnderLoadLeaksNothing,
  twoPeopleLockOneFile,
} from "../support/crowd-documents-more.ts";
import { aRestoreWhileSomebodyEdits, tenPeopleOnPages } from "../support/crowd-documents-pages.ts";
import { test } from "../support/fixtures.ts";

// Ten people on documents at the same time (architecture §11, "Ten people on documents", DOC-02,
// DOC-03, DOC-07, DOC-08, TEST-CONCURRENT): two people on one page and the ten on one page while
// it moves; a restore while somebody edits; two people lock one file while new versions are
// uploaded; a folder is deleted while a page in it is edited; and a folder is restricted while
// people read it. No text is lost. The rules of the run are judged by `bb-load-check`
// (crates/bb-load-check/src/documents.rs) and the tests of the server of the same names, on both
// databases; the browsers here show what a person sees of it.

test.use({ preparation: { run: prepareDocumentsCrowd } });
test.describe.configure({ mode: "serial" });

test("doc_07_ten_people_on_pages_lose_no_text", async ({ browser, server, viewport, hasTouch }) => {
  await tenPeopleOnPages(browser, server, { viewport, hasTouch });
});

test("doc_02_a_restore_while_somebody_edits_asks_compare_and_save", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aRestoreWhileSomebodyEdits(browser, server, { viewport, hasTouch });
});

test("doc_07_two_people_locking_one_file_get_one_lock", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await twoPeopleLockOneFile(browser, server, { viewport, hasTouch });
});

test("doc_08_a_folder_deleted_while_a_page_in_it_is_edited_keeps_the_text_as_a_draft", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aFolderDeletedWhileAPageInItIsEdited(browser, server, { viewport, hasTouch });
});

test("doc_03_a_restriction_set_under_load_leaks_nothing", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aRestrictionUnderLoadLeaksNothing(browser, server, { viewport, hasTouch });
});
