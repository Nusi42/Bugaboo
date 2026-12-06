//! *Search documents* over HTTP on SQLite and PostgreSQL (DOC-05, ADR-0016, amendment 2026-12-04):
//! words inside a PDF and a text file, read by the child of the previews; only the newest version;
//! nothing from a file that waits for its virus check or is held back; nothing from a document the
//! reader may not see; the same hits in the same order on both databases; Quick search by names;
//! and a page of forty hits that runs as many statements as a page of five (PERF-N1).

use std::collections::BTreeSet;

use bb_app::context::Clock as _;
use bb_core::settings::AGENTS_ENABLED;
use bb_files::fixtures::text_pdf;
use bb_policy::StartingRole;
use bb_testing::clamd::{FakeClamd, TEST_HARMFUL};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::Value;

use super::ai_mcp_rig::an_agent_with_a_key;
use super::documents_http::{ADA_EDITOR, created, documents, lock, save, token_of, upload};
use super::documents_restricted_http::restrict;
use super::documents_restricted_property::{Forest, rig_for_many_requests, seen};
use super::files_http::run_jobs;
use super::files_http_check::{AFTER_THE_START, check_on, set_check};
use super::http::{Browser, called, rig_and_app};
use super::issues_site::{Site, key_of, ok, text_in};
use super::perf_queries::{Counter, LIST_AT_MOST, assert_as_many_statements, five_and_forty};

/// The route of the search.
const SEARCH: &str = "/api/v1/search/documents";

/// The address of a search for `words`, with more of the query after it (`&project=…`).
fn search_path(words: &str, more: &str) -> String {
    format!("{SEARCH}?q={}{more}", words.replace(' ', "%20"))
}

/// The hits of a search: each its name, where it was found and its piece of text.
async fn hits(browser: &mut Browser, words: &str, more: &str) -> Result<Vec<Value>, Failure> {
    let found = browser.send("GET", &search_path(words, more), None).await?;
    Ok(ok(&found)?["items"].as_array().cloned().unwrap_or_default())
}

/// The names of the hits, in their order.
async fn names(browser: &mut Browser, words: &str, more: &str) -> Result<Vec<String>, Failure> {
    Ok(hits(browser, words, more)
        .await?
        .iter()
        .filter_map(|hit| hit["name"].as_str().map(str::to_owned))
        .collect())
}

/// The names of the hits, sorted: where the order is not what a test is about.
async fn sorted_names(
    browser: &mut Browser,
    words: &str,
    more: &str,
) -> Result<Vec<String>, Failure> {
    let mut found = names(browser, words, more).await?;
    found.sort();
    Ok(found)
}

/// Uploads a file to the top of the documents of a project and runs the jobs that read its text;
/// its address.
async fn uploaded(
    browser: &mut Browser,
    rig: &super::rig::Rig,
    project: &str,
    (name, bytes): (&str, &[u8]),
) -> Result<String, Failure> {
    let file = upload(browser, project, ("folder", None), name, bytes, None).await?;
    let id = text_in(ok(&file)?, "id")?;
    run_jobs(rig).await?;
    Ok(id)
}

/// Saves a new text of a page under its edit lock.
async fn saved(
    browser: &mut Browser,
    project: &str,
    page: &Value,
    (version, text): (i64, &str),
) -> Result<(), Failure> {
    let (id, record) = (text_in(page, "id")?, text_in(page, "record_id")?);
    let token = token_of(&lock(browser, &record, ADA_EDITOR).await?)?;
    ok(&save(browser, project, &id, (version, &token), text, None).await?)?;
    Ok(())
}

#[tokio::test]
async fn doc_05_a_word_inside_a_pdf_is_found() -> TestResult {
    each_database("doc_05_pdf", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let pdf = text_pdf(&["Wireframes of the login", "Zephyrus colours"]);
        uploaded(&mut ada, &rig, &site.acme, ("wireframes.pdf", &pdf)).await?;
        let found = hits(&mut ada, "zephyrus", "").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["name"], "wireframes.pdf");
        assert_eq!(found[0]["kind"], "file");
        assert_eq!(found[0]["found_in"], "file");
        assert_eq!(
            found[0]["piece"],
            "wireframes of the login zephyrus colours"
        );
        assert_eq!(found[0]["project"]["short_name"], "ACME");
        assert!(found[0]["path"].as_array().is_some_and(Vec::is_empty));
        // A word that starts another, and two words in one text.
        assert_eq!(names(&mut ada, "zeph*", "").await?, ["wireframes.pdf"]);
        assert_eq!(
            names(&mut ada, "login colours", "").await?,
            ["wireframes.pdf"]
        );
        assert!(names(&mut ada, "login nowhere", "").await?.is_empty());
        // The words are judged as the words of a `contains` of the search language.
        for (words, key) in [
            ("w*", "search.mistake.prefix-too-short"),
            ("a b c d e f g h i j k", "search.mistake.too-many-words"),
        ] {
            let refused = ada.send("GET", &search_path(words, ""), None).await?;
            assert_eq!(refused.body["code"], "search.invalid", "{}", refused.body);
            assert_eq!(refused.body["mistakes"][0]["key"], key, "{}", refused.body);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_word_inside_a_text_file_is_found() -> TestResult {
    each_database("doc_05_text_file", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let folder = created(&mut ada, &site.acme, "folder", "Specs", None).await?;
        let folder_id = text_in(&folder, "id")?;
        let file = upload(
            &mut ada,
            &site.acme,
            ("folder", Some(&folder_id)),
            "notes.txt",
            "Größe der Kacheln: Quokka".as_bytes(),
            None,
        )
        .await?;
        ok(&file)?;
        run_jobs(&rig).await?;
        let found = hits(&mut ada, "quokka", "").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["found_in"], "file");
        assert_eq!(found[0]["path"][0]["name"], "Specs");
        assert_eq!(found[0]["path"][0]["id"], folder["id"]);
        assert_eq!(names(&mut ada, "größe", "").await?, ["notes.txt"]);
        // The search of one project finds it too.
        let acme = format!("&project={}", site.acme);
        assert_eq!(names(&mut ada, "quokka", &acme).await?, ["notes.txt"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_the_text_of_one_content_is_kept_once_for_every_document_of_it() -> TestResult {
    each_database("doc_05_one_content", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let bytes = b"the same capybara notes";
        uploaded(&mut ada, &rig, acme, ("first.txt", bytes)).await?;
        uploaded(&mut ada, &rig, acme, ("second.txt", bytes)).await?;
        assert_eq!(
            sorted_names(&mut ada, "capybara", "").await?,
            ["first.txt", "second.txt"]
        );
        assert_eq!(rig.database.file_text_rows().await?, (1, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_the_piece_of_a_long_text_is_cut_around_its_word() -> TestResult {
    each_database("doc_05_long_text", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        // A text of nearly 1 MiB, the most of a file that is read, with the word far inside it,
        // where the index still keeps the words of one text.
        let mut text = String::new();
        let mut number = 0_u32;
        while text.len() < 1_000_000 {
            if number == 40_000 {
                text.push_str("before the needle after ");
            }
            text.push_str("word");
            text.push_str(&number.to_string());
            text.push(' ');
            number += 1;
        }
        uploaded(&mut ada, &rig, &site.acme, ("long.txt", text.as_bytes())).await?;
        let found = hits(&mut ada, "needle", "").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        let piece = found[0]["piece"].as_str().ok_or("no piece")?;
        assert!(
            piece.contains("before the needle after word40000"),
            "{piece}"
        );
        assert!(piece.split(' ').count() <= 16, "{piece}");
        // A word the edge of the part read cut in two is left out.
        assert!(
            piece.split(' ').all(|word| word.starts_with("word")
                || ["before", "the", "needle", "after"].contains(&word)),
            "{piece}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_text_whose_letters_grow_when_lowered_is_still_kept() -> TestResult {
    each_database("doc_05_growing_letters", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        // Nearly 1 MiB of different words whose `İ` of two bytes is lowered to three: prepared, it
        // would pass the most PostgreSQL keeps in one vector of words.
        let mut text = String::from("alpaca ");
        let mut number = 0_u32;
        while text.len() < 1_000_000 {
            text.push('İ');
            text.push_str(&number.to_string());
            text.push(' ');
            number += 1;
        }
        text.push_str("llama");
        uploaded(&mut ada, &rig, &site.acme, ("grown.txt", text.as_bytes())).await?;
        assert_eq!(names(&mut ada, "alpaca", "").await?, ["grown.txt"]);
        // The words past the most one text keeps are not in the index; the text is.
        assert!(names(&mut ada, "llama", "").await?.is_empty());
        assert_eq!(rig.database.file_text_rows().await?, (1, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_file_stored_before_its_text_was_read_is_read_at_the_rebuild() -> TestResult {
    each_database("doc_05_backfill", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        uploaded(&mut ada, &rig, &site.acme, ("old.txt", b"an old wombat")).await?;
        // As on a server whose files were stored before their text was read for search.
        rig.database.forget_file_texts_for_tests().await?;
        assert!(names(&mut ada, "wombat", "").await?.is_empty());
        let rebuilt = rig
            .services
            .ctx(bb_app::auth::RequestInfo::default())
            .rebuild_text_index()
            .await?;
        assert_eq!(rebuilt.documents, 1);
        run_jobs(&rig).await?;
        assert_eq!(names(&mut ada, "wombat", "").await?, ["old.txt"]);
        // `bugaboo search-index rebuild` queues them the same way.
        rig.database.forget_file_texts_for_tests().await?;
        crate::cli::search_index::rebuild_index(&rig.storage, rig.clock.now()).await?;
        assert!(names(&mut ada, "wombat", "").await?.is_empty());
        run_jobs(&rig).await?;
        assert_eq!(names(&mut ada, "wombat", "").await?, ["old.txt"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_only_the_newest_version_is_searched() -> TestResult {
    each_database("doc_05_newest", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let page = created(&mut ada, acme, "page", "Runbook", None).await?;
        saved(&mut ada, acme, &page, (1, "Restart the **ocelot** service")).await?;
        run_jobs(&rig).await?;
        let found = hits(&mut ada, "ocelot", "").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["found_in"], "page");
        assert_eq!(found[0]["piece"], "restart the ocelot service");
        saved(&mut ada, acme, &page, (2, "Restart the lynx service")).await?;
        let file_id = uploaded(&mut ada, &rig, acme, ("plan.txt", b"first narwhal")).await?;
        assert_eq!(names(&mut ada, "narwhal", "").await?, ["plan.txt"]);
        let again = upload(
            &mut ada,
            acme,
            ("document", Some(&file_id)),
            "plan.txt",
            b"second walrus",
            None,
        )
        .await?;
        ok(&again)?;
        run_jobs(&rig).await?;
        assert!(names(&mut ada, "ocelot", "").await?.is_empty());
        assert_eq!(names(&mut ada, "lynx", "").await?, ["Runbook"]);
        assert!(names(&mut ada, "narwhal", "").await?.is_empty());
        assert_eq!(names(&mut ada, "walrus", "").await?, ["plan.txt"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_file_waiting_for_its_check_or_held_back_is_not_read() -> TestResult {
    each_database("doc_05_checked", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        fake.behave(bb_testing::clamd::Behaviour::Hang);
        upload(
            &mut ada,
            acme,
            ("folder", None),
            "wait.txt",
            b"pangolin",
            None,
        )
        .await?;
        run_jobs(&rig).await?;
        assert!(names(&mut ada, "pangolin", "").await?.is_empty());
        // Held back: never read, its name is still found.
        upload(
            &mut ada,
            acme,
            ("folder", None),
            "bad.txt",
            TEST_HARMFUL.as_bytes(),
            None,
        )
        .await?;
        fake.behave(bb_testing::clamd::Behaviour::Answer);
        rig.clock.advance(60);
        run_jobs(&rig).await?;
        // No word of the stand-in is found: the one text read is the waiting file's, found clean
        // in the same round.
        assert!(names(&mut ada, "eicar", "").await?.is_empty());
        assert_eq!(rig.database.file_text_rows().await?, (1, 1));
        assert_eq!(names(&mut ada, "bad", "&names=true").await?, ["bad.txt"]);
        // The waiting file was found clean meanwhile and is read now.
        assert_eq!(names(&mut ada, "pangolin", "").await?, ["wait.txt"]);
        // A file let through when the check is switched off is read then.
        fake.behave(bb_testing::clamd::Behaviour::Hang);
        upload(
            &mut ada,
            acme,
            ("folder", None),
            "through.txt",
            b"otter",
            None,
        )
        .await?;
        run_jobs(&rig).await?;
        assert!(names(&mut ada, "otter", "").await?.is_empty());
        let off = set_check(&mut ada, "", Some(1)).await?;
        ok(&off)?;
        run_jobs(&rig).await?;
        assert_eq!(names(&mut ada, "otter", "").await?, ["through.txt"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_file_held_back_after_its_text_was_read_is_found_no_more() -> TestResult {
    each_database("doc_05_held_back_later", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        // Unchecked: the check is off, so the text is read and found.
        let bytes = format!("{TEST_HARMFUL} quetzal");
        uploaded(&mut ada, &rig, acme, ("late.txt", bytes.as_bytes())).await?;
        assert_eq!(names(&mut ada, "quetzal", "").await?, ["late.txt"]);
        assert_eq!(rig.database.file_text_rows().await?, (1, 1));
        // The check is switched on, and its round of the files stored before holds it back.
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        rig.clock.advance(AFTER_THE_START);
        run_jobs(&rig).await?;
        assert!(names(&mut ada, "quetzal", "").await?.is_empty());
        assert!(names(&mut ada, "eicar", "").await?.is_empty());
        assert_eq!(rig.database.file_text_rows().await?, (0, 0));
        // Its name is no text of the file: it is still found, with no piece of the file.
        let found = hits(&mut ada, "late", "").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["found_in"], "name");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_the_same_documents_in_the_same_order_on_both_databases() -> TestResult {
    each_database("doc_05_order", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        // Made one after the other, so each is newer than the one before.
        let older = created(&mut ada, acme, "page", "Old notes", None).await?;
        saved(&mut ada, acme, &older, (1, "about the beacon")).await?;
        rig.clock.advance(1);
        created(&mut ada, acme, "folder", "Beacon", None).await?;
        rig.clock.advance(1);
        let newer = created(&mut ada, acme, "page", "New notes", None).await?;
        saved(&mut ada, acme, &newer, (1, "the beacon again")).await?;
        rig.clock.advance(1);
        created(&mut ada, acme, "page", "Beacon plan", None).await?;
        run_jobs(&rig).await?;
        // Names first, the newest first among them; then the newest change.
        let expected = ["Beacon plan", "Beacon", "New notes", "Old notes"];
        assert_eq!(names(&mut ada, "beacon", "").await?, expected);
        // A page at a time gives the same, and no page has a total.
        let first = ada
            .send("GET", &search_path("beacon", "&limit=1"), None)
            .await?;
        assert!(ok(&first)?.get("total").is_none(), "no total");
        let paged = paged_names(&mut ada, "beacon").await?;
        assert_eq!(paged, expected);
        Ok(())
    })
    .await
}

/// Every hit of a search, a page of one at a time, by the cursors of the pages.
async fn paged_names(browser: &mut Browser, words: &str) -> Result<Vec<String>, Failure> {
    let mut paged = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let more = cursor
            .as_ref()
            .map_or("&limit=1".to_owned(), |at| format!("&limit=1&cursor={at}"));
        let page = browser
            .send("GET", &search_path(words, &more), None)
            .await?;
        let page = ok(&page)?.clone();
        paged.extend(
            page["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|hit| hit["name"].as_str().map(str::to_owned)),
        );
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => return Ok(paged),
        }
    }
}

#[tokio::test]
async fn doc_05_a_folder_and_a_document_changed_at_the_same_moment_keep_one_order() -> TestResult {
    each_database("doc_05_same_moment", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        // The clock of the tests stands still: all of them change at the same moment.
        for (kind, name) in [
            ("folder", "Kiwi"),
            ("page", "Kiwi notes"),
            ("folder", "Kiwi old"),
            ("page", "Kiwi plan"),
        ] {
            created(&mut ada, &site.acme, kind, name, None).await?;
        }
        run_jobs(&rig).await?;
        let whole = names(&mut ada, "kiwi", "").await?;
        assert_eq!(whole.len(), 4, "{whole:?}");
        // The ID decides between them, across folders and documents alike, page after page.
        assert_eq!(paged_names(&mut ada, "kiwi").await?, whole);
        assert_eq!(names(&mut ada, "kiwi", "").await?, whole);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_quick_search_finds_a_document_by_its_name() -> TestResult {
    each_database("doc_05_quick", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let page = created(&mut ada, acme, "page", "Login flow", None).await?;
        saved(&mut ada, acme, &page, (1, "Steps of the signin")).await?;
        created(&mut ada, acme, "page", "Release checklist", None).await?;
        run_jobs(&rig).await?;
        let found = hits(&mut ada, "login", "&names=true").await?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["name"], "Login flow");
        assert_eq!(found[0]["found_in"], "name");
        assert_eq!(
            names(&mut ada, "log*", "&names=true").await?,
            ["Login flow"]
        );
        // A word only in the page is not a name.
        assert!(names(&mut ada, "signin", "&names=true").await?.is_empty());
        assert_eq!(names(&mut ada, "signin", "").await?, ["Login flow"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_hit_never_comes_from_a_restricted_or_hidden_document() -> TestResult {
    each_database("doc_05_restricted_property", async |db| {
        let (rig, app) = rig_for_many_requests(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let mut forest = Forest::start(&site).await?;
        for round in 0..forest.cases.len() {
            let (project, nodes, ids) = forest.grow((&site, &mut ada), round).await?;
            run_jobs(&rig).await?;
            let within = format!("&project={project}&limit=100");
            // Every node is called `Node <number>`: Ada, who sees everything, finds them all.
            let everything = hits(&mut ada, "node", &within).await?;
            assert_eq!(everything.len(), nodes.len(), "{everything:?}");
            for reader in &mut forest.readers {
                let hidden: BTreeSet<&str> = ids
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| !seen(&nodes, *at, &reader.groups))
                    .map(|(_, id)| id.as_str())
                    .collect();
                // The answer for the tree with the hidden nodes taken out: the same hits in the same
                // order with the same paths, and none of a hidden one.
                let expected: Vec<Value> = everything
                    .iter()
                    .filter(|hit| !hit["id"].as_str().is_some_and(|id| hidden.contains(id)))
                    .cloned()
                    .collect();
                for words in ["node", "node 1", "txt"] {
                    let wanted: Vec<Value> = if words == "node" {
                        expected.clone()
                    } else {
                        hits(&mut ada, words, &within)
                            .await?
                            .into_iter()
                            .filter(|hit| !hit["id"].as_str().is_some_and(|id| hidden.contains(id)))
                            .collect()
                    };
                    assert_eq!(
                        hits(&mut reader.browser, words, &within).await?,
                        wanted,
                        "{words:?} for {:?} in {nodes:?}",
                        reader.groups
                    );
                }
                let quick =
                    hits(&mut reader.browser, "node", &format!("{within}&names=true")).await?;
                assert_eq!(
                    quick.len(),
                    expected.len(),
                    "Quick search for {:?}",
                    reader.groups
                );
            }
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_an_agent_never_finds_a_folder_kept_from_ai() -> TestResult {
    each_database("doc_05_kept_from_ai", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        rig.set_organization_switch(AGENTS_ENABLED.definition().key(), true)
            .await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let handbook = created(&mut ada, acme, "folder", "Handbook", None).await?;
        let handbook_id = text_in(&handbook, "id")?;
        created(&mut ada, acme, "page", "Handbook pages", Some(&handbook_id)).await?;
        created(&mut ada, acme, "page", "Open handbook", None).await?;
        let version = handbook["version"].as_i64().ok_or("no version")?;
        ok(&restrict(&mut ada, acme, &handbook_id, version, &[design], true).await?)?;
        run_jobs(&rig).await?;
        assert_eq!(
            sorted_names(&mut ada, "handbook", "").await?,
            ["Handbook", "Handbook pages", "Open handbook"]
        );
        // An agent of Ada's reads with her rights, and never what a folder kept from AI holds.
        let issue = key_of(&site.create(&mut ada, "Write the handbook").await?)?;
        let (_, secret) = an_agent_with_a_key(&mut ada, "Reader", Some(&issue)).await?;
        let mut agent = Browser::new(&app, &called());
        agent.set_header("authorization", &format!("Bearer {secret}"));
        assert_eq!(names(&mut agent, "handbook", "").await?, ["Open handbook"]);
        let within = format!("&project={acme}");
        assert_eq!(
            names(&mut agent, "handbook", &within).await?,
            ["Open handbook"]
        );
        Ok(())
    })
    .await
}

/// Makes a project with three pages called `Zebra notes …` and, when `restricted`, a folder
/// restricted to `group`.
async fn zebra_project(
    ada: &mut Browser,
    number: usize,
    (restricted, group): (bool, bb_core::id::GroupId),
) -> Result<(), Failure> {
    let made = ada
        .send(
            "POST",
            super::issues_site::PROJECTS,
            Some(serde_json::json!({"short_name": format!("Z{number}"), "name": format!("Zoo {number}")})),
        )
        .await?;
    let project = text_in(ok(&made)?, "id")?;
    for page in 1..=3 {
        created(ada, &project, "page", &format!("Zebra notes {page}"), None).await?;
    }
    if restricted {
        let folder = created(ada, &project, "folder", "Zebra secrets", None).await?;
        let id = text_in(&folder, "id")?;
        let version = folder["version"].as_i64().ok_or("no version")?;
        ok(&restrict(ada, &project, &id, version, &[group], false).await?)?;
    }
    Ok(())
}

#[tokio::test]
async fn perf_05_a_search_over_ten_projects_runs_as_many_statements_as_over_two() -> TestResult {
    each_database("doc_05_perf_projects", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let group = site.org.group("Keepers").await?;
        site.org.add_to_group(group, site.org.admin.id).await?;
        let (mut bob, _) = site.person(StartingRole::TeamMember, "bob").await?;
        let count = async |bob: &mut Browser| -> Result<usize, Failure> {
            let path = search_path("zebra", "&limit=5");
            ok(&bob.send("GET", &path, None).await?)?;
            let mut counter = Counter::on(&rig.database);
            let page = ok(&bob.send("GET", &path, None).await?)?.clone();
            let ran = counter.take();
            // A full page of what Bob sees, more after it, and nothing of a folder kept from him.
            let names: Vec<&str> = page["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|hit| hit["name"].as_str())
                .collect();
            assert_eq!(names.len(), 5, "{names:?}");
            assert!(
                names.iter().all(|name| name.starts_with("Zebra notes")),
                "{names:?}"
            );
            assert!(page["next_cursor"].is_string(), "{page}");
            Ok(ran)
        };
        for number in 0..2 {
            zebra_project(&mut ada, number, (number == 0, group)).await?;
        }
        run_jobs(&rig).await?;
        let over_two = count(&mut bob).await?;
        for number in 2..10 {
            zebra_project(&mut ada, number, (number % 3 == 0, group)).await?;
        }
        run_jobs(&rig).await?;
        let over_ten = count(&mut bob).await?;
        assert_as_many_statements(
            over_two,
            over_ten,
            LIST_AT_MOST,
            "a search over more projects",
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_05_a_hit_never_comes_from_the_trash_or_a_project_kept_from_the_reader() -> TestResult {
    each_database("doc_05_hidden", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let other = ok(&ada
            .send(
                "POST",
                super::issues_site::PROJECTS,
                Some(serde_json::json!({"short_name": "HIDE", "name": "Secret"})),
            )
            .await?)?
        .clone();
        let secret = text_in(&other, "id")?;
        let seen = created(&mut ada, acme, "page", "Seen axolotl", None).await?;
        created(&mut ada, &secret, "page", "Hidden axolotl", None).await?;
        let trashed = created(&mut ada, acme, "page", "Trashed axolotl", None).await?;
        let folder = created(&mut ada, acme, "folder", "Old", None).await?;
        let folder_id = text_in(&folder, "id")?;
        created(&mut ada, acme, "page", "Inside axolotl", Some(&folder_id)).await?;
        for id in [text_in(&trashed, "id")?, folder_id.clone()] {
            let deleted = ada
                .send("DELETE", &format!("{}/{id}", documents(acme)), None)
                .await?;
            ok(&deleted)?;
        }
        run_jobs(&rig).await?;
        // Ada sees both projects; nothing in the trash.
        assert_eq!(
            sorted_names(&mut ada, "axolotl", "").await?,
            ["Hidden axolotl", "Seen axolotl"]
        );
        // Bob is a Viewer of ACME only: the other project tells him nothing, by name or by count.
        let (mut bob, _) = site.person_in_acme(StartingRole::Viewer, "bob").await?;
        assert_eq!(names(&mut bob, "axolotl", "").await?, ["Seen axolotl"]);
        assert_eq!(
            names(&mut bob, "hidden", "&names=true").await?,
            Vec::<String>::new()
        );
        let refused = bob
            .send(
                "GET",
                &search_path("axolotl", &format!("&project={secret}")),
                None,
            )
            .await?;
        assert_eq!(
            refused.status,
            axum::http::StatusCode::NOT_FOUND,
            "{}",
            refused.body
        );
        // A folder that comes back brings its pages back into the search.
        let restored = ada
            .send(
                "POST",
                &format!("{}/{folder_id}/restore", documents(acme)),
                None,
            )
            .await?;
        ok(&restored)?;
        run_jobs(&rig).await?;
        assert_eq!(
            sorted_names(&mut bob, "axolotl", "").await?,
            ["Inside axolotl", "Seen axolotl"]
        );
        assert_eq!(text_in(&seen, "kind")?, "page");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_05_a_page_of_forty_documents_found_runs_as_many_statements_as_five() -> TestResult {
    each_database("doc_05_perf", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let folder = created(&mut ada, &site.acme, "folder", "Many", None).await?;
        let folder_id = text_in(&folder, "id")?;
        for number in 0..45 {
            created(
                &mut ada,
                &site.acme,
                "page",
                &format!("Gecko {number}"),
                Some(&folder_id),
            )
            .await?;
        }
        run_jobs(&rig).await?;
        let (on_five, on_forty) = five_and_forty(&mut ada, &rig.database, |limit| {
            format!("{}&limit={limit}", search_path("gecko", ""))
        })
        .await?;
        assert_as_many_statements(on_five, on_forty, LIST_AT_MOST, "a page of documents found");
        Ok(())
    })
    .await
}
