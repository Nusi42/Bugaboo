//! The versions of documents compared, restored and deleted over HTTP on SQLite and PostgreSQL
//! (DOC-02, DOC-07, ADR-0051, decision 4): *Compare* gives two versions side by side, *Restore*
//! makes a new version and loses nothing, a save after a restore is stale (*Compare and save*), and
//! *Delete this version* needs *Manage versions*, never takes the newest, and takes what the version
//! held out of the history with nothing of it in the security log.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_core::event::{EntityRef, RecordKind};
use bb_core::id::EntityId;
use bb_core::sign_in::SecurityAction;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::documents_http::{
    ADA_EDITOR, BOB_EDITOR, LOCKS, change, created, documents, get, lock, save, token_of, upload,
    versions,
};
use super::files_http::run_jobs;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, ok, text_in};

/// Two versions of a document by their numbers; the answer.
async fn compare(
    browser: &mut Browser,
    project: &str,
    id: &str,
    (from, to): (i64, i64),
) -> Result<Reply, Failure> {
    browser
        .send(
            "GET",
            &format!("{}/{id}/compare?from={from}&to={to}", documents(project)),
            None,
        )
        .await
}

/// Restores the version `number`; the answer.
pub(super) async fn restore(
    browser: &mut Browser,
    project: &str,
    id: &str,
    number: i64,
    body: Value,
) -> Result<Reply, Failure> {
    browser
        .send(
            "POST",
            &format!("{}/{id}/versions/{number}/restore", documents(project)),
            Some(body),
        )
        .await
}

/// Deletes the version `number` for good; the answer.
async fn delete_version(
    browser: &mut Browser,
    project: &str,
    id: &str,
    number: i64,
) -> Result<Reply, Failure> {
    browser
        .send(
            "DELETE",
            &format!("{}/{id}/versions/{number}", documents(project)),
            None,
        )
        .await
}

/// Gives up the edit lock of a page.
pub(super) async fn release(
    browser: &mut Browser,
    record: &str,
    token: &str,
) -> Result<(), Failure> {
    let reply = browser
        .send(
            "POST",
            &format!("{LOCKS}/let-go"),
            Some(json!({
                "target": {"record": {"kind": "document", "id": record}, "part": "page"},
                "lock_token": token,
            })),
        )
        .await?;
    assert!(reply.status.is_success(), "{}", reply.body);
    Ok(())
}

/// A page saved three times by `browser`: version 1 empty, then the texts; its address and record.
pub(super) async fn page_with(
    browser: &mut Browser,
    project: &str,
    texts: &[&str],
) -> Result<(String, String), Failure> {
    let page = created(browser, project, "page", "Login flow", None).await?;
    let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
    for text in texts {
        let token = token_of(&lock(browser, &record, ADA_EDITOR).await?)?;
        let version = ok(&get(browser, project, &id).await?)?["version"]
            .as_i64()
            .ok_or("no version")?;
        ok(&save(
            browser,
            project,
            &id,
            (version, &token),
            text,
            Some("Edited"),
        )
        .await?)?;
        release(browser, &record, &token).await?;
    }
    Ok((id, record))
}

/// The numbers of the versions of a document, newest first.
async fn numbers(browser: &mut Browser, project: &str, id: &str) -> Result<Vec<i64>, Failure> {
    Ok(versions(browser, project, id)
        .await?
        .iter()
        .filter_map(|version| version["number"].as_i64())
        .collect())
}

#[tokio::test]
async fn doc_02_two_page_versions_compare_word_by_word() -> TestResult {
    each_database("doc_02_compare_pages", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (id, _) = page_with(
            &mut ada,
            acme,
            &[
                "People sign in with a password.",
                "People sign in with a passkey first.",
            ],
        )
        .await?;
        assert_eq!(numbers(&mut ada, acme, &id).await?, [3, 2, 1]);
        let compared = compare(&mut ada, acme, &id, (2, 3)).await?;
        let compared = ok(&compared)?;
        assert_eq!(compared["from"]["version"]["number"], 2);
        assert_eq!(compared["from"]["text"], "People sign in with a password.");
        assert_eq!(
            compared["to"]["text"],
            "People sign in with a passkey first."
        );
        assert_eq!(compared["to"]["version"]["author"]["name"], "Ada Admin");
        assert!(compared["to"].get("file").is_none());
        // A number that names no version is not there; somebody who does not see the documents
        // gets nothing.
        let missing = compare(&mut ada, acme, &id, (2, 9)).await?;
        assert_eq!(missing.status, StatusCode::NOT_FOUND);
        let (mut gus, _) = site
            .person_called(StartingRole::Guest, "gus", "Gus Gray")
            .await?;
        let hidden = compare(&mut gus, acme, &id, (2, 3)).await?;
        assert!(!hidden.status.is_success(), "{}", hidden.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_a_file_of_no_words_is_not_said_to_be_plain_text() -> TestResult {
    each_database("doc_02_not_plain_text", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let first = upload(
            &mut ada,
            acme,
            ("folder", None),
            "blob.bin",
            &[0xff, 0xfe, 0x00, 0x01],
            None,
        )
        .await?;
        let id = text_in(ok(&first)?, "id")?;
        run_jobs(&rig).await?;
        let shown = ok(&get(&mut ada, acme, &id).await?)?.clone();
        assert_eq!(shown["file"]["plain_text"], false, "{shown}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_two_file_versions_compare_side_by_side() -> TestResult {
    each_database("doc_02_compare_files", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let first = upload(
            &mut ada,
            acme,
            ("folder", None),
            "notes.txt",
            b"one two",
            None,
        )
        .await?;
        let id = text_in(ok(&first)?, "id")?;
        ok(&upload(
            &mut ada,
            acme,
            ("document", Some(&id)),
            "notes-2.txt",
            b"one two three",
            Some("More"),
        )
        .await?)?;
        run_jobs(&rig).await?;
        let compared = compare(&mut ada, acme, &id, (1, 2)).await?;
        let compared = ok(&compared)?;
        for (side, name, size) in [("from", "notes.txt", 7), ("to", "notes-2.txt", 13)] {
            let file = &compared[side]["file"];
            assert_eq!(file["name"], name, "{compared}");
            assert_eq!(file["size"], size);
            assert!(file["media_type"].is_string());
            // Plain words have no type their content tells, so the server says they are text.
            assert_eq!(file["plain_text"], true, "{compared}");
            assert!(file["download_url"].is_string());
            assert!(compared[side].get("text").is_none());
        }
        assert_eq!(compared["to"]["version"]["note"], "More");
        // The text of a text file is read through its link, as the screen compares its words.
        let url = compared["from"]["file"]["download_url"]
            .as_str()
            .ok_or("no link")?;
        let bytes = ada.send("GET", url, None).await?;
        assert_eq!(bytes.status, StatusCode::OK);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_restore_makes_a_new_version_and_loses_nothing() -> TestResult {
    each_database("doc_02_restore", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (id, record) = page_with(&mut ada, acme, &["Old steps.", "New steps."]).await?;
        let version = ok(&get(&mut ada, acme, &id).await?)?["version"].clone();
        // A page is restored under its edit lock, as a save is.
        let unlocked = restore(&mut ada, acme, &id, 2, json!({"version": version})).await?;
        assert_eq!(
            unlocked.status,
            StatusCode::BAD_REQUEST,
            "{}",
            unlocked.body
        );
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let restored = restore(
            &mut ada,
            acme,
            &id,
            2,
            json!({"version": version, "lock_token": token}),
        )
        .await?;
        let restored = ok(&restored)?;
        assert_eq!(restored["page"]["text"], "Old steps.");
        assert_eq!(restored["note"], "Restored from version 2");
        assert_eq!(numbers(&mut ada, acme, &id).await?, [4, 3, 2, 1]);
        let listed = versions(&mut ada, acme, &id).await?;
        assert_eq!(
            listed[1]["note"], "Edited",
            "the version restored over is kept"
        );
        let compared = compare(&mut ada, acme, &id, (3, 4)).await?;
        assert_eq!(ok(&compared)?["from"]["text"], "New steps.");
        // A file is restored as a new version of the same stored file.
        let first = upload(&mut ada, acme, ("folder", None), "plan.txt", b"first", None).await?;
        let file = text_in(ok(&first)?, "id")?;
        ok(&upload(
            &mut ada,
            acme,
            ("document", Some(&file)),
            "plan.txt",
            b"second",
            None,
        )
        .await?)?;
        let version = ok(&get(&mut ada, acme, &file).await?)?["version"].clone();
        let back = restore(&mut ada, acme, &file, 1, json!({"version": version})).await?;
        let back = ok(&back)?;
        assert_eq!(back["file"]["size"], 5, "{back}");
        assert_eq!(numbers(&mut ada, acme, &file).await?, [3, 2, 1]);
        // On a version looked at before, the restore is stale.
        let stale = restore(&mut ada, acme, &file, 2, json!({"version": version})).await?;
        assert_eq!(stale.code(), "edit.version-changed", "{}", stale.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_save_after_a_restore_gives_compare_and_save() -> TestResult {
    each_database("doc_07_save_after_restore", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::ProjectLead, "bob", "Bob Baker")
            .await?;
        let (id, record) = page_with(&mut ada, acme, &["First.", "Second."]).await?;
        // Ada read the page at its version now; Bob restores version 2 meanwhile.
        let seen = ok(&get(&mut ada, acme, &id).await?)?["version"]
            .as_i64()
            .ok_or("no version")?;
        let bob_token = token_of(&lock(&mut bob, &record, BOB_EDITOR).await?)?;
        ok(&restore(
            &mut bob,
            acme,
            &id,
            2,
            json!({"version": seen, "lock_token": bob_token}),
        )
        .await?)?;
        release(&mut bob, &record, &bob_token).await?;
        // Her save on the version she read is stale, with what *Compare and save* needs.
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let stale = save(&mut ada, acme, &id, (seen, &token), "Ada's text.", None).await?;
        assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
        assert_eq!(stale.code(), "edit.version-changed");
        assert_eq!(
            stale.body["conflict"]["version"],
            seen + 1,
            "{}",
            stale.body
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_delete_this_version_needs_manage_versions_and_never_takes_the_newest() -> TestResult
{
    each_database("doc_02_delete_version", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut tim, _) = site
            .person_called(StartingRole::TeamMember, "tim", "Tim Teller")
            .await?;
        let (mut lea, _) = site
            .person_called(StartingRole::ProjectLead, "lea", "Lea Lind")
            .await?;
        let (id, _) = page_with(&mut ada, acme, &["One.", "Two."]).await?;
        let seen = ok(&get(&mut tim, acme, &id).await?)?.clone();
        assert_eq!(seen["versions"]["may_delete"], false);
        let refused = delete_version(&mut tim, acme, &id, 2).await?;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        let newest = delete_version(&mut lea, acme, &id, 3).await?;
        assert_eq!(newest.code(), "document.version-newest", "{}", newest.body);
        ok(&delete_version(&mut lea, acme, &id, 2).await?)?;
        assert_eq!(numbers(&mut ada, acme, &id).await?, [3, 1]);
        let gone = delete_version(&mut lea, acme, &id, 2).await?;
        assert_eq!(gone.status, StatusCode::NOT_FOUND, "{}", gone.body);
        // A number is never given twice: the next version is 4.
        let (_, record) = (
            id.clone(),
            text_in(ok(&get(&mut ada, acme, &id).await?)?, "record_id")?,
        );
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let version = ok(&get(&mut ada, acme, &id).await?)?["version"]
            .as_i64()
            .ok_or("no version")?;
        ok(&save(&mut ada, acme, &id, (version, &token), "Three.", None).await?)?;
        assert_eq!(numbers(&mut ada, acme, &id).await?, [4, 3, 1]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_a_deleted_version_takes_its_content_out_of_the_events_and_the_log_names_no_content()
-> TestResult {
    each_database("doc_02_deleted_version_events", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let secret = "The password is hunter2.";
        let (id, record) = page_with(&mut ada, acme, &[secret, "Nothing to see."]).await?;
        let first = upload(
            &mut ada,
            acme,
            ("folder", None),
            "shot.png.txt",
            b"secret!",
            Some("The screenshot with the password"),
        )
        .await?;
        let file = text_in(ok(&first)?, "id")?;
        ok(&upload(
            &mut ada,
            acme,
            ("document", Some(&file)),
            "clean.txt",
            b"clean",
            None,
        )
        .await?)?;
        let about = EntityRef {
            kind: RecordKind::Document.into(),
            id: record.parse::<EntityId>()?,
        };
        let holds = |events: &[bb_core::event::DomainEvent]| {
            events.iter().any(|event| {
                serde_json::to_string(&event.changes).is_ok_and(|text| text.contains("hunter2"))
            })
        };
        assert!(holds(&rig.database.events_about(&about, 100).await?));
        ok(&delete_version(&mut ada, acme, &id, 2).await?)?;
        let events = rig.database.events_about(&about, 100).await?;
        assert!(!holds(&events), "the text is still in the history");
        let last = events.last().ok_or("no event")?;
        assert_eq!(
            serde_json::to_value(&last.changes)?[0]["after"],
            json!(2),
            "the deletion names the number"
        );
        // A file's version goes with its change note in the history, and its bytes when nothing
        // else points to them; the name of the document, which the file got from it, stays.
        ok(&delete_version(&mut ada, acme, &file, 1).await?)?;
        let file_record = text_in(ok(&get(&mut ada, acme, &file).await?)?, "record_id")?;
        let file_about = EntityRef {
            kind: RecordKind::Document.into(),
            id: file_record.parse::<EntityId>()?,
        };
        let history = history_of(&rig, &file_about).await?;
        assert!(
            !history.contains("The screenshot with the password"),
            "{history}"
        );
        assert!(history.contains("shot.png.txt"), "{history}");
        assert_eq!(rig.files_on_disk("content").len(), 1);
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let logged: Vec<_> = entries
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::DocumentVersionDeleted.code())
            .collect();
        assert_eq!(logged.len(), 2);
        assert!(logged.iter().all(|entry| entry.subject.is_some()));
        assert!(
            !format!("{logged:?}").contains("hunter2"),
            "the log names no content"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_two_new_versions_at_once_never_get_one_number() -> TestResult {
    each_database("doc_02_numbers_at_once", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let first = upload(&mut ada, acme, ("folder", None), "plan.txt", b"first", None).await?;
        let file = text_in(ok(&first)?, "id")?;
        let mut one = Browser::signed_in_as(&app, super::http::ADA_EMAIL).await?;
        let mut other = Browser::signed_in_as(&app, super::http::ADA_EMAIL).await?;
        let (a, b) = tokio::join!(
            upload(
                &mut one,
                acme,
                ("document", Some(&file)),
                "a.txt",
                b"a",
                None
            ),
            upload(
                &mut other,
                acme,
                ("document", Some(&file)),
                "b.txt",
                b"b",
                None
            )
        );
        let (a, b) = (a?, b?);
        let saved = [&a, &b]
            .iter()
            .filter(|reply| reply.status.is_success())
            .count();
        assert!(saved >= 1, "{} / {}", a.body, b.body);
        let mut listed = numbers(&mut ada, acme, &file).await?;
        listed.reverse();
        let expected: Vec<i64> = (1..=i64::try_from(saved)? + 1).collect();
        assert_eq!(listed, expected);
        Ok(())
    })
    .await
}

/// The changes of the events about `record`, as one text.
async fn history_of(rig: &super::rig::Rig, record: &EntityRef) -> Result<String, Failure> {
    Ok(rig
        .database
        .events_about(record, 100)
        .await?
        .iter()
        .map(|event| serde_json::to_string(&event.changes).unwrap_or_default())
        .collect())
}

/// The values before and after of the member `field` in the events about `record`.
async fn values_of(
    rig: &super::rig::Rig,
    record: &EntityRef,
    field: &str,
) -> Result<Vec<(Option<Value>, Option<Value>)>, Failure> {
    Ok(rig
        .database
        .events_about(record, 100)
        .await?
        .into_iter()
        .flat_map(|event| event.changes)
        .filter(|change| change.field == field)
        .map(|change| (change.before, change.after))
        .collect())
}

/// The record of the events of a document.
async fn record_of(browser: &mut Browser, project: &str, id: &str) -> Result<EntityRef, Failure> {
    Ok(EntityRef {
        kind: RecordKind::Document.into(),
        id: text_in(ok(&get(browser, project, id).await?)?, "record_id")?.parse::<EntityId>()?,
    })
}

/// Restores the version `number` of a page under a lock taken for it, and lets go of the lock.
async fn restored(
    browser: &mut Browser,
    project: &str,
    (page, record): (&str, &str),
    number: i64,
) -> Result<(), Failure> {
    let version = ok(&get(browser, project, page).await?)?["version"].clone();
    let token = token_of(&lock(browser, record, ADA_EDITOR).await?)?;
    ok(&restore(
        browser,
        project,
        page,
        number,
        json!({"version": version, "lock_token": token}),
    )
    .await?)?;
    release(browser, record, &token).await
}

#[tokio::test]
async fn doc_02_a_deleted_version_leaves_what_other_versions_still_hold() -> TestResult {
    each_database("doc_02_deleted_version_keeps_shared", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        // Three uploads with one file name: deleting the first leaves the name to the others.
        let first = upload(&mut ada, acme, ("folder", None), "plan.txt", b"one", None).await?;
        let file = text_in(ok(&first)?, "id")?;
        for bytes in [b"two", b"six"] {
            ok(&upload(
                &mut ada,
                acme,
                ("document", Some(&file)),
                "plan.txt",
                bytes,
                None,
            )
            .await?)?;
        }
        ok(&delete_version(&mut ada, acme, &file, 1).await?)?;
        let history = history_of(&rig, &record_of(&mut ada, acme, &file).await?).await?;
        assert!(history.contains("plan.txt"), "{history}");
        // A page restored from version 2 as version 4: deleting version 2 leaves version 4 its
        // text in the history.
        let (page, record) = page_with(&mut ada, acme, &["Kept words.", "Other words."]).await?;
        restored(&mut ada, acme, (&page, &record), 2).await?;
        ok(&delete_version(&mut ada, acme, &page, 2).await?)?;
        let page_record = record_of(&mut ada, acme, &page).await?;
        let history = history_of(&rig, &page_record).await?;
        assert!(history.contains("Kept words."), "{history}");
        // Two versions restored from one: deleting one leaves the note of the other.
        restored(&mut ada, acme, (&page, &record), 3).await?;
        restored(&mut ada, acme, (&page, &record), 3).await?;
        assert_eq!(numbers(&mut ada, acme, &page).await?, [6, 5, 4, 3, 1]);
        ok(&delete_version(&mut ada, acme, &page, 5).await?)?;
        let history = history_of(&rig, &page_record).await?;
        assert!(history.contains("Restored from version 3"), "{history}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_a_deleted_version_leaves_the_names_of_the_document_in_its_history() -> TestResult {
    each_database("doc_02_deleted_version_keeps_names", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        // Uploaded as a.txt, renamed to b.txt, then a second version as b.txt: version 1 alone
        // held the file name a.txt, which is also the name the document had before.
        let first = upload(&mut ada, acme, ("folder", None), "a.txt", b"one", None).await?;
        let file = text_in(ok(&first)?, "id")?;
        let version = ok(&get(&mut ada, acme, &file).await?)?["version"].clone();
        ok(&change(
            &mut ada,
            acme,
            &file,
            json!({"version": version, "name": "b.txt"}),
        )
        .await?)?;
        ok(&upload(
            &mut ada,
            acme,
            ("document", Some(&file)),
            "b.txt",
            b"two",
            None,
        )
        .await?)?;
        ok(&delete_version(&mut ada, acme, &file, 1).await?)?;
        let record = record_of(&mut ada, acme, &file).await?;
        let names = values_of(&rig, &record, "name").await?;
        // The creation keeps its name, the rename still shows what it was before.
        assert!(names.contains(&(None, Some(json!("a.txt")))), "{names:?}");
        assert!(
            names.contains(&(Some(json!("a.txt")), Some(json!("b.txt")))),
            "{names:?}"
        );
        // The file name only version 1 held is gone from the member a version writes.
        let file_names = values_of(&rig, &record, "file-name").await?;
        assert!(
            !file_names.contains(&(None, Some(json!("a.txt")))),
            "{file_names:?}"
        );
        assert!(
            file_names.contains(&(None, Some(json!("b.txt")))),
            "{file_names:?}"
        );
        Ok(())
    })
    .await
}
