//! The virus check over HTTP (ATT-05, ADR-0052), on SQLite and PostgreSQL, with Bugaboo's own
//! client of the ClamAV daemon talking to a fake daemon over a real connection
//! (`bb_testing::clamd`): nothing is given before its check, a harmful file is held back for good
//! and the people who need to know are told, a scanner that does not answer leaves files waiting
//! and the status page says so, switching the check off lets waiting files through only when
//! confirmed, and the files stored before are checked once.
//!
//! The fake finds a harmless stand-in the way ClamAV finds the EICAR test string, so no test writes
//! a file the virus scanner of the computer that runs the tests would take away.

use axum::http::StatusCode;
use bb_core::sign_in::SecurityAction;
use bb_files::fixtures::{Format, picture};
use bb_policy::StartingRole;
use bb_testing::clamd::{Behaviour, FakeClamd, TEST_HARMFUL, VERSION};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::file_links::{download, files};
use super::files_http::upload;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, key_of, ok};
use super::rig::Rig;
use super::status::app_with_probe;

const VIRUS_CHECK: &str = "/api/v1/admin/virus-check";
const CHECK_NOW: &str = "/api/v1/admin/virus-check/check-now";
const STATUS: &str = "/api/v1/admin/status";
const NOTIFICATIONS: &str = "/api/v1/notifications";

/// How long after a start the round of the stored files runs (it keeps to the quiet hour).
pub(super) const AFTER_THE_START: i64 = 5 * 60;

/// Switches the virus check on, or off with `""`; the answer.
pub(super) async fn set_check(
    browser: &mut Browser,
    address: &str,
    let_through: Option<u64>,
) -> Result<Reply, Failure> {
    let read = browser.send("GET", VIRUS_CHECK, None).await?;
    let mut body = json!({ "address": address, "version": ok(&read)?["version"] });
    if let Some(count) = let_through {
        body["let_through"] = json!(count);
    }
    browser.send("PUT", VIRUS_CHECK, Some(body)).await
}

/// Switches the check on with the fake's address, which has to work.
pub(super) async fn check_on(ada: &mut Browser, fake: &FakeClamd) -> Result<(), Failure> {
    let set = set_check(ada, fake.address(), None).await?;
    assert_eq!(set.status, StatusCode::OK, "{}", set.body);
    assert_eq!(set.body["address"], fake.address());
    Ok(())
}

/// The code of the problem an answer carries.
fn code_of(reply: &Reply) -> String {
    reply.body["code"].as_str().unwrap_or_default().to_owned()
}

/// The status and the code of a download.
async fn opened(browser: &mut Browser, item: &Value, link: &str) -> Result<StatusCode, Failure> {
    Ok(download(browser, item, link).await?.status)
}

/// The kinds of the notifications of a person.
async fn heard(browser: &mut Browser) -> Result<Vec<String>, Failure> {
    let listed = browser.send("GET", NOTIFICATIONS, None).await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item["kind"].as_str().map(str::to_owned))
        .collect())
}

/// Runs every due job, the daily rounds too.
async fn run(rig: &Rig) -> Result<(), Failure> {
    super::files_http::run_jobs(rig).await
}

#[tokio::test]
async fn att_05_a_file_is_given_to_nobody_before_its_check() -> TestResult {
    each_database("att_05_given_to_nobody", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site.person(StartingRole::TeamMember, "bob").await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        // A picture added while the check was off, with its preview, and something harmful after
        // its end that the picture does not show.
        let mut harmful_picture = picture(40, 40, Format::Png);
        harmful_picture.extend_from_slice(TEST_HARMFUL.as_bytes());
        upload(&mut ada, &issue, "old.png", &harmful_picture).await?;
        run(&rig).await?;
        let old = files(&mut bob, &issue).await?.remove(0);
        assert_eq!(old["check"], "unchecked");
        assert_eq!(old["preview"], "ready");
        assert_eq!(opened(&mut bob, &old, "preview_url").await?, StatusCode::OK);
        // A new file while the check is on waits: no download, no preview, for nobody, the
        // administrator neither, and its signed link answers why.
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        let new = upload(&mut bob, &issue, "new.png", &picture(30, 30, Format::Png)).await?;
        assert_eq!(new["check"], "waiting");
        run(&rig).await?;
        let listed = files(&mut ada, &issue).await?;
        let waiting = listed
            .iter()
            .find(|item| item["name"] == "new.png")
            .ok_or("no new file")?;
        assert_eq!(waiting["check"], "waiting");
        assert!(waiting["preview_url"].is_null());
        for browser in [&mut ada, &mut bob] {
            let item = files(browser, &issue).await?;
            let item = item
                .iter()
                .find(|item| item["name"] == "new.png")
                .ok_or("no new file")?;
            let answer = download(browser, item, "download_url").await?;
            assert_eq!(answer.status, StatusCode::CONFLICT);
        }
        // The old file is checked once the round of the stored files comes: held back, its
        // preview and its link that were good a moment ago open nothing any more.
        fake.behave(Behaviour::Answer);
        rig.clock.advance(AFTER_THE_START - 60);
        let listed = files(&mut bob, &issue).await?;
        let old = listed
            .iter()
            .find(|item| item["name"] == "old.png")
            .ok_or("no old file")?
            .clone();
        assert_eq!(opened(&mut bob, &old, "preview_url").await?, StatusCode::OK);
        rig.clock.advance(60);
        run(&rig).await?;
        let gone = [
            opened(&mut bob, &old, "preview_url").await?,
            opened(&mut bob, &old, "download_url").await?,
        ];
        assert_eq!(gone, [StatusCode::CONFLICT, StatusCode::CONFLICT]);
        let now = files(&mut bob, &issue).await?;
        let old_now = now
            .iter()
            .find(|item| item["name"] == "old.png")
            .ok_or("no old file")?;
        assert_eq!(old_now["check"], "held-back");
        assert!(old_now["preview_url"].is_null());
        let new_now = now
            .iter()
            .find(|item| item["name"] == "new.png")
            .ok_or("no new file")?;
        assert_eq!(new_now["check"], "clean");
        assert_eq!(
            opened(&mut bob, new_now, "download_url").await?,
            StatusCode::OK
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_the_eicar_test_string_is_held_back_and_its_person_and_the_administrators_are_told()
-> TestResult {
    each_database("att_05_eicar", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, bob_id) = site.person(StartingRole::TeamMember, "bob").await?;
        let (mut cora, _) = site.person(StartingRole::TeamMember, "cora").await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        let added = upload(&mut bob, &issue, "invoice.txt", TEST_HARMFUL.as_bytes()).await?;
        assert_eq!(added["check"], "waiting");
        run(&rig).await?;
        let item = files(&mut bob, &issue).await?.remove(0);
        assert_eq!(item["check"], "held-back");
        assert_eq!(
            opened(&mut bob, &item, "download_url").await?,
            StatusCode::CONFLICT
        );
        // Nobody gets it, an administrator neither.
        let seen = files(&mut ada, &issue).await?.remove(0);
        let refused = download(&mut ada, &seen, "download_url").await?;
        assert_eq!(refused.status, StatusCode::CONFLICT);
        assert!(
            heard(&mut bob)
                .await?
                .contains(&"file-held-back".to_owned())
        );
        assert!(heard(&mut ada).await?.contains(&"virus-found".to_owned()));
        assert!(heard(&mut cora).await?.is_empty());
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let logged: Vec<_> = entries
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::FileHeldBack.code())
            .collect();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].person, Some(bob_id));
        assert!(logged[0].subject.is_some());
        // An administrator may delete it.
        let id = item["id"].as_str().ok_or("no id")?;
        let deleted = ada
            .send(
                "DELETE",
                &format!("{}/{id}", super::files_http::ATTACHMENTS),
                None,
            )
            .await?;
        assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_a_scanner_that_does_not_answer_holds_the_file_and_the_status_page_says_so()
-> TestResult {
    each_database("att_05_no_answer", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site.person(StartingRole::TeamMember, "bob").await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        upload(&mut bob, &issue, "jam.txt", b"The printer jams.").await?;
        run(&rig).await?;
        let item = files(&mut bob, &issue).await?.remove(0);
        assert_eq!(item["check"], "waiting");
        let refused = download(&mut bob, &item, "download_url").await?;
        assert_eq!(refused.status, StatusCode::CONFLICT);
        let status = ok(&ada.send("GET", STATUS, None).await?)?.clone();
        assert_eq!(status["files_waiting"]["count"], 1);
        assert_eq!(status["files_waiting"]["problem"], "too-late");
        assert!(status["files_waiting"]["failing_since"].is_string());
        let page = ok(&ada.send("GET", VIRUS_CHECK, None).await?)?.clone();
        assert_eq!(page["waiting"]["count"], 1);
        assert!(
            heard(&mut ada)
                .await?
                .contains(&"files-wait-for-check".to_owned())
        );
        // The scanner answers again: the next try finds the file clean.
        fake.behave(Behaviour::Answer);
        rig.clock.advance(60);
        run(&rig).await?;
        let item = files(&mut bob, &issue).await?.remove(0);
        assert_eq!(item["check"], "clean");
        assert_eq!(
            opened(&mut bob, &item, "download_url").await?,
            StatusCode::OK
        );
        let status = ok(&ada.send("GET", STATUS, None).await?)?.clone();
        assert_eq!(status["files_waiting"]["count"], 0);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_a_second_upload_of_held_back_content_is_held_back_at_once() -> TestResult {
    each_database("att_05_second_upload", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site.person(StartingRole::TeamMember, "bob").await?;
        let (mut cora, _) = site.person(StartingRole::TeamMember, "cora").await?;
        let first = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let second = key_of(&site.create(&mut ada, "Scanner jams").await?)?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        upload(&mut bob, &first, "invoice.zip", TEST_HARMFUL.as_bytes()).await?;
        run(&rig).await?;
        let scans = fake.scans();
        // The same content again, by somebody else, on another issue: held back at once, before
        // any scanner looks at it, and Cora is told.
        let again = upload(&mut cora, &second, "bill.zip", TEST_HARMFUL.as_bytes()).await?;
        assert_eq!(again["check"], "held-back");
        assert_eq!(again["preview"], "without");
        assert_eq!(
            opened(&mut cora, &again, "download_url").await?,
            StatusCode::CONFLICT
        );
        assert!(
            heard(&mut cora)
                .await?
                .contains(&"file-held-back".to_owned())
        );
        run(&rig).await?;
        assert_eq!(
            fake.scans(),
            scans,
            "held-back content is not scanned again"
        );
        let logged = rig
            .database
            .security_log_entries(0, 1000)
            .await?
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::FileHeldBack.code())
            .count();
        assert_eq!(logged, 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_switching_the_check_off_lets_waiting_files_through_only_when_confirmed()
-> TestResult {
    each_database("att_05_switch_off", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site.person(StartingRole::TeamMember, "bob").await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        // *Check now* says whether the scanner answered and which version it reports; an address
        // that is no address, or where nobody answers, is not saved.
        let tried = ada
            .send(
                "POST",
                CHECK_NOW,
                Some(json!({ "address": fake.address() })),
            )
            .await?;
        assert_eq!(ok(&tried)?["version"], VERSION);
        let invalid = set_check(&mut ada, "http://clamav", None).await?;
        assert_eq!(code_of(&invalid), "virus-check.address-invalid");
        fake.behave(Behaviour::Close);
        let silent = set_check(&mut ada, fake.address(), None).await?;
        assert_eq!(silent.status, StatusCode::BAD_GATEWAY);
        assert_eq!(code_of(&silent), "virus-check.no-answer");
        assert!(ok(&ada.send("GET", VIRUS_CHECK, None).await?)?["address"].is_null());
        fake.behave(Behaviour::Answer);
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        upload(&mut bob, &issue, "one.txt", b"one").await?;
        upload(&mut bob, &issue, "two.txt", b"two").await?;
        // Off without the number, or with another, is refused and changes nothing.
        for wrong in [None, Some(1), Some(3)] {
            let refused = set_check(&mut ada, "", wrong).await?;
            assert_eq!(code_of(&refused), "virus-check.files-waiting");
        }
        let page = ok(&ada.send("GET", VIRUS_CHECK, None).await?)?.clone();
        assert_eq!(page["address"], fake.address());
        assert_eq!(page["waiting"]["count"], 2);
        let off = set_check(&mut ada, "", Some(2)).await?;
        assert_eq!(off.status, StatusCode::OK, "{}", off.body);
        assert!(off.body["address"].is_null());
        assert_eq!(off.body["waiting"]["count"], 0);
        for item in files(&mut bob, &issue).await? {
            assert_eq!(item["check"], "unchecked");
            assert_eq!(
                opened(&mut bob, &item, "download_url").await?,
                StatusCode::OK
            );
        }
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let changes = entries
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::VirusCheckChanged.code())
            .count();
        assert_eq!(changes, 2, "switched on and off");
        // A file added now is not checked.
        let after = upload(&mut bob, &issue, "three.txt", b"three").await?;
        assert_eq!(after["check"], "unchecked");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_files_stored_before_are_checked_once_when_the_check_is_switched_on() -> TestResult {
    each_database("att_05_stored_before", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        upload(&mut ada, &issue, "plain.txt", b"plain words").await?;
        upload(&mut ada, &issue, "bad.txt", TEST_HARMFUL.as_bytes()).await?;
        run(&rig).await?;
        check_on(&mut ada, &fake).await?;
        // They stay given while they wait: they were given before.
        for item in files(&mut ada, &issue).await? {
            assert_eq!(item["check"], "unchecked");
            assert_eq!(
                opened(&mut ada, &item, "download_url").await?,
                StatusCode::OK
            );
        }
        // The round keeps to the quiet hour; after a start it comes a little later.
        rig.clock.advance(AFTER_THE_START);
        run(&rig).await?;
        let listed = files(&mut ada, &issue).await?;
        let state = |name: &str| {
            listed
                .iter()
                .find(|item| item["name"] == name)
                .map(|item| item["check"].clone())
        };
        assert_eq!(state("plain.txt"), Some(json!("clean")));
        assert_eq!(state("bad.txt"), Some(json!("held-back")));
        assert_eq!(fake.scans(), 2);
        // Once: the next rounds do not check them again.
        rig.clock.advance(bb_core::time::SECONDS_PER_DAY);
        run(&rig).await?;
        assert_eq!(fake.scans(), 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_04_a_picture_let_through_when_the_check_goes_off_gets_its_preview() -> TestResult {
    each_database("att_04_let_through_preview", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        upload(&mut ada, &issue, "shot.png", &picture(40, 30, Format::Png)).await?;
        run(&rig).await?;
        assert!(files(&mut ada, &issue).await?[0]["preview_url"].is_null());
        let off = set_check(&mut ada, "", Some(1)).await?;
        assert_eq!(off.status, StatusCode::OK, "{}", off.body);
        run(&rig).await?;
        let item = files(&mut ada, &issue).await?.remove(0);
        assert_eq!(item["check"], "unchecked");
        assert!(item["preview_url"].is_string(), "{item}");
        Ok(())
    })
    .await
}

/// The file of a document as its page has it now: the link of the download and the preview.
async fn document_file(ada: &mut Browser, project: &str, id: &str) -> Result<Value, Failure> {
    let seen = super::documents_http::get(ada, project, id).await?;
    Ok(ok(&seen)?["file"].clone())
}

#[tokio::test]
async fn att_05_a_file_of_the_documents_is_given_to_nobody_before_its_check() -> TestResult {
    each_database("att_05_document_files", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        let png = picture(30, 30, Format::Png);
        let first = super::documents_http::upload(
            &mut ada,
            &acme,
            ("folder", None),
            "plan.png",
            &png,
            None,
        )
        .await?;
        let id = super::issues_site::text_in(ok(&first)?, "id")?;
        run(&rig).await?;
        // The file waits: no download, and no preview is made while it does.
        let waiting = document_file(&mut ada, &acme, &id).await?;
        assert_eq!(waiting["preview"], "pending");
        assert!(waiting["preview_url"].is_null());
        // The file says where its check stands, so a screen can tell the person.
        assert_eq!(waiting["check"], "waiting");
        assert_eq!(waiting["given"], false);
        assert_eq!(
            opened(&mut ada, &waiting, "download_url").await?,
            StatusCode::CONFLICT
        );
        // The scanner answers: the file is clean, and its preview comes after it.
        fake.behave(Behaviour::Answer);
        rig.clock.advance(60);
        run(&rig).await?;
        run(&rig).await?;
        let clean = document_file(&mut ada, &acme, &id).await?;
        assert_eq!(
            opened(&mut ada, &clean, "download_url").await?,
            StatusCode::OK
        );
        assert_eq!(clean["preview"], "ready");
        assert_eq!(clean["check"], "clean");
        assert_eq!(clean["given"], true);
        assert_eq!(
            opened(&mut ada, &clean, "preview_url").await?,
            StatusCode::OK
        );
        // A new version with harmful content is held back, and its author is told.
        super::documents_http::upload(
            &mut ada,
            &acme,
            ("document", Some(&id)),
            "plan.png",
            TEST_HARMFUL.as_bytes(),
            Some("A new plan"),
        )
        .await?;
        run(&rig).await?;
        let held = document_file(&mut ada, &acme, &id).await?;
        assert_eq!(held["check"], "held-back");
        assert_eq!(held["given"], false);
        assert_eq!(
            opened(&mut ada, &held, "download_url").await?,
            StatusCode::CONFLICT
        );
        assert!(
            heard(&mut ada)
                .await?
                .contains(&"file-held-back".to_owned())
        );
        let logged = rig
            .database
            .security_log_entries(0, 1000)
            .await?
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::FileHeldBack.code())
            .count();
        assert_eq!(logged, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_05_a_change_of_the_virus_check_made_on_an_old_version_is_refused() -> TestResult {
    each_database("att_05_virus_check_version", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (_site, mut ada) = Site::start(&rig, &app).await?;
        let fake = FakeClamd::start().await?;
        let read = ok(&ada.send("GET", VIRUS_CHECK, None).await?)?.clone();
        check_on(&mut ada, &fake).await?;
        // Another administrator still has the page as it was before: their change is refused, and
        // the answer names the version the check has now.
        let stale = ada
            .send(
                "PUT",
                VIRUS_CHECK,
                Some(json!({"address": "", "version": read["version"]})),
            )
            .await?;
        assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
        assert_eq!(code_of(&stale), "edit.version-changed");
        let now = ok(&ada.send("GET", VIRUS_CHECK, None).await?)?.clone();
        assert_eq!(stale.body["conflict"]["version"], now["version"]);
        assert_eq!(now["address"], fake.address());
        Ok(())
    })
    .await
}

#[path = "../exit_demo_m11.rs"]
mod exit_demo_m11;
