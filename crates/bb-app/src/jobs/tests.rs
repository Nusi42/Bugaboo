//! The tests of the queue: the rhythm of the daily kinds and how a failure is judged.

use bb_core::ErrorCode;

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn adr_0017_a_quiet_kind_comes_next_at_the_quiet_hour_of_the_zone_and_the_others_a_day_later() {
    let berlin = TimeZone::get("Europe/Berlin").unwrap();
    // 01:30 in Berlin (winter, UTC+1): the quiet hour of the same night.
    let night = at("2026-01-10T00:30:00Z");
    assert_eq!(
        Rhythm::QuietHour.next_round(night, &berlin).unwrap(),
        at("2026-01-10T02:00:00Z")
    );
    // Just after the quiet hour: the one of the next night.
    let after = at("2026-01-10T02:00:00Z");
    assert_eq!(
        Rhythm::QuietHour.next_round(after, &berlin).unwrap(),
        at("2026-01-11T02:00:00Z")
    );
    // Summer time (UTC+2).
    assert_eq!(
        Rhythm::QuietHour
            .next_round(at("2026-07-01T12:00:00Z"), &berlin)
            .unwrap(),
        at("2026-07-02T01:00:00Z")
    );
    assert_eq!(
        Rhythm::FromTheStart.next_round(night, &berlin).unwrap(),
        night.checked_add(DAILY).unwrap()
    );
}

#[test]
fn adr_0017_only_the_statistics_the_backups_the_large_purges_and_the_stored_files_wait() {
    let now = at("2026-01-10T12:00:00Z");
    let quiet = [
        JobKind::RefreshStatistics,
        JobKind::BackupsDaily,
        JobKind::PruneSecurityLog,
        JobKind::PurgeDeadJobs,
        JobKind::CheckStoredFiles,
    ];
    for kind in JobKind::daily() {
        let first = kind.rhythm().first_round(now).unwrap();
        if quiet.contains(&kind) {
            assert_eq!(first, now.checked_add(QUIET_KIND_AFTER_START).unwrap());
        } else {
            assert_eq!(first, now, "{}", kind.code());
        }
    }
}

#[test]
fn adr_0017_a_job_that_met_the_busy_database_is_tried_again_and_a_refusal_is_not() {
    let now = at("2026-01-10T12:00:00Z");
    let job = Job {
        id: JobId::generate(&mut crate::context::SystemIds).unwrap(),
        kind: JobKind::ManyChangesStep.name().unwrap(),
        payload: Value::Null,
        run_at: now,
        attempts: 1,
        max_attempts: JOB_ATTEMPTS_MAX,
        state: bb_core::job::JobState::Queued,
        lease_owner: None,
        lease_until: None,
        last_failure: None,
        created_at: now,
    };
    let busy = JobFailure::of(&AppError::busy(), FAILED, &job);
    assert_eq!(busy.kind, FailureKind::Temporary);
    let refused = JobFailure::of(&AppError::Refused(ErrorCode::Forbidden), FAILED, &job);
    assert_eq!(refused.kind, FailureKind::Permanent);
}
