//! *Lock for editing* of a file over HTTP on SQLite and PostgreSQL (DOC-07, ADR-0051, decision 10):
//! only the holder changes a locked file, two people locking at once get one lock and one refusal,
//! a lock ends after its days and tells its holder, unlocking somebody else's lock tells them and is
//! in the security log, and a removed person's documents stay as *Former user* while their locks
//! and follows go (PRIV-04).

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_app::context::SystemIds;
use bb_app::documents::DocumentStore as _;
use bb_app::follow::FollowStore as _;
use bb_app::ports::ChangeStore;
use bb_core::document::{FILE_LOCK_DAYS, FileLock};
use bb_core::event::{Actor, Channel, DomainEvent, EntityKind, EntityRef, RecordKind};
use bb_core::follow::{FollowReason, Follower};
use bb_core::id::{DocumentId, EntityId, EventId, IssueId, UserId};
use bb_core::sign_in::SecurityAction;
use bb_store::AuthStorage;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::documents_http::{change, created, documents, get, upload, upload_finishing};
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, id_of, ok, text_in};
use super::rig::Rig;

const NOTIFICATIONS: &str = "/api/v1/notifications";

/// The address of the lock of a file.
fn lock_of(project: &str, file: &str) -> String {
    format!("{}/{file}/lock", documents(project))
}

/// Locks the file on the version it has now; the answer.
pub(super) async fn lock(
    browser: &mut Browser,
    project: &str,
    file: &str,
) -> Result<Reply, Failure> {
    let version = ok(&get(browser, project, file).await?)?["version"].clone();
    browser
        .send(
            "POST",
            &lock_of(project, file),
            Some(json!({"version": version})),
        )
        .await
}

/// A file uploaded into the top of the project's documents; its address.
pub(super) async fn file(
    browser: &mut Browser,
    project: &str,
    name: &str,
) -> Result<String, Failure> {
    let made = upload(browser, project, ("folder", None), name, b"first", None).await?;
    text_in(ok(&made)?, "id")
}

/// The notifications of a person about locks of files.
async fn lock_items(browser: &mut Browser) -> Result<Vec<serde_json::Value>, Failure> {
    let listed = browser.send("GET", NOTIFICATIONS, None).await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item["kind"] == "file-lock")
        .collect())
}

/// The notifications of a person about locks of files: what each tells.
async fn lock_notes(browser: &mut Browser) -> Result<Vec<String>, Failure> {
    Ok(lock_items(browser)
        .await?
        .iter()
        .filter_map(|item| item["file_lock"].as_str().map(str::to_owned))
        .collect())
}

/// The holder renames the locked file and uploads a new version keeping the lock, then one that
/// ends it; afterwards somebody else changes it again.
async fn holder_changes_the_file(
    bob: &mut Browser,
    ada: &mut Browser,
    acme: &str,
    plan: &str,
    version: &serde_json::Value,
) -> Result<(), Failure> {
    // Bob renames it and uploads a new version keeping the lock, then one that ends it.
    let renamed = change(
        bob,
        acme,
        plan,
        json!({"version": version, "name": "plan-2.pdf"}),
    )
    .await?;
    assert_eq!(ok(&renamed)?["name"], "plan-2.pdf");
    let kept = upload_finishing(
        bob,
        acme,
        (("document", Some(plan)), "plan.pdf", b"two"),
        json!({"note": "Second", "keep_locked": true}),
    )
    .await?;
    assert_eq!(ok(&kept)?["lock"]["mine"], true, "{}", kept.body);
    let ended = upload(
        bob,
        acme,
        ("document", Some(plan)),
        "plan.pdf",
        b"three",
        None,
    )
    .await?;
    assert!(ok(&ended)?.get("lock").is_none(), "{}", ended.body);
    // Unlocked, Ada changes it again.
    let after = ok(&get(ada, acme, plan).await?)?["version"].clone();
    let renamed = change(
        ada,
        acme,
        plan,
        json!({"version": after, "name": "plan.pdf"}),
    )
    .await?;
    assert_eq!(ok(&renamed)?["name"], "plan.pdf");
    Ok(())
}

#[tokio::test]
async fn doc_07_only_the_holder_of_a_file_lock_uploads_renames_moves_or_deletes_the_file()
-> TestResult {
    each_database("doc_07_holder_only", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let folder = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let made = upload(
            &mut ada,
            acme,
            ("folder", Some(&folder)),
            "plan.pdf",
            b"one",
            None,
        )
        .await?;
        let plan = text_in(ok(&made)?, "id")?;
        let locked = lock(&mut bob, acme, &plan).await?;
        let locked = ok(&locked)?;
        assert_eq!(locked["lock"]["mine"], true, "{locked}");
        assert_eq!(locked["lock"]["holder"]["name"], "Bob Baker");
        // Ada sees who locked it, and cannot upload, rename, move or delete it.
        let seen = ok(&get(&mut ada, acme, &plan).await?)?.clone();
        assert_eq!(seen["lock"]["mine"], false);
        assert_eq!(seen["lock"]["holder"]["name"], "Bob Baker");
        let version = seen["version"].clone();
        let again = upload(
            &mut ada,
            acme,
            ("document", Some(&plan)),
            "plan.pdf",
            b"two",
            None,
        )
        .await?;
        assert_eq!(again.code(), "document.file-locked", "{}", again.body);
        let renamed = change(
            &mut ada,
            acme,
            &plan,
            json!({"version": version, "name": "x.pdf"}),
        )
        .await?;
        assert_eq!(renamed.code(), "document.file-locked", "{}", renamed.body);
        let moved = change(
            &mut ada,
            acme,
            &plan,
            json!({"version": version, "folder": null}),
        )
        .await?;
        assert_eq!(moved.code(), "document.file-locked", "{}", moved.body);
        let deleted = ada
            .send("DELETE", &format!("{}/{plan}", documents(acme)), None)
            .await?;
        assert_eq!(deleted.code(), "document.file-locked", "{}", deleted.body);
        // Nor with the folder it is in.
        let with_folder = ada
            .send("DELETE", &format!("{}/{folder}", documents(acme)), None)
            .await?;
        assert_eq!(
            with_folder.code(),
            "document.file-locked",
            "{}",
            with_folder.body
        );
        holder_changes_the_file(&mut bob, &mut ada, acme, &plan, &version).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_two_people_locking_one_file_at_once_get_one_lock_and_one_refusal() -> TestResult {
    each_database("doc_07_two_at_once", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let (mut cora, _) = site
            .person_called(StartingRole::TeamMember, "cora", "Cora Clark")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        let version = ok(&get(&mut ada, acme, &plan).await?)?["version"].clone();
        let body = json!({"version": version});
        let path = lock_of(acme, &plan);
        let (one, other) = tokio::join!(
            bob.send("POST", &path, Some(body.clone())),
            cora.send("POST", &path, Some(body))
        );
        let (one, other) = (one?, other?);
        let taken = [&one, &other]
            .iter()
            .filter(|reply| reply.status.is_success())
            .count();
        assert_eq!(taken, 1, "{} / {}", one.body, other.body);
        let refused = if one.status.is_success() {
            &other
        } else {
            &one
        };
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert!(
            ["document.file-locked", "edit.version-changed"].contains(&refused.code()),
            "{}",
            refused.body
        );
        // The second asked later is refused because the lock holds.
        let late = lock(&mut ada, acme, &plan).await?;
        assert_eq!(late.code(), "document.file-locked", "{}", late.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_file_lock_ends_after_seven_days_and_tells_its_holder() -> TestResult {
    each_database("doc_07_seven_days", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        ok(&lock(&mut bob, acme, &plan).await?)?;
        let board = site.org.group("Board").await?;
        site.org.add_to_group(board, site.org.admin.id).await?;
        let day = 24 * 3600;
        // A day before its end it still holds.
        rig.clock.advance(FILE_LOCK_DAYS * day - day);
        super::files_http::run_jobs(&rig).await?;
        let mut bob = Browser::signed_in_as(&app, "bob@example.test").await?;
        assert!(ok(&get(&mut bob, acme, &plan).await?)?["lock"].is_object());
        rig.clock.advance(2 * day);
        super::files_http::run_jobs(&rig).await?;
        let mut bob = Browser::signed_in_as(&app, "bob@example.test").await?;
        let after = ok(&get(&mut bob, acme, &plan).await?)?.clone();
        assert!(after.get("lock").is_none(), "{after}");
        assert_eq!(lock_notes(&mut bob).await?, ["ended"]);
        // The row names the file and links it, as every row about a document does.
        let items = lock_items(&mut bob).await?;
        assert_eq!(items[0]["document"]["name"], "plan.pdf", "{items:?}");
        assert_eq!(items[0]["document"]["id"], after["id"], "{items:?}");
        // Once Bob no longer sees the file, the row tells him nothing of it.
        let mut ada = Browser::signed_in_as(&app, super::http::ADA_EMAIL).await?;
        super::documents_restricted_http::restricted(&mut ada, acme, &plan, &[board]).await?;
        let hidden = lock_items(&mut bob).await?;
        assert!(!format!("{hidden:?}").contains("plan.pdf"), "{hidden:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_unlocking_the_lock_of_another_person_tells_them_and_is_logged() -> TestResult {
    each_database("doc_07_unlock_another", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, bob_id) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let (mut vera, _) = site
            .person_called(StartingRole::Viewer, "vera", "Vera Voss")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        ok(&lock(&mut bob, acme, &plan).await?)?;
        // Ada asks Bob to finish; he is told.
        let asked = ada
            .send(
                "POST",
                &format!("{}/ask-to-finish", lock_of(acme, &plan)),
                None,
            )
            .await?;
        assert_eq!(asked.status, StatusCode::NO_CONTENT, "{}", asked.body);
        // Without *Delete documents* nobody unlocks somebody else's lock.
        let refused = vera.send("DELETE", &lock_of(acme, &plan), None).await?;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        let unlocked = ada.send("DELETE", &lock_of(acme, &plan), None).await?;
        assert!(ok(&unlocked)?.get("lock").is_none(), "{}", unlocked.body);
        let mut notes = lock_notes(&mut bob).await?;
        notes.sort();
        assert_eq!(notes, ["finish-asked", "unlocked"]);
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let logged: Vec<_> = entries
            .iter()
            .filter(|entry| {
                entry.action.as_str() == SecurityAction::FileUnlockedForSomebodyElse.code()
            })
            .collect();
        assert_eq!(logged.len(), 1);
        assert_ne!(logged[0].person, Some(bob_id));
        assert!(logged[0].subject.is_some());
        // Unlocking one's own lock is no entry of the log.
        ok(&lock(&mut bob, acme, &plan).await?)?;
        ok(&bob.send("DELETE", &lock_of(acme, &plan), None).await?)?;
        let entries = rig.database.security_log_entries(0, 1000).await?;
        assert_eq!(
            entries
                .iter()
                .filter(|entry| {
                    entry.action.as_str() == SecurityAction::FileUnlockedForSomebodyElse.code()
                })
                .count(),
            1
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_restore_by_the_holder_ends_the_lock_unless_kept() -> TestResult {
    each_database("doc_07_restore_ends_lock", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let made = upload(&mut ada, acme, ("folder", None), "plan.txt", b"one", None).await?;
        let plan = text_in(ok(&made)?, "id")?;
        ok(&upload(&mut ada, acme, ("document", Some(&plan)), "plan.txt", b"two", None).await?)?;
        let restore = |version: &serde_json::Value, keep: bool| {
            json!({"version": version, "keep_locked": keep})
        };
        let path = format!("{}/{plan}/versions/1/restore", documents(acme));
        ok(&lock(&mut ada, acme, &plan).await?)?;
        let version = ok(&get(&mut ada, acme, &plan).await?)?["version"].clone();
        let kept = ada.send("POST", &path, Some(restore(&version, true))).await?;
        assert_eq!(ok(&kept)?["lock"]["mine"], true, "{}", kept.body);
        let version = ok(&get(&mut ada, acme, &plan).await?)?["version"].clone();
        let ended = ada.send("POST", &path, Some(restore(&version, false))).await?;
        assert!(ok(&ended)?.get("lock").is_none(), "{}", ended.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_folder_with_a_file_somebody_else_locked_is_not_renamed_or_moved() -> TestResult {
    each_database("doc_07_folder_with_lock", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let top = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let inner = created(&mut ada, acme, "folder", "Old", Some(&top)).await?;
        let inner = text_in(&inner, "id")?;
        let made = upload(
            &mut ada,
            acme,
            ("folder", Some(&inner)),
            "plan.pdf",
            b"one",
            None,
        )
        .await?;
        let plan = text_in(ok(&made)?, "id")?;
        ok(&lock(&mut bob, acme, &plan).await?)?;
        let version = ok(&get(&mut ada, acme, &top).await?)?["version"].clone();
        let renamed = change(
            &mut ada,
            acme,
            &top,
            json!({"version": version, "name": "New"}),
        )
        .await?;
        assert_eq!(renamed.code(), "document.file-locked", "{}", renamed.body);
        let moved = change(
            &mut ada,
            acme,
            &inner,
            json!({"version": 1, "folder": null}),
        )
        .await?;
        assert_eq!(moved.code(), "document.file-locked", "{}", moved.body);
        // The holder renames the folder of his file.
        let renamed = change(
            &mut bob,
            acme,
            &top,
            json!({"version": version, "name": "New"}),
        )
        .await?;
        assert_eq!(ok(&renamed)?["name"], "New");
        Ok(())
    })
    .await
}

/// Stores a lock of `person` on `document` and a follow of `issue` by `person`, as rows a removal
/// has to find whenever they came.
async fn seed_lock_and_follow(
    rig: &Rig,
    person: UserId,
    document: DocumentId,
    issue: IssueId,
) -> Result<(), Failure> {
    let mut ids = SystemIds;
    let event = DomainEvent {
        id: EventId::generate(&mut ids)?,
        time: rig.clock_now(),
        actor: Actor::Person(person),
        channel: Channel::Api,
        entity: EntityRef {
            kind: EntityKind::from(RecordKind::Document),
            id: EntityId::from(document),
        },
        changes: Vec::new(),
        reason: None,
        run: None,
    };
    let (lock, follow) = (
        FileLock {
            document,
            holder: person,
            since: rig.clock_now(),
        },
        Follower {
            issue,
            person,
            reason: FollowReason::Chose,
            since: rig.clock_now(),
        },
    );
    ChangeStore::record_change(&rig.storage, &event, move |transaction| {
        Box::pin(async move {
            AuthStorage::insert_file_lock(transaction, &lock).await?;
            AuthStorage::add_followers(transaction, &[follow]).await
        })
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[tokio::test]
async fn priv_04_removal_keeps_documents_as_former_user_and_ends_follows_and_file_locks()
-> TestResult {
    each_database("priv_04_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, bob_id) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let page = created(&mut bob, acme, "page", "Bob's runbook", None).await?;
        let page = text_in(&page, "id")?;
        let made = upload(&mut bob, acme, ("folder", None), "plan.pdf", b"plan", None).await?;
        let file = text_in(ok(&made)?, "id")?;
        ok(&lock(&mut bob, acme, &file).await?)?;
        let locked = ok(&get(&mut ada, acme, &file).await?)?["version"].clone();
        // *Switch off* ends his lock and counts the file up, as every end of a lock does.
        super::removal_http::switch_off(&mut ada, bob_id).await?;
        let unlocked = ok(&get(&mut ada, acme, &file).await?)?.clone();
        assert!(unlocked.get("lock").is_none(), "{unlocked}");
        assert_eq!(
            unlocked["version"].as_i64(),
            locked.as_i64().map(|version| version + 1),
            "{unlocked}"
        );
        // A lock and a follow the removal finds, even ones that came after the switch-off.
        let document =
            text_in(ok(&get(&mut ada, acme, &file).await?)?, "record_id")?.parse::<DocumentId>()?;
        let issue: IssueId = id_of(&site.create(&mut ada, "Printer jams").await?)?.parse()?;
        seed_lock_and_follow(&rig, bob_id, document, issue).await?;
        assert!(rig.storage.file_lock(document).await?.is_some());
        let done =
            super::removal_http::remove(&mut ada, bob_id, json!({"comments": "keep"})).await?;
        assert_eq!(done["status"], 204, "{done}");
        rig.run_jobs().await?;
        // His lock and his follow are gone; the other person's follow stays.
        assert!(rig.storage.file_lock(document).await?.is_none());
        let followers = rig.storage.followers_of(issue).await?;
        assert!(
            followers.iter().all(|found| found.person != bob_id),
            "{followers:?}"
        );
        // His page and file stay, with their versions, shown as by Former user.
        for id in [&page, &file] {
            let shown = ok(&get(&mut ada, acme, id).await?)?.to_string();
            assert!(shown.contains("\"former\""), "{shown}");
            assert!(!shown.contains("Bob Baker"), "{shown}");
            let listed = ada
                .send("GET", &format!("{}/{id}/versions", documents(acme)), None)
                .await?;
            let listed = ok(&listed)?.to_string();
            assert!(listed.contains("\"former\""), "{listed}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_only_the_holder_of_a_file_lock_is_told_that_a_new_version_may_be_made() -> TestResult
{
    each_database("doc_07_new_version_right", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        // Without a lock anybody who may change documents may make a new version.
        for browser in [&mut ada, &mut bob] {
            let shown = ok(&get(browser, acme, &plan).await?)?.clone();
            assert_eq!(shown["versions"]["may_new_version"], true, "{shown}");
        }
        ok(&lock(&mut bob, acme, &plan).await?)?;
        // Ada may change documents, but Bob holds the lock: the one right the screen follows is off for her.
        let hers = ok(&get(&mut ada, acme, &plan).await?)?.clone();
        assert_eq!(hers["may_change"], true, "{hers}");
        assert_eq!(hers["versions"]["may_new_version"], false, "{hers}");
        let his = ok(&get(&mut bob, acme, &plan).await?)?.clone();
        assert_eq!(his["versions"]["may_new_version"], true, "{his}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_the_list_of_a_folder_shows_the_lock_of_each_file_to_those_who_see_it() -> TestResult
{
    each_database("doc_07_lock_in_the_list", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        file(&mut ada, acme, "free.pdf").await?;
        ok(&lock(&mut bob, acme, &plan).await?)?;
        for (browser, mine) in [(&mut ada, false), (&mut bob, true)] {
            let listed = ok(&browser.send("GET", &documents(acme), None).await?)?.clone();
            let items = listed["items"].as_array().cloned().unwrap_or_default();
            let locks: Vec<(String, Option<bool>)> = items
                .iter()
                .map(|item| {
                    (
                        text_in(item, "name").unwrap_or_default(),
                        item["lock"]["mine"].as_bool(),
                    )
                })
                .collect();
            assert_eq!(
                locks,
                [
                    ("free.pdf".to_owned(), None),
                    ("plan.pdf".to_owned(), Some(mine))
                ],
                "{listed}"
            );
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_file_in_the_trash_may_be_given_no_new_version() -> TestResult {
    each_database("doc_07_new_version_trashed", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        let live = ok(&get(&mut ada, acme, &plan).await?)?.clone();
        assert_eq!(live["versions"]["may_new_version"], true, "{live}");
        ok(&ada
            .send("DELETE", &format!("{}/{plan}", documents(acme)), None)
            .await?)?;
        let gone = ok(&get(&mut ada, acme, &plan).await?)?.clone();
        assert_eq!(gone["in_trash"], true, "{gone}");
        assert_eq!(gone["versions"]["may_new_version"], false, "{gone}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_viewer_whom_who_sees_people_hides_the_holder_of_a_lock_from_gets_someone()
-> TestResult {
    each_database("doc_07_lock_holder_hidden", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let plan = file(&mut ada, acme, "plan.pdf").await?;
        ok(&lock(&mut bob, acme, &plan).await?)?;
        site.show_people(
            &mut ada,
            StartingRole::Contributor,
            "last-changed-by",
            "hidden",
        )
        .await?;
        let (mut viewer, _) = site
            .person_called(StartingRole::Contributor, "viewer", "Vera Viewer")
            .await?;
        let listed = ok(&viewer.send("GET", &documents(acme), None).await?)?.clone();
        let in_list = &listed["items"][0]["lock"]["holder"];
        assert_eq!(in_list["shown"], "someone", "{listed}");
        assert!(in_list.get("name").is_none(), "{listed}");
        let opened = ok(&get(&mut viewer, acme, &plan).await?)?.clone();
        let on_file = &opened["lock"]["holder"];
        assert_eq!(on_file["shown"], "someone", "{opened}");
        assert!(on_file.get("name").is_none(), "{opened}");
        // The one who may see names still reads Bob's.
        let named = ok(&get(&mut ada, acme, &plan).await?)?.clone();
        assert_eq!(named["lock"]["holder"]["name"], "Bob Baker", "{named}");
        Ok(())
    })
    .await
}
