//! The virus check in the use cases (ATT-05, ADR-0052), on the in-memory store with the fake
//! scanner: who is told of a file held back, and how a scanner that does not answer is tried again.
//! The flows over HTTP on both databases, with Bugaboo's client and a fake daemon, are in
//! `bb-server` (`files_http_check.rs`).

use bb_core::file_check::{CHECK_WAIT_FIRST, CheckState};
use bb_core::notification::NotificationKind;
use bb_core::sign_in::SecurityAction;
use jiff::Timestamp;

use super::fake_scanner::HARMFUL;
use super::notifications::{Crew, kinds};
use super::scenarios::{text, token};
use super::scenarios_files::{A_FILE, the_check_on};
use super::world::{Outcome, World};
use crate::files::{AttachmentView, IssueFiles, IssueFilesQuery, issue_files};
use crate::jobs::JobKind;

/// A file `bytes` that the session `who` adds to the issue of the crew.
async fn add(crew: &Crew, who: &str, bytes: &[u8]) -> Result<AttachmentView, String> {
    let started = crate::files::start_upload(
        &crew.world.ctx(),
        crate::files::StartUploadQuery {
            session_token: who.to_owned(),
            issue: crew.issue.to_string(),
            comment: None,
            name: "report.txt".to_owned(),
            size: bytes.len() as u64,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    crate::files::send_part(
        &crew.world.ctx(),
        crate::files::SendPartQuery {
            session_token: who.to_owned(),
            upload: started.id,
            offset: 0,
            bytes: bytes.to_vec(),
        },
    )
    .await
    .map_err(text)?;
    let added = crate::files::finish_upload(
        &crew.world.ctx(),
        crate::files::FinishUpload {
            session_token: who.to_owned(),
            upload: started.id,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    crew.world.clock.advance(1);
    Ok(added)
}

async fn run_jobs(world: &World) -> Result<(), String> {
    while world.ctx().run_due_jobs().await.map_err(text)? > 0 {}
    Ok(())
}

/// The moments the tries of the check that wait are due.
fn queued_checks(world: &World) -> Vec<Timestamp> {
    let kind = JobKind::CheckFile.code();
    world.store.read(|state| {
        state
            .jobs
            .iter()
            .filter(|job| job.kind.as_str() == kind)
            .map(|job| job.run_at)
            .collect()
    })
}

async fn files(crew: &Crew) -> Result<IssueFiles, String> {
    Ok(issue_files(
        &crew.world.ctx(),
        IssueFilesQuery {
            session_token: token(&crew.world),
            issue: crew.issue.to_string(),
        },
    )
    .await
    .map_err(text)?
    .into_value())
}

#[tokio::test]
async fn att_05_a_held_back_file_tells_the_person_who_added_it_and_the_administrators_only()
-> Outcome {
    let crew = Crew::new().await?;
    the_check_on(&crew.world).await?;
    let (ada, bob, carol) = (
        token(&crew.world),
        crew.bob.session_token.clone(),
        crew.carol.session_token.clone(),
    );
    let added = add(&crew, &bob, HARMFUL).await?;
    assert_eq!(added.check, CheckState::Waiting);
    run_jobs(&crew.world).await?;
    let listed = files(&crew).await?;
    assert_eq!(listed.items[0].check, CheckState::HeldBack);
    assert_eq!(listed.items[0].preview_link, None);
    assert_eq!(
        kinds(&crew.heard(&bob).await?),
        [NotificationKind::FileHeldBack]
    );
    assert!(kinds(&crew.heard(&ada).await?).contains(&NotificationKind::VirusFound));
    assert!(crew.heard(&carol).await?.is_empty());
    let logged = crew.world.store.lock().log.iter().any(|entry| {
        entry.action == SecurityAction::FileHeldBack && entry.person == Some(crew.bob.person.id)
    });
    assert!(logged, "the security log names the person who added it");
    Ok(())
}

#[tokio::test]
async fn att_05_a_scanner_that_does_not_answer_is_tried_after_a_wait_that_doubles() -> Outcome {
    let crew = Crew::new().await?;
    let world = &crew.world;
    the_check_on(world).await?;
    world.scanner.down(true);
    let ada = token(world);
    add(&crew, &crew.bob.session_token, A_FILE).await?;
    run_jobs(world).await?;
    let first = world.ctx().now();
    assert_eq!(queued_checks(world), [first.checked_add(CHECK_WAIT_FIRST)?]);
    let told = |heard: &[crate::notifications::NotificationItem]| {
        kinds(heard)
            .iter()
            .filter(|kind| **kind == NotificationKind::FilesWaitForCheck)
            .count()
    };
    assert_eq!(told(&crew.heard(&ada).await?), 1);
    world.clock.advance(CHECK_WAIT_FIRST.as_secs());
    run_jobs(world).await?;
    let second = world.ctx().now();
    assert_eq!(
        queued_checks(world),
        [second.checked_add(CHECK_WAIT_FIRST.checked_mul(2).ok_or("a wait")?)?]
    );
    // The administrators are told once, not at every try.
    assert_eq!(told(&crew.heard(&ada).await?), 1);
    assert_eq!(files(&crew).await?.items[0].check, CheckState::Waiting);
    world.scanner.down(false);
    world.clock.advance(2 * CHECK_WAIT_FIRST.as_secs());
    run_jobs(world).await?;
    assert_eq!(files(&crew).await?.items[0].check, CheckState::Clean);
    assert!(queued_checks(world).is_empty());
    Ok(())
}
