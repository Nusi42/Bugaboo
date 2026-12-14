//! Ten people on documents at once, through the real wiring, on both databases (TEST-CONCURRENT,
//! architecture §11 "Ten people on documents", DOC-02, DOC-03, DOC-07, DOC-08).
//!
//! Ten people write pages, two of them on one page (*Edit anyway*, *Compare and save*), while the
//! page is moved; a version is restored while people edit; two people lock one file at the same
//! moment while new versions are uploaded, locked and unlocked; a folder is deleted while pages in
//! it are edited; and a folder is restricted while people read it. The people write the book of
//! what they did; what must hold afterwards is not defined here but in `bb-load-check`
//! (`documents.rs`), as for the other runs of ten people.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bb_app::access::StartingRole;
use bb_load_check::{
    Afterwards, Book, DocumentsRead, DraftEnd, FileLockRace, FileUploaded, PageKept, PageTyped,
    check,
};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::concurrent_plan::{Shared, book};
use super::documents_http::{
    DRAFTS, LOCKS, change, created, documents, get, lock, save, token_of, upload,
};
use super::documents_versions_more_http::{release, restore};
use super::file_locks_http::lock as lock_file;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, ok, text_in};
use super::rig::Rig;

/// Ten people, as in every run of ten people.
const PEOPLE: usize = 10;
/// The texts each person saves into a page.
const TEXTS: usize = 3;
/// How often a person tries to save one text before the run counts it as lost.
const TRIES: usize = 60;
/// How long a person waits before trying again when somebody else holds the lock.
const PAUSE: Duration = Duration::from_millis(5);
/// The rounds of two people locking one file, and how often each person takes a page over.
const ROUNDS: usize = PEOPLE / 2;
/// The codes of a refusal of the editing of a page: a save that was refused and keeps its text as
/// the draft, and a take-over somebody else got first.
const REFUSED: [&str; 3] = ["edit.taken-over", "edit.lock-lost", "edit.version-changed"];
/// The refusal of a save of a page that went into the trash with its folder: no page is found
/// when the folder was in the trash before the save began, and the version changed to none
/// (`conflict.version` is null) when it went there during the save.
const TRASHED: [&str; 2] = ["resource.not-found", "edit.version-changed"];

/// A person of the run: their browser, their ID and the editor of their tab.
struct Writer {
    browser: Browser,
    id: String,
    editor: String,
}

/// A page of the run: its project, its address and the record its edit lock names.
#[derive(Clone)]
struct Page {
    project: String,
    id: String,
    record: String,
}

/// A person of ACME with this role and name, signed in, with a tab of their own: `number` tells
/// their editor apart from the others'.
async fn writer(
    site: &Site<'_>,
    role: StartingRole,
    name: &str,
    number: usize,
) -> Result<Writer, Failure> {
    let (browser, id) = site.person_in_acme(role, name).await?;
    Ok(Writer {
        browser,
        id: id.to_string(),
        editor: format!("00000000-0000-4000-8000-{number:012}"),
    })
}

/// Ten people of ACME with this role, signed in, each with a tab of their own. A Project lead
/// may take a page over (*Edit anyway*); a Team member waits until it is free.
async fn writers(
    site: &Site<'_>,
    (role, prefix): (StartingRole, &str),
) -> Result<Vec<Writer>, Failure> {
    let mut people = Vec::new();
    for number in 0..PEOPLE {
        people.push(writer(site, role, &format!("{prefix}{number}"), number).await?);
    }
    Ok(people)
}

/// A page made by `browser` in `folder` (none: the top).
async fn page(
    browser: &mut Browser,
    project: &str,
    name: &str,
    folder: Option<&str>,
) -> Result<Page, Failure> {
    let made = created(browser, project, "page", name, folder).await?;
    Ok(Page {
        project: project.to_owned(),
        id: text_in(&made, "id")?,
        record: text_in(&made, "record_id")?,
    })
}

/// The version of a document as `browser` reads it.
async fn version_of(browser: &mut Browser, project: &str, id: &str) -> Result<i64, Failure> {
    ok(&get(browser, project, id).await?)?["version"]
        .as_i64()
        .ok_or_else(|| "no version".into())
}

/// The edit lock of the page for the writer's tab: taken, or taken over with *Edit anyway*; none
/// while somebody else holds it and the writer may not take it over.
async fn take(writer: &mut Writer, page: &Page) -> Result<Option<String>, Failure> {
    let taken = lock(&mut writer.browser, &page.record, &writer.editor).await?;
    if ok(&taken)?["kind"] == "taken" {
        return Ok(Some(token_of(&taken)?));
    }
    if taken.body["can_edit_anyway"] != true {
        return Ok(None);
    }
    let over = edit_anyway(writer, &page.record).await?;
    Ok(Some(token_of(&over)?))
}

/// *Edit anyway* on the page of this record, from the writer's tab: the answer of the server.
async fn edit_anyway(writer: &mut Writer, record: &str) -> Result<Reply, Failure> {
    writer
        .browser
        .send(
            "POST",
            &format!("{LOCKS}/edit-anyway"),
            Some(json!({
                "target": {"record": {"kind": "document", "id": record}, "part": "page"},
                "editor_id": writer.editor,
            })),
        )
        .await
}

/// The draft of the writer for the page, as the editor reads it after a refused save.
async fn draft_of(browser: &mut Browser, page: &Page) -> Result<Option<String>, Failure> {
    let read = browser
        .send(
            "GET",
            &format!(
                "{DRAFTS}?record_kind=document&record_id={}&part=page",
                page.record
            ),
            None,
        )
        .await?;
    if !read.status.is_success() {
        return Ok(None);
    }
    Ok(read.body["draft"]["text"].as_str().map(str::to_owned))
}

/// Lets go of the edit lock of a page, as a tab does when it is closed. Somebody may have taken
/// it over already, or the page may be in the trash: then there is nothing to let go.
async fn let_go(browser: &mut Browser, page: &Page, token: &str) -> Result<(), Failure> {
    browser
        .send(
            "POST",
            &format!("{LOCKS}/let-go"),
            Some(json!({
                "target": {"record": {"kind": "document", "id": page.record}, "part": "page"},
                "lock_token": token,
            })),
        )
        .await?;
    Ok(())
}

/// Writes down a text that was typed into a page and what became of it.
fn typed(
    shared: &Shared,
    (writer, page): (&Writer, &Page),
    text: &str,
    (ending, found_as_draft): (DraftEnd, Option<bool>),
) -> Result<(), Failure> {
    book(shared)?.pages_typed.push(PageTyped {
        page: page.record.clone(),
        holder: writer.id.clone(),
        text: text.to_owned(),
        ending,
        found_as_draft,
    });
    Ok(())
}

/// Writes down a save or restore the server kept: the version of its answer.
fn kept(
    shared: &Shared,
    page: &Page,
    (answer, text, by): (&Value, &str, &str),
) -> Result<(), Failure> {
    book(shared)?.pages_kept.push(PageKept {
        page: page.record.clone(),
        version: answer["version"].as_i64().ok_or("no version")?,
        text: text.to_owned(),
        by: by.to_owned(),
    });
    Ok(())
}

/// What a save of a page answered: kept, or refused with the text kept as the draft.
async fn refused(
    writer: &mut Writer,
    shared: &Shared,
    page: &Page,
    (reply, text): (&Reply, &str),
) -> Result<(), Failure> {
    if !REFUSED.contains(&reply.code()) {
        return Err(format!("a save was refused with {}: {}", reply.status, reply.body).into());
    }
    let found = draft_of(&mut writer.browser, page).await?.as_deref() == Some(text);
    typed(
        shared,
        (writer, page),
        text,
        (DraftEnd::Refused, Some(found)),
    )
}

/// Types `text` into the page on the version the writer read and saves it until it is kept: a
/// refused save is written down with whether its text was the draft at once, and the text is
/// saved again on the newer version (*Compare and save*).
async fn write(
    writer: &mut Writer,
    shared: &Shared,
    page: &Page,
    text: &str,
) -> Result<(), Failure> {
    for _ in 0..TRIES {
        let seen = version_of(&mut writer.browser, &page.project, &page.id).await?;
        let Some(token) = take(writer, page).await? else {
            tokio::time::sleep(PAUSE).await;
            continue;
        };
        let reply = save(
            &mut writer.browser,
            &page.project,
            &page.id,
            (seen, &token),
            text,
            None,
        )
        .await?;
        if reply.status.is_success() {
            kept(shared, page, (&reply.body, text, &writer.id))?;
            typed(shared, (writer, page), text, (DraftEnd::Saved, None))?;
            let_go(&mut writer.browser, page, &token).await?;
            return Ok(());
        }
        refused(writer, shared, page, (&reply, text)).await?;
        tokio::time::sleep(PAUSE).await;
    }
    Err(format!("{}: a text was not kept after {TRIES} tries", writer.id).into())
}

/// Every writer saves their texts into the pages at the same moments, the first half into the
/// first page and the others into the second.
async fn all_write(
    writers: Vec<Writer>,
    shared: &Shared,
    pages: &[Page],
) -> Result<Vec<Writer>, Failure> {
    let mut writing = JoinSet::new();
    for (number, mut writer) in writers.into_iter().enumerate() {
        let page = pages[number % pages.len()].clone();
        let shared = shared.clone();
        writing.spawn(async move {
            for round in 0..TEXTS {
                let text = format!("Line {round} of {}.", writer.id);
                write(&mut writer, &shared, &page, &text).await?;
            }
            Ok::<Writer, Failure>(writer)
        });
    }
    let mut back = Vec::new();
    while let Some(done) = writing.join_next().await {
        back.push(done??);
    }
    Ok(back)
}

/// The book of the run judged against the database: nothing may be found.
async fn judged(rig: &Rig, shared: &Shared) -> Result<Book, Failure> {
    let book = std::mem::take(&mut *book(shared)?);
    let afterwards = Afterwards {
        now: rig.clock_now().as_second(),
        lease_seconds: bb_core::edit::LEASE_SECONDS,
        purged: false,
    };
    let found = check(&rig.database, &book, &afterwards).await?;
    assert!(found.is_empty(), "{found:#?}");
    Ok(book)
}

/// Two people on one page: the first saves after the second took the page over; the first's text
/// is refused and is their draft at once.
async fn two_on_one_page(
    people: &mut [Writer],
    shared: &Shared,
    page: &Page,
) -> Result<(), Failure> {
    let (first, rest) = people.split_at_mut(1);
    let (one, two) = (&mut first[0], &mut rest[0]);
    let seen = version_of(&mut one.browser, &page.project, &page.id).await?;
    let token = take(one, page).await?.ok_or("the page is free")?;
    take(two, page)
        .await?
        .ok_or("a Project lead may edit anyway")?;
    let text = "Typed while somebody took the page over.";
    let late = save(
        &mut one.browser,
        &page.project,
        &page.id,
        (seen, &token),
        text,
        None,
    )
    .await?;
    assert_eq!(late.code(), "edit.taken-over", "{}", late.body);
    refused(one, shared, page, (&late, text)).await?;
    // *Compare and save*: the text goes in on the newer version.
    write(one, shared, page, text).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_07_ten_people_on_pages_lose_no_text() -> TestResult {
    each_database("doc_07_ten_people_on_pages", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let shared = Shared::default();
        let folders = [
            text_in(
                &created(&mut ada, &acme, "folder", "Specs", None).await?,
                "id",
            )?,
            text_in(
                &created(&mut ada, &acme, "folder", "Old specs", None).await?,
                "id",
            )?,
        ];
        let pages = [
            page(&mut ada, &acme, "Login flow", Some(&folders[0])).await?,
            page(&mut ada, &acme, "Search language", Some(&folders[0])).await?,
        ];
        let mut people = writers(&site, (StartingRole::ProjectLead, "writer")).await?;
        two_on_one_page(&mut people, &shared, &pages[0]).await?;
        // While the ten write, the first page moves between the two folders: its lock covers only
        // its text, so no save is refused for the move.
        let moving = pages[0].clone();
        let to_and_fro = async {
            for turn in 0..TEXTS * 2 {
                let version = version_of(&mut ada, &acme, &moving.id).await?;
                let moved = change(
                    &mut ada,
                    &acme,
                    &moving.id,
                    json!({"version": version, "folder": folders[(turn + 1) % 2]}),
                )
                .await?;
                if moved.code() != "edit.version-changed" {
                    ok(&moved)?;
                }
            }
            Ok::<(), Failure>(())
        };
        let (written, moved) = tokio::join!(all_write(people, &shared, &pages), to_and_fro);
        moved?;
        assert_eq!(written?.len(), PEOPLE);
        let book = judged(&rig, &shared).await?;
        let saves = book
            .pages_typed
            .iter()
            .filter(|each| each.ending == DraftEnd::Saved)
            .count();
        assert_eq!(saves, PEOPLE * TEXTS + 1, "every text was saved once");
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_02_a_restore_while_somebody_edits_asks_compare_and_save() -> TestResult {
    each_database("doc_02_restore_while_editing", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let shared = Shared::default();
        let ada_id = site.org.admin.id.to_string();
        let first = page(&mut ada, &acme, "Release checklist", None).await?;
        let mut admin = Writer {
            browser: ada,
            id: ada_id.clone(),
            editor: "00000000-0000-4000-8000-0000000000ad".to_owned(),
        };
        write(&mut admin, &shared, &first, "The first list.").await?;
        let mut people = writers(&site, (StartingRole::ProjectLead, "editor")).await?;
        // One person read the page; it is restored meanwhile; their save is told of the newer
        // version and their text is their draft.
        let one = &mut people[0];
        let seen = version_of(&mut one.browser, &acme, &first.id).await?;
        let restored = restore_page(&mut admin, &shared, &first).await?;
        assert!(restored > seen);
        let token = take(one, &first).await?.ok_or("the page is free")?;
        let text = "Typed before the restore.";
        let stale = save(
            &mut one.browser,
            &acme,
            &first.id,
            (seen, &token),
            text,
            None,
        )
        .await?;
        assert_eq!(stale.code(), "edit.version-changed", "{}", stale.body);
        assert_eq!(
            stale.body["conflict"]["version"], restored,
            "{}",
            stale.body
        );
        refused(one, &shared, &first, (&stale, text)).await?;
        release(&mut one.browser, &first.record, &token).await?;
        // Then the ten write while the page is restored three times.
        let restoring = async {
            for _ in 0..TEXTS {
                restore_page(&mut admin, &shared, &first).await?;
            }
            Ok::<(), Failure>(())
        };
        let (written, again) = tokio::join!(
            all_write(people, &shared, std::slice::from_ref(&first)),
            restoring
        );
        again?;
        written?;
        let book = judged(&rig, &shared).await?;
        let refused = book
            .pages_typed
            .iter()
            .filter(|each| each.ending == DraftEnd::Refused)
            .count();
        assert!(refused >= 1, "{refused} saves were refused");
        Ok(())
    })
    .await
}

/// Restores the first version with a text under the page's edit lock, taken over when somebody
/// holds it, and writes it down; the version the page has after it.
async fn restore_page(admin: &mut Writer, shared: &Shared, page: &Page) -> Result<i64, Failure> {
    let text = "The first list.";
    for _ in 0..TRIES {
        let Some(token) = take(admin, page).await? else {
            tokio::time::sleep(PAUSE).await;
            continue;
        };
        let version = version_of(&mut admin.browser, &page.project, &page.id).await?;
        let reply = restore(
            &mut admin.browser,
            &page.project,
            &page.id,
            2,
            json!({"version": version, "lock_token": token}),
        )
        .await?;
        if reply.status.is_success() {
            kept(shared, page, (&reply.body, text, &admin.id))?;
            let_go(&mut admin.browser, page, &token).await?;
            return reply.body["version"]
                .as_i64()
                .ok_or_else(|| "no version".into());
        }
        if !REFUSED.contains(&reply.code()) {
            return Err(format!("a restore was refused: {}", reply.body).into());
        }
    }
    Err("the restore was not kept".into())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_07_two_people_locking_one_file_get_one_lock() -> TestResult {
    each_database("doc_07_two_lock_one_file", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let shared = Shared::default();
        let made = upload(
            &mut ada,
            &acme,
            ("folder", None),
            "plan.pdf",
            b"first",
            None,
        )
        .await?;
        let file = text_in(ok(&made)?, "id")?;
        let record = text_in(ok(&made)?, "record_id")?;
        book(&shared)?.uploaded.push(FileUploaded {
            file: record.clone(),
            version: 1,
            by: site.org.admin.id.to_string(),
        });
        let mut people = writers(&site, (StartingRole::TeamMember, "locker")).await?;
        for round in 0..ROUNDS {
            let (first, rest) = people.split_at_mut(2 * round + 1);
            let (one, two) = (&mut first[2 * round], &mut rest[0]);
            let (left, right) = tokio::join!(
                lock_file(&mut one.browser, &acme, &file),
                lock_file(&mut two.browser, &acme, &file),
            );
            let (left, right) = (left?, right?);
            let locked: Vec<String> = [(&left, &one.id), (&right, &two.id)]
                .iter()
                .filter(|(reply, _)| reply.status.is_success())
                .map(|(_, id)| (*id).clone())
                .collect();
            book(&shared)?.file_locks.push(FileLockRace {
                file: record.clone(),
                people: vec![one.id.clone(), two.id.clone()],
                locked: locked.clone(),
            });
            // The other uploads while the file is locked and is refused; the holder uploads a
            // new version, which ends the lock; then the other uploads too.
            let (holder, other) = if locked.first() == Some(&one.id) {
                (one, two)
            } else {
                (two, one)
            };
            let bytes = format!("round {round}");
            let refused = upload(
                &mut other.browser,
                &acme,
                ("document", Some(&file)),
                "plan.pdf",
                bytes.as_bytes(),
                None,
            )
            .await?;
            assert_eq!(refused.code(), "document.file-locked", "{}", refused.body);
            for person in [holder, other] {
                let uploaded = upload(
                    &mut person.browser,
                    &acme,
                    ("document", Some(&file)),
                    "plan.pdf",
                    bytes.as_bytes(),
                    None,
                )
                .await?;
                book(&shared)?.uploaded.push(FileUploaded {
                    file: record.clone(),
                    version: ok(&uploaded)?["version"].as_i64().ok_or("no version")?,
                    by: person.id.clone(),
                });
            }
        }
        judged(&rig, &shared).await?;
        Ok(())
    })
    .await
}

/// What one person typed on a page of the folder, and their save of it.
type InFolder = ((Writer, Page), (String, String));

/// One person saves their page of the folder and lets it go: a text kept is booked as saved; a text
/// refused, only because its page is in the trash with the folder (`TRASHED`), is booked as their
/// draft, read from the database and after the folder is back.
async fn save_in_folder(
    ((mut writer, page), (token, text)): InFolder,
    shared: Shared,
) -> Result<(Writer, Page, String, bool), Failure> {
    let reply = save(
        &mut writer.browser,
        &page.project,
        &page.id,
        (1, &token),
        &text,
        None,
    )
    .await?;
    let saved = reply.status.is_success();
    if saved {
        kept(&shared, &page, (&reply.body, &text, &writer.id))?;
        typed(&shared, (&writer, &page), &text, (DraftEnd::Saved, None))?;
    } else {
        assert!(TRASHED.contains(&reply.code()), "{}", reply.body);
        assert!(
            reply.body["conflict"]["version"].is_null(),
            "{}",
            reply.body
        );
        typed(&shared, (&writer, &page), &text, (DraftEnd::Refused, None))?;
    }
    let_go(&mut writer.browser, &page, &token).await?;
    Ok((writer, page, text, saved))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_08_a_folder_deleted_while_a_page_in_it_is_edited_keeps_the_text_as_a_draft()
-> TestResult {
    each_database("doc_08_folder_deleted_while_edited", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let shared = Shared::default();
        let folder = text_in(
            &created(&mut ada, &acme, "folder", "Meeting notes", None).await?,
            "id",
        )?;
        let mut pages = Vec::new();
        for number in 0..PEOPLE {
            pages.push(page(&mut ada, &acme, &format!("Notes {number}"), Some(&folder)).await?);
        }
        let mut people = writers(&site, (StartingRole::TeamMember, "noter")).await?;
        // Each person opens a page of the folder, and their tab keeps what they type as a draft.
        let mut tokens = Vec::new();
        for (writer, page) in people.iter_mut().zip(&pages) {
            let token = take(writer, page).await?.ok_or("the page is free")?;
            let text = format!("Typed by {}.", writer.id);
            let drafted = writer
                .browser
                .send(
                    "PUT",
                    DRAFTS,
                    Some(json!({
                        "target": {
                            "record": {"kind": "document", "id": page.record},
                            "part": "page",
                        },
                        "draft": {"text": text, "base_version": 1},
                    })),
                )
                .await?;
            assert!(drafted.status.is_success(), "{}", drafted.body);
            tokens.push((token, text));
            book(&shared)?
                .trashed_while_edited
                .push(page.record.clone());
        }
        // One saves before the folder is deleted, the last one after it, and the others while it
        // is deleted: the first text is kept, the last is refused, and nothing is half-saved.
        let path = format!("{}/{folder}", documents(&acme));
        let mut writing = people.into_iter().zip(pages).zip(tokens);
        let first = writing.next().ok_or("ten people")?;
        let last = writing.next_back().ok_or("ten people")?;
        let mut after = vec![save_in_folder(first, shared.clone()).await?];
        assert!(after[0].3, "a save before the folder is deleted is kept");
        let mut saving = JoinSet::new();
        for one in writing {
            saving.spawn(save_in_folder(one, shared.clone()));
        }
        let deleted = ada.send("DELETE", &path, None).await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        while let Some(done) = saving.join_next().await {
            after.push(done??);
        }
        let refused = save_in_folder(last, shared.clone()).await?;
        assert!(!refused.3, "a save after the folder is deleted is refused");
        after.push(refused);
        judged(&rig, &shared).await?;
        // The folder comes back from the trash, and each refused text is its person's draft.
        ok(&ada.send("POST", &format!("{path}/restore"), None).await?)?;
        for (mut writer, page, text, saved) in after {
            if !saved {
                let draft = draft_of(&mut writer.browser, &page).await?;
                assert_eq!(draft.as_deref(), Some(text.as_str()));
            }
        }
        Ok(())
    })
    .await
}

/// The IDs a read of the documents of a project names: the folders and documents at the top, in
/// the folder, and the pages read one by one.
async fn read_all(
    browser: &mut Browser,
    project: &str,
    (folder, inside): (&str, &[String]),
) -> Result<Vec<String>, Failure> {
    let mut saw = Vec::new();
    let paths = [
        documents(project),
        format!("{}?folder={folder}", documents(project)),
    ];
    for path in paths {
        let listed = browser.send("GET", &path, None).await?;
        if listed.status.is_success() {
            saw.extend(
                listed.body["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item["id"].as_str().map(str::to_owned)),
            );
        }
    }
    for id in inside {
        if get(browser, project, id).await?.status.is_success() {
            saw.push(id.clone());
        }
    }
    Ok(saw)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_03_a_restriction_set_under_load_leaks_nothing() -> TestResult {
    each_database("doc_03_restriction_under_load", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let shared = Shared::default();
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let folder = text_in(
            &created(&mut ada, &acme, "folder", "Design", None).await?,
            "id",
        )?;
        let mut inside = vec![folder.clone()];
        for name in ["Wireframes", "Colors"] {
            inside.push(page(&mut ada, &acme, name, Some(&folder)).await?.id);
        }
        created(&mut ada, &acme, "page", "Welcome", None).await?;
        book(&shared)?.restricted = inside.clone();
        let people = writers(&site, (StartingRole::TeamMember, "reader")).await?;
        // Half of the readers are in the group of the restriction.
        let mut members = Vec::new();
        for writer in people.iter().take(PEOPLE / 2) {
            let id = writer.id.parse().map_err(|_| "a person ID")?;
            site.org.add_to_group(design, id).await?;
            members.push(writer.id.clone());
        }
        let done = Arc::new(AtomicBool::new(false));
        let mut reading = JoinSet::new();
        for mut writer in people {
            let (shared, done, acme, folder, inside) = (
                shared.clone(),
                done.clone(),
                acme.clone(),
                folder.clone(),
                inside.clone(),
            );
            let kept_out = !members.contains(&writer.id);
            reading.spawn(async move {
                for _ in 0..TRIES {
                    // Only a read sent after the restriction was answered must not see inside.
                    let after = done.load(Ordering::SeqCst);
                    let saw = read_all(&mut writer.browser, &acme, (&folder, &inside)).await?;
                    if after {
                        book(&shared)?.documents_read.push(DocumentsRead {
                            person: writer.id.clone(),
                            kept_out,
                            saw,
                        });
                    }
                }
                Ok::<(), Failure>(())
            });
        }
        let version = version_of(&mut ada, &acme, &folder).await?;
        let groups = vec![design.to_string()];
        let answer = ada
            .send(
                "PUT",
                &format!("{}/{folder}/restriction", documents(&acme)),
                Some(json!({"version": version, "groups": groups, "kept_from_ai": true})),
            )
            .await?;
        ok(&answer)?;
        done.store(true, Ordering::SeqCst);
        while let Some(finished) = reading.join_next().await {
            finished??;
        }
        let book = judged(&rig, &shared).await?;
        assert!(
            book.documents_read.iter().any(|read| read.kept_out),
            "somebody outside the group read after the restriction"
        );
        Ok(())
    })
    .await
}

/// Ten people taking one page over at once: a test of the lock store more than of a rule of the
/// run.
#[path = "concurrent_take_overs.rs"]
mod take_overs;
