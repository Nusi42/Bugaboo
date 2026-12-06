//! Keeping and deleting (PRIV-05, M1-F21, M1-F43, M1-F61): the jobs remove what outlived its keep
//! period, and each is safe to run again (ADR-0017).

use std::sync::{Arc, Mutex, PoisonError};

use bb_core::job::JobState;
use bb_core::settings::SettingValue;
use bb_core::settings::keeping::{KEEPING_DEAD_JOB_DAYS, KEEPING_NOTIFICATION_DAYS};
use bb_core::time::SECONDS_PER_DAY;
use serde_json::json;

use super::notifications::{Change, Crew, Status};
use super::scenarios::{text, token};
use super::world::{Outcome, World};
use crate::jobs::{JobKind, JobStore as _};
use crate::server_log::ServerLogFile;
use crate::settings::{ChangeSetting, SettingsScope, change_setting};

/// A log file that keeps what it was asked.
#[derive(Clone, Default)]
struct FakeLogFile(Arc<Mutex<Vec<(u64, u32)>>>);

impl ServerLogFile for FakeLogFile {
    fn rotate(&self, max_bytes: u64, keep_files: u32) -> std::io::Result<bool> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((max_bytes, keep_files));
        Ok(true)
    }
}

/// The starting value of a keep period in days.
fn days_of(setting: &bb_core::settings::Setting<bb_core::settings::Integer>) -> i64 {
    setting.definition().default_integer().unwrap_or_default()
}

async fn run_jobs(world: &World) -> Result<(), String> {
    loop {
        if world.ctx().run_due_jobs().await.map_err(text)? == 0 {
            return Ok(());
        }
    }
}

#[tokio::test]
async fn priv_05_notifications_older_than_ninety_days_are_deleted_by_the_job_and_only_those()
-> Outcome {
    let mut crew = Crew::new().await?;
    let (ada, bob) = (token(&crew.world), crew.bob.session_token.clone());
    crew.change(&bob, Change::Status(Status::Done)).await?;
    assert_eq!(crew.heard(&ada).await?.len(), 1);
    let world = &crew.world;
    // A day before the 90 days are over, the job leaves it alone.
    world
        .clock
        .advance((days_of(&KEEPING_NOTIFICATION_DAYS) - 1) * SECONDS_PER_DAY);
    world.ctx().start_daily_jobs().await?;
    run_jobs(world).await?;
    assert_eq!(world.store.lock().state.notifications.len(), 1);
    // A day later it goes, and a second round has nothing more to delete.
    world.clock.advance(2 * SECONDS_PER_DAY);
    world.ctx().start_daily_jobs().await?;
    run_jobs(world).await?;
    assert_eq!(world.store.lock().state.notifications.len(), 0);
    assert_eq!(world.ctx().purge_old_notifications().await?, 0);
    Ok(())
}

#[tokio::test]
async fn priv_05_a_dead_job_loses_its_payload_after_its_period() -> Outcome {
    let world = World::new().await?;
    let id = bb_core::id::JobId::generate(&mut bb_core::id::SequentialIds::default())?;
    let now = world.ctx().now();
    world
        .store
        .queue_job(
            id,
            &JobKind::MailSend.name()?,
            &json!({"what": "changes"}),
            now,
            now,
        )
        .await
        .map_err(|error| format!("{error:?}"))?;
    world.store.lock().state.jobs[0].state = JobState::Dead;
    assert_eq!(world.ctx().purge_old_dead_jobs().await?, 0);
    world
        .clock
        .advance((days_of(&KEEPING_DEAD_JOB_DAYS) + 1) * SECONDS_PER_DAY);
    assert_eq!(world.ctx().purge_old_dead_jobs().await?, 1);
    assert!(
        !world.store.lock().state.jobs.iter().any(|job| job.id == id),
        "the job went with its payload"
    );
    assert_eq!(
        world.ctx().purge_old_dead_jobs().await?,
        0,
        "safe to run again"
    );
    Ok(())
}

#[tokio::test]
async fn m1_f21_the_security_log_keeps_the_days_the_setting_says() -> Outcome {
    let world = World::new().await?;
    let entries = world.store.log_count();
    assert!(entries > 0, "setting the world up wrote entries");
    // The year of the setting has not passed: nothing goes.
    assert_eq!(world.ctx().prune_old_security_log().await?, 0);
    world.clock.advance(400 * SECONDS_PER_DAY);
    // A new entry stays whatever the age of the others.
    world
        .ctx()
        .note(bb_core::sign_in::SecurityAction::SignInFailed, None, None)
        .await;
    let gone = world.ctx().prune_old_security_log().await?;
    assert_eq!(
        world.store.log_count(),
        entries + 1 - usize::try_from(gone)?
    );
    assert!(gone > 0);
    assert_eq!(world.ctx().prune_old_security_log().await?, 0);
    Ok(())
}

#[tokio::test]
async fn m1_f21_a_longer_keep_period_of_the_security_log_keeps_more() -> Outcome {
    let world = World::new().await?;
    change_setting(
        &world.ctx(),
        ChangeSetting {
            version: None,
            session_token: token(&world),
            scope: SettingsScope::Organization,
            key: "security.log-keep-days".to_owned(),
            value: SettingValue::Integer(1000),
        },
    )
    .await?;
    world.clock.advance(400 * SECONDS_PER_DAY);
    world
        .ctx()
        .note(bb_core::sign_in::SecurityAction::SignInFailed, None, None)
        .await;
    assert_eq!(world.ctx().prune_old_security_log().await?, 0);
    Ok(())
}

#[tokio::test]
async fn m1_f43_the_job_removes_the_sessions_nobody_can_use() -> Outcome {
    let world = World::new().await?;
    let sessions = || world.store.lock().state.sessions.len();
    assert_eq!(sessions(), 1);
    world.clock.advance(2 * SECONDS_PER_DAY);
    world.ctx().start_daily_jobs().await?;
    run_jobs(&world).await?;
    assert_eq!(sessions(), 0, "a session lasts a day at most");
    world.ctx().purge_dead_sessions().await?;
    assert_eq!(sessions(), 0);
    Ok(())
}

#[tokio::test]
async fn m1_f61_the_job_asks_the_log_file_to_rotate_with_the_size_and_the_files_of_the_settings()
-> Outcome {
    let file = FakeLogFile::default();
    let mut world = World::new().await?;
    world.services = world.services.with_server_log(Arc::new(file.clone()));
    world.ctx().start_daily_jobs().await?;
    run_jobs(&world).await?;
    let asked = file
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(asked, [(20 * 1_048_576, 5)], "the starting values");
    for (key, value) in [
        ("logs.server-log-megabytes", 3),
        ("logs.server-log-files", 2),
    ] {
        change_setting(
            &world.ctx(),
            ChangeSetting {
                version: None,
                session_token: token(&world),
                scope: SettingsScope::Organization,
                key: key.to_owned(),
                value: SettingValue::Integer(value),
            },
        )
        .await?;
    }
    world.clock.advance(SECONDS_PER_DAY + 1);
    run_jobs(&world).await?;
    let asked = file
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(asked.last(), Some(&(3 * 1_048_576, 2)));
    Ok(())
}

#[tokio::test]
async fn m1_f61_a_server_that_logs_to_its_console_has_nothing_to_rotate() -> Outcome {
    let world = World::new().await?;
    assert!(!world.ctx().rotate_old_server_log().await?);
    Ok(())
}

#[test]
fn priv_05_every_kind_of_data_has_one_row_and_one_group() {
    use std::collections::BTreeSet;

    use bb_core::keeping::{KEEP_KINDS, KeepGroup};

    // Each row Bugaboo deletes by itself has exactly one daily job; a business record has none.
    for row in KEEP_KINDS {
        let jobs: Vec<_> = JobKind::ALL
            .iter()
            .filter(|kind| kind.keeps().contains(&row.kind))
            .collect();
        match row.group {
            KeepGroup::ByItself => {
                assert_eq!(jobs.len(), 1, "{} needs one job", row.kind.code());
                assert!(jobs[0].is_daily(), "{}", jobs[0].code());
            }
            KeepGroup::ByAnAdministrator => {
                assert!(jobs.is_empty(), "a job deletes {}", row.kind.code());
            }
        }
    }
    // A daily job without a row deletes nothing past a keep period: these seven only (a file lock
    // ends after its days, a state of a file and no data kept: ADR-0045, amendment 2026-12-04).
    let without_rows: BTreeSet<_> = JobKind::daily()
        .filter(|kind| kind.keeps().is_empty())
        .collect();
    assert_eq!(
        without_rows,
        BTreeSet::from([
            JobKind::CatchUpHistory,
            JobKind::RefreshStatistics,
            JobKind::RotateServerLog,
            JobKind::ResumeRemovals,
            JobKind::SearchMailFindDue,
            JobKind::CheckStoredFiles,
            JobKind::EndFileLocks,
        ])
    );
}

/// `count` jobs that gave up long ago, for the steps of the purge.
fn dead_jobs(world: &World, count: usize) -> Result<(), String> {
    let mut ids = bb_core::id::SequentialIds::default();
    let start = world.ctx().now();
    let mut store = world.store.lock();
    for _ in 0..count {
        store.state.jobs.push(bb_core::job::Job {
            id: bb_core::id::JobId::generate(&mut ids).map_err(text)?,
            kind: JobKind::MailSend.name().map_err(text)?,
            payload: json!({"what": "changes"}),
            run_at: start,
            attempts: 5,
            max_attempts: 5,
            state: JobState::Dead,
            lease_owner: None,
            lease_until: None,
            last_failure: None,
            created_at: start,
        });
    }
    Ok(())
}

#[tokio::test]
async fn priv_05_each_purge_deletes_in_steps_and_queues_the_next_step_after_a_pause() -> Outcome {
    use crate::keeping::{KEEP_STEP_PAUSE, KEEP_STEP_ROWS};

    let world = World::new().await?;
    let many = usize::try_from(KEEP_STEP_ROWS)? * 2 + 5;
    dead_jobs(&world, many)?;
    let dead = || {
        world
            .store
            .lock()
            .state
            .jobs
            .iter()
            .filter(|job| job.state == JobState::Dead)
            .count()
    };
    let purges = || -> Vec<jiff::Timestamp> {
        let kind = JobKind::PurgeDeadJobs.name().ok();
        world
            .store
            .lock()
            .state
            .jobs
            .iter()
            .filter(|job| Some(&job.kind) == kind.as_ref())
            .map(|job| job.run_at)
            .collect()
    };
    world
        .clock
        .advance((days_of(&KEEPING_DEAD_JOB_DAYS) + 1) * SECONDS_PER_DAY);
    // One step deletes one step's rows and queues the next step after a pause, so the writes of
    // people get the database between two steps.
    let step = world.ctx().keep_step(JobKind::PurgeDeadJobs).await?;
    assert_eq!((step.rows, step.more), (KEEP_STEP_ROWS, true));
    let left = many - usize::try_from(KEEP_STEP_ROWS)?;
    assert_eq!(dead(), left);
    let next = world
        .ctx()
        .now()
        .checked_add(KEEP_STEP_PAUSE)
        .map_err(text)?;
    assert_eq!(purges(), vec![next]);
    // Before the pause is over, nothing more goes.
    run_jobs(&world).await?;
    assert_eq!(dead(), left);
    // Each pause lets one more step run; the last one queues no further step.
    for _ in 0..many {
        if dead() == 0 {
            break;
        }
        world.clock.advance(KEEP_STEP_PAUSE.as_secs());
        run_jobs(&world).await?;
    }
    assert_eq!(dead(), 0);
    assert!(purges().len() <= 1, "at most the next daily round waits");
    Ok(())
}

#[tokio::test]
async fn priv_05_a_deletion_stopped_after_a_step_has_written_down_what_that_step_deleted() -> Outcome
{
    use bb_core::event::{EntityRef, RecordKind};
    use bb_core::id::UserId;
    use bb_core::keeping::KeepKind;
    use bb_core::sign_in::SecurityAction;

    use crate::keeping::{DeleteOldRecords, KEEP_STEP_ROWS, OldRecordsQuery};

    let world = World::new().await?;
    let ada = world.admin.person.id;
    let bea = UserId::from_random([9; 16]);
    let long_ago = jiff::civil::Date::new(2000, 1, 3)?;
    // The first step takes all of Ada's entries and some of Bea's.
    let (of_ada, of_bea) = (
        KEEP_STEP_ROWS / 2 + KEEP_STEP_ROWS / 10,
        KEEP_STEP_ROWS / 2 + KEEP_STEP_ROWS / 10,
    );
    for _ in 0..of_ada {
        world.store.book(ada, long_ago, 30);
    }
    for _ in 0..of_bea {
        world.store.book(bea, long_ago, 30);
    }
    let before = crate::keeping::old_records(
        &world.ctx(),
        OldRecordsQuery {
            session_token: token(&world),
            kind: KeepKind::TimeEntries,
            project: None,
        },
    )
    .await?
    .into_value()
    .before
    .to_string();
    let delete = async || {
        crate::keeping::delete_old_records(
            &world.ctx(),
            DeleteOldRecords {
                session_token: token(&world),
                kind: KeepKind::TimeEntries,
                person: None,
                before: before.clone(),
                project: None,
            },
        )
        .await
    };
    let written = |world: &World| -> Vec<Option<EntityRef>> {
        world
            .store
            .lock()
            .log
            .iter()
            .filter(|entry| entry.action == SecurityAction::TimeEntriesDeleted)
            .map(|entry| entry.subject.clone())
            .collect()
    };
    let about = |person: UserId| Some(crate::auth::entity(RecordKind::Person, person));
    // The request stops after its first step, as one cut off at its time limit does.
    world.store.keep_a_change_busy_after(1);
    assert!(delete().await.is_err());
    let left = world.store.lock().state.time_entries.len();
    assert_eq!(
        u64::try_from(left)?,
        of_ada + of_bea - KEEP_STEP_ROWS,
        "one step went"
    );
    // That step is written down, for each person whose entries it deleted, and nothing more.
    let first = written(&world);
    assert_eq!(first.len(), 2, "{first:?}");
    assert!(first.contains(&about(ada)) && first.contains(&about(bea)));
    // Asked again with the same date, the rest goes, written down too.
    let deleted = delete().await?.into_value();
    assert_eq!(deleted.deleted, u64::try_from(left)?);
    assert!(world.store.lock().state.time_entries.is_empty());
    assert_eq!(written(&world)[2..], [about(bea)]);
    Ok(())
}

#[tokio::test]
async fn priv_05_every_purge_is_safe_to_run_again() -> Outcome {
    let world = World::new().await?;
    world.clock.advance(800 * SECONDS_PER_DAY);
    let deleting: Vec<_> = JobKind::daily()
        .filter(|kind| !kind.keeps().is_empty())
        .collect();
    for kind in &deleting {
        world.ctx().keep_step(*kind).await?;
    }
    for kind in &deleting {
        let again = world.ctx().keep_step(*kind).await?;
        assert_eq!(again.rows, 0, "{} deleted again", kind.code());
        assert!(!again.more);
    }
    Ok(())
}

#[tokio::test]
async fn priv_05_no_purge_takes_a_business_record() -> Outcome {
    let world = World::new().await?;
    let person = world.admin.person.id;
    // Far older than the ten years of the start: past its keep period now.
    let long_ago = jiff::civil::Date::new(2000, 1, 3)?;
    world.store.book(person, long_ago, 30);
    let deleting: Vec<_> = JobKind::daily()
        .filter(|kind| !kind.keeps().is_empty())
        .collect();
    for kind in deleting {
        world.ctx().keep_step(kind).await?;
    }
    assert_eq!(
        world.store.lock().state.time_entries.len(),
        1,
        "a time entry is deleted only by an administrator"
    );
    // Neither can the use case of old records be pointed at a kind Bugaboo deletes by itself.
    let refused = crate::keeping::old_records(
        &world.ctx(),
        crate::keeping::OldRecordsQuery {
            session_token: token(&world),
            kind: bb_core::keeping::KeepKind::Notifications,
            project: None,
        },
    )
    .await;
    assert!(matches!(
        refused,
        Err(crate::auth::AppError::Refused(bb_core::ErrorCode::NotFound))
    ));
    let old = crate::keeping::old_records(
        &world.ctx(),
        crate::keeping::OldRecordsQuery {
            session_token: token(&world),
            kind: bb_core::keeping::KeepKind::TimeEntries,
            project: None,
        },
    )
    .await?
    .into_value();
    assert_eq!(old.total, 1);
    let deleted = crate::keeping::delete_old_records(
        &world.ctx(),
        crate::keeping::DeleteOldRecords {
            session_token: token(&world),
            kind: bb_core::keeping::KeepKind::TimeEntries,
            person: None,
            before: old.before.to_string(),
            project: None,
        },
    )
    .await?
    .into_value();
    assert_eq!(deleted.deleted, 1);
    assert!(world.store.lock().state.time_entries.is_empty());
    Ok(())
}

#[tokio::test]
async fn priv_05_the_port_of_keep_periods_answers_with_the_organizations_settings() -> Outcome {
    use bb_core::keeping::{KeepKind, KeptUntil};
    use jiff::civil::date;

    use crate::ports::KeepPeriods as _;

    let world = World::new().await?;
    let recorded = date(2026, 3, 10);
    let periods = world.ctx().keep_periods().await?;
    // The starting periods: ten years for time entries, a month for the trash.
    assert_eq!(
        periods.kept_until(KeepKind::TimeEntries, recorded),
        KeptUntil::Day(date(2036, 3, 11))
    );
    assert_eq!(
        periods.kept_until(KeepKind::Trash, recorded),
        KeptUntil::Day(date(2026, 4, 10))
    );
    // The organization keeps time entries for eight years: the port follows the setting.
    change_setting(
        &world.ctx(),
        ChangeSetting {
            version: None,
            session_token: token(&world),
            scope: SettingsScope::Organization,
            key: bb_core::settings::keeping::KEEPING_TIME_ENTRY_YEARS
                .definition()
                .key()
                .to_owned(),
            value: SettingValue::Integer(8),
        },
    )
    .await?;
    let periods = world.ctx().keep_periods().await?;
    assert_eq!(
        periods.kept_until(KeepKind::TimeEntries, recorded),
        KeptUntil::Day(date(2034, 3, 11))
    );
    Ok(())
}

#[tokio::test]
async fn priv_05_the_table_the_rules_and_the_port_agree_on_how_long_each_kind_is_kept() -> Outcome {
    use bb_core::keeping::{KEEP_KINDS, KeptUntil, keep_table};
    use bb_core::message::Message;
    use jiff::civil::date;

    use crate::keeping::{KeepRulesQuery, keep_rules};
    use crate::ports::KeepPeriods as _;

    let world = World::new().await?;
    let rules = keep_rules(
        &world.ctx(),
        KeepRulesQuery {
            session_token: token(&world),
        },
    )
    .await?
    .into_value();
    let periods = world.ctx().keep_periods().await?;
    let layers = bb_core::settings::Layers::default();
    let table = keep_table();
    for (row, view) in KEEP_KINDS.iter().zip(&rules.rules) {
        assert_eq!(view.kind, row.kind);
        // The page of the rules and the port answer from the one source.
        assert_eq!(view.fixed_end, row.fixed_end(), "{}", row.kind.code());
        let until = periods.kept_until(row.kind, date(2026, 3, 10));
        assert_eq!(
            matches!(until, KeptUntil::Day(_)),
            view.fixed_end,
            "{}",
            row.kind.code()
        );
        // The table of the user docs says the same.
        let line = format!(
            "| {} | {} |",
            Message::from(row.kind.name()).render(),
            row.kept_for(&layers).render()
        );
        assert!(table.contains(&line), "{line}");
        let plain = row.length(&layers).words().render();
        assert_eq!(
            row.kept_for(&layers).render() == plain,
            row.fixed_end(),
            "{}",
            row.kind.code()
        );
    }
    assert!(!bb_core::keeping::rule(bb_core::keeping::KeepKind::Backups).fixed_end());
    Ok(())
}

#[test]
fn priv_05_the_purge_of_sessions_and_the_count_of_their_period_cut_at_the_same_moment() {
    use bb_core::keeping::{KeepKind, rule};
    use bb_core::settings::Layers;
    use bb_core::settings::SECURITY_SESSION_ABSOLUTE_HOURS;
    let layers = Layers::default();
    let hours = layers.number(&SECURITY_SESSION_ABSOLUTE_HOURS);
    let settings = crate::auth::AuthSettings {
        session_idle_minutes: 30,
        session_absolute_hours: hours,
        sign_up_enabled: false,
        sign_up_domains: String::new(),
        access_key_default_days: 30,
        access_key_longest_days: 365,
    };
    // A moment with a fraction of a second, as the clock of a server has.
    let now: jiff::Timestamp = "2027-01-15T08:00:00.75Z".parse().unwrap();
    let counted = rule(KeepKind::Sessions)
        .cutoff(&layers, now, &jiff::tz::TimeZone::UTC)
        .unwrap();
    assert_eq!(crate::auth::life_ended_before(&settings, now), counted);
}
