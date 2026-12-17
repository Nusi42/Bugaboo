//! The queue of background jobs as the use cases see it (ADR-0017): what puts a job in the queue,
//! and what a runner needs to take a job, report it done or report it failed.
//!
//! A job is a kind and a payload. The kinds are named once, here, and [`Ctx::run_due_jobs`] is the
//! one place that says which use case does the work of which kind, so a runner (`bb-jobs`) knows
//! nothing of them.

mod daily;
use daily::next_whole_hour;
mod lane;
pub(crate) mod lease;
mod one_off;

pub use lane::{Lane, LaneKinds};

use std::future::Future;

use bb_core::id::JobId;
use bb_core::job::{FailureKind, FailureOutcome, Job};
use bb_core::technical::TechnicalName;
use bb_core::wording::Region;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;

use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::ports::ChangeStore;
use crate::store_macros::{queries, reads, writes};

/// How many starts a job gets before it goes to the dead-letter list.
pub const JOB_ATTEMPTS_MAX: u32 = 5;

bb_core::words! {
    /// The kinds of job, each with the name the queue stores. [`JobKind::is_daily`] says which
    /// come back every day; `Ctx::do_job` routes by it, and `Ctx::job_gave_up` ends a dead job
    /// of a kind that is not daily; these matches have no catch-all, so a new kind has to be given
    /// its work and its end there.
    pub enum JobKind {
        /// One step of a change to many issues; the payload names the run.
        ManyChangesStep => "many-changes.step",
        /// One step of giving the issues of a project new IDs after its mode of IDs changed
        /// (`issues::ids`); the payload names the project and the person who changed the mode.
        RenewIds => "issues.renew-ids",
        /// Clearing what outlived its keep period (drafts, notes for people who were editing, lock
        /// rows that ran out): the use case `purge_drafts`.
        PurgeDrafts => "editing.purge-drafts",
        /// The history catching up with the events (M3-F71): `Ctx::catch_up_history`.
        CatchUpHistory => "history.catch-up",
        /// One e-mail (`notifications`): the payload names the kind of e-mail, who gets it and
        /// about what. Queued by the reader of notifications and by signing up.
        MailSend => "mail.send",
        /// Deleting the notifications that outlived their keep period (PRIV-05).
        PurgeNotifications => "notifications.purge",
        /// Deleting the jobs that gave up longer ago than their keep period, with their payload
        /// (M1-F21, ADR-0045).
        PurgeDeadJobs => "jobs.purge-dead",
        /// Deleting the oldest blocks of the security log that outlived its keep period (M1-F21).
        PruneSecurityLog => "security-log.prune",
        /// Deleting the away times whose last day is more than a year ago, with their notes and
        /// everything that tells about them (ADR-0017, amendment M8): `delete_old_away_times`.
        DeleteOldAwayTimes => "work-times.delete-old-away-times",
        /// Deleting the sessions nobody can use any more and the links of finished sign-ups
        /// (M1-F43).
        PurgeSessions => "sessions.purge",
        /// Starting a new file of the log of a server that has no console (M1-F61).
        RotateServerLog => "server-log.rotate",
        /// The preview of an attachment, made in a process of its own (`files::jobs`, ADR-0032);
        /// the payload names the attachment.
        PreviewFile => "files.preview",
        /// Clearing old uploads, attachments that stayed in the trash and files nothing points to
        /// (`files::jobs`).
        CleanUpFiles => "files.clean-up",
        /// One try of the virus check of a stored content (`files::check`, ADR-0052): queued in
        /// the change that adds a file while the check is on, and again by a try that gave no
        /// answer that counts, after a wait that doubles up to an hour; the payload names the
        /// content and the wait.
        CheckFile => "files.check",
        /// Checking the files stored before the virus check was switched on, and any that still
        /// wait, a step at a time in the quiet hour (`files::check`, ADR-0052, decision 6).
        CheckStoredFiles => "files.check-stored",
        /// Reading the text inside a stored file of the documents for search, in the child process
        /// of the previews (`documents::text`, ADR-0016, amendment 2026-12-04); the payload names
        /// the content.
        ReadDocumentText => "documents.read-text",
        /// Deleting the codes and tokens of AI apps that ran out, the grants that ended long ago and
        /// the apps nobody allowed (ADR-0042): `oauth::clean_old_grants`.
        CleanOldGrants => "oauth.clean-old-grants",
        /// Making the statistics the database chooses its indexes by again, from every row, for each
        /// table that is out of date (SQLite; PostgreSQL keeps its own): `statistics`.
        RefreshStatistics => "statistics.refresh",
        /// Telling a person once that their timer runs long (ADR-0035 decision 3, ADR-0017
        /// amendment M6): queued for each start of a timer; the payload names the person and the
        /// start, and a timer that stopped or started again meanwhile leaves it nothing to do.
        TimersLongRunning => "timers.long-running",
        /// Ending a hand-over that ran out (ADR-0029, decision 3, ADR-0017 amendment M7): queued
        /// for each hand-over for its end; the payload names the hand-over, and one that ended
        /// before leaves it nothing to do.
        HandOverRunsOut => "agents.hand-over-runs-out",
        /// Ending a standing rule that was not renewed (ADR-0029, decision 3): queued for each end
        /// of a rule; the payload names the rule and the end, and a rule renewed since leaves it
        /// nothing to do.
        RuleRunsOut => "agents.rule-runs-out",
        /// Telling a person three days before a standing rule runs out (ADR-0033, amendment M7).
        RuleAboutToRunOut => "agents.rule-about-to-run-out",
        /// Telling the administrators 14 days before a key of an agent of the organization runs out
        /// (ADR-0029); the payload names the key, and a key deleted since leaves it nothing to do.
        AgentKeyRunsOutSoon => "agents.key-runs-out-soon",
        /// Writing down what newly came under the standing rules of a project, once for each issue
        /// (ADR-0029, decision 3): queued by the outbox after an event that changes an issue.
        RuleMatches => "agents.rule-matches",
        /// Giving each standing rule that never runs out an end when an administrator switches
        /// *Allow rules that never run out* off (ADR-0029, amendment M7, WP-14): queued in the same
        /// change as the setting; it does nothing when the setting is on again by then.
        RulesGetAnEnd => "agents.rules-get-an-end",
        /// Creating the backup of the day and deleting the ones the schedule no longer keeps
        /// (OPS-07, ADR-0046 decision 3): `backups::schedule`.
        BackupsDaily => "backups.daily",
        /// Making the backup a person asked for with *Create a backup now* (OPS-07, ADR-0046
        /// decision 3): queued in the change that asks for it; the payload names the backup and
        /// the person. The request answers at once, and the list of backups says when it is made.
        BackupNow => "backups.now",
        /// Writing the file of *Download my data* (ADR-0044, decision 2): queued in the change that
        /// asks for it; the payload names the export, and one that waits no more leaves it nothing
        /// to do.
        DataExport => "privacy.export",
        /// Deleting the files of *Download my data* and their records 7 days after they were asked
        /// for (ADR-0044, decision 2): `delete_old_exports`.
        DeleteOldExports => "privacy.delete-old-exports",
        /// Finishing the removal of a person (ADR-0044, decision 6, M9-F51): queued in the change
        /// that removes them and by each step for the next; the payload names the person and the
        /// step, and the job deletes the files of the exports and the comments that go, scrubs the
        /// person's words from the changes and ends the removal, a short change a step.
        FinishRemoval => "privacy.finish-removal",
        /// Giving each removal whose job gave up or is gone a new job from the step its row keeps
        /// (ADR-0044, decision 6): `Ctx::resume_removals`.
        ResumeRemovals => "privacy.resume-removals",
        /// Ending the locks for editing of files taken more than `FILE_LOCK_DAYS` ago and telling
        /// their holders (ADR-0051, decision 10): `Ctx::end_old_file_locks`.
        EndFileLocks => "documents.end-file-locks",
        /// Queuing the e-mails of the e-mailed searches whose hour has come (QRY-07, ADR-0033,
        /// amendment 2026-11-24): every hour, `search_mail::job`.
        SearchMailFindDue => "search-mail.find-due",
        /// One e-mail of an e-mailed search (QRY-07): queued by `search-mail.find-due` at the
        /// e-mailed search's place in its hour; the payload names the e-mailed search.
        SearchMailSend => "search-mail.send",
    }
}

impl JobKind {
    /// Whether the kind comes back every day (see [`DAILY`]). A `match` without a catch-all, so a
    /// new kind has to say.
    #[must_use]
    pub const fn is_daily(self) -> bool {
        match self {
            Self::CatchUpHistory
            | Self::CleanUpFiles
            | Self::CheckStoredFiles
            | Self::CleanOldGrants
            | Self::RefreshStatistics
            | Self::PurgeDrafts
            | Self::PurgeNotifications
            | Self::PurgeDeadJobs
            | Self::PruneSecurityLog
            | Self::PurgeSessions
            | Self::DeleteOldAwayTimes
            | Self::BackupsDaily
            | Self::DeleteOldExports
            | Self::ResumeRemovals
            | Self::EndFileLocks
            | Self::SearchMailFindDue
            | Self::RotateServerLog => true,
            Self::ManyChangesStep
            | Self::RenewIds
            | Self::MailSend
            | Self::PreviewFile
            | Self::ReadDocumentText
            | Self::CheckFile
            | Self::TimersLongRunning
            | Self::HandOverRunsOut
            | Self::RuleRunsOut
            | Self::AgentKeyRunsOutSoon
            | Self::RuleAboutToRunOut
            | Self::RuleMatches
            | Self::RulesGetAnEnd
            | Self::DataExport
            | Self::BackupNow
            | Self::SearchMailSend
            | Self::FinishRemoval => false,
        }
    }

    /// When the rounds of the kind come (only the daily kinds have rounds). A `match` without a
    /// catch-all, so a new kind has to say.
    const fn rhythm(self) -> Rhythm {
        match self {
            // Its first round on a large database holds SQLite's write lock for seconds, so it is
            // kept away from the start, when people sign in again (M5-F168). A backup copies the whole
            // database, so it waits for the night too (ADR-0046), and so do the large purges
            // (ADR-0045, decision 5).
            Self::RefreshStatistics
            | Self::BackupsDaily
            | Self::PruneSecurityLog
            | Self::PurgeDeadJobs
            | Self::CheckStoredFiles => Rhythm::QuietHour,
            // The e-mailed searches go at the hour their people chose (QRY-07).
            Self::SearchMailFindDue => Rhythm::EveryHour,
            Self::CatchUpHistory
            | Self::CleanUpFiles
            | Self::CleanOldGrants
            | Self::PurgeDrafts
            | Self::PurgeNotifications
            | Self::PurgeSessions
            | Self::DeleteOldAwayTimes
            | Self::RotateServerLog
            | Self::ManyChangesStep
            | Self::RenewIds
            | Self::MailSend
            | Self::PreviewFile
            | Self::ReadDocumentText
            | Self::CheckFile
            | Self::TimersLongRunning
            | Self::HandOverRunsOut
            | Self::RuleRunsOut
            | Self::AgentKeyRunsOutSoon
            | Self::RuleAboutToRunOut
            | Self::RuleMatches
            | Self::RulesGetAnEnd
            | Self::DataExport
            | Self::BackupNow
            | Self::FinishRemoval
            | Self::ResumeRemovals
            | Self::EndFileLocks
            | Self::SearchMailSend
            | Self::DeleteOldExports => Rhythm::FromTheStart,
        }
    }

    /// Whether the rounds of the kind keep to the quiet hour of the organization.
    #[must_use]
    pub const fn keeps_to_the_quiet_hour(self) -> bool {
        matches!(self.rhythm(), Rhythm::QuietHour)
    }

    /// The kinds that come back every day (the round of e-mailed searches every hour of it).
    pub fn daily() -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(|kind| kind.is_daily())
    }

    /// The name of the kind as the queue stores it.
    ///
    /// # Errors
    /// An internal error when the word is not a technical name (it is one, by the tests).
    pub fn name(self) -> Result<TechnicalName, AppError> {
        TechnicalName::new(self.code()).map_err(|error| AppError::Internal(error.to_string()))
    }
}

/// How long after a daily job its next round is due.
pub const DAILY: SignedDuration = SignedDuration::from_hours(24);

/// How long after a start of the server the first round of a kind that keeps to the quiet hour
/// runs: after the start, when people sign in again, but on the same day.
pub const QUIET_KIND_AFTER_START: SignedDuration = SignedDuration::from_mins(5);

/// The hour of the day, in the organization's time zone (*Region*), at which a kind that keeps to
/// the quiet hour runs every day.
pub const QUIET_HOUR: i8 = 3;

/// When the rounds of a daily kind come: the one schedule of the daily jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rhythm {
    /// A round at every start of the server, then one every [`DAILY`].
    FromTheStart,
    /// A round [`QUIET_KIND_AFTER_START`] after every start, then one every day at
    /// [`QUIET_HOUR`].
    QuietHour,
    /// A round at every start of the server, then one at the start of every hour (in UTC, so a
    /// time zone half an hour off is served by the round before its hour).
    EveryHour,
}

impl Rhythm {
    /// When the round that a start of the server queues is due.
    fn first_round(self, now: Timestamp) -> Result<Timestamp, AppError> {
        match self {
            Self::FromTheStart | Self::EveryHour => Ok(now),
            Self::QuietHour => now
                .checked_add(QUIET_KIND_AFTER_START)
                .map_err(|error| AppError::Internal(error.to_string())),
        }
    }

    /// When the round after the one that runs at `now` is due; `zone` is the organization's.
    fn next_round(self, now: Timestamp, zone: &TimeZone) -> Result<Timestamp, AppError> {
        let failed = |error: jiff::Error| AppError::Internal(error.to_string());
        match self {
            Self::FromTheStart => now.checked_add(DAILY).map_err(failed),
            Self::EveryHour => next_whole_hour(now),
            Self::QuietHour => {
                let today = now.to_zoned(zone.clone()).date();
                let at_quiet_hour = |day: jiff::civil::Date| {
                    day.at(QUIET_HOUR, 0, 0, 0)
                        .to_zoned(zone.clone())
                        .map(|zoned| zoned.timestamp())
                };
                let quiet_today = at_quiet_hour(today).map_err(failed)?;
                if quiet_today > now {
                    Ok(quiet_today)
                } else {
                    at_quiet_hour(today.tomorrow().map_err(failed)?).map_err(failed)
                }
            }
        }
    }
}

/// How long a worker holds the jobs it took before another may take them: a step of a job is far
/// shorter, and a worker that stops loses its jobs to another after this.
pub(crate) const LEASE: SignedDuration = SignedDuration::from_secs(120);

/// How many jobs a round takes.
const JOBS_AT_A_TIME: u64 = 5;

/// The code a job reports when its kind is not one any use case does.
const UNKNOWN_KIND: &str = "job.unknown_kind";

/// The code a job reports when its work failed.
const FAILED: &str = "job.failed";

/// The failure of a job that went to the wrong function of the routing in `do_job`: a mistake of
/// the code, not of the job. It stops a test or a debug build at once instead of letting the job
/// die as `unknown_kind`.
fn misrouted(job: &Job, kind: JobKind) -> JobFailure {
    debug_assert!(
        false,
        "the job kind {kind:?} was routed to the wrong function"
    );
    JobFailure::unknown_kind(job)
}

/// A job to put in the queue together with the change that needs the work done (the notifications
/// reader queues the e-mails with the rows they are about).
#[derive(Clone, Debug)]
pub struct QueuedJob {
    /// The ID of the job.
    pub id: JobId,
    /// The kind of work.
    pub kind: TechnicalName,
    /// What the work needs to know.
    pub payload: Value,
    /// The earliest moment it may run.
    pub run_at: Timestamp,
}

/// What a job needs from storage.
pub trait JobStore: ChangeStore + 'static {
    queries! {
        /// The job of this kind that was queued last, waiting, worked on or dead; a job that was
        /// done has left the queue.
        fn newest_job(kind: JobKind) -> Option<Job> = newest_job_in;
    }

    reads! {
        /// Takes up to `limit` jobs of the kinds of a lane that are due and not leased, for
        /// `worker`, until `now + lease`.
        fn lease_jobs(
            worker: &TechnicalName,
            now: Timestamp,
            lease: SignedDuration,
            limit: u64,
            kinds: &LaneKinds
        ) -> Vec<Job>;
        /// Reports a job as done; it leaves the queue. `false` when `worker` does not hold the
        /// lease any more.
        fn complete_job(id: JobId, worker: &TechnicalName) -> bool;
        /// Keeps a job leased to `worker` until `until`, for a job that works longer than its
        /// lease. `false` when `worker` does not hold the lease any more.
        fn hold_job(id: JobId, worker: &TechnicalName, until: Timestamp) -> bool;
        /// Reports a job as failed, with a technical code, and says what happened to it: it runs
        /// again later or it is on the dead-letter list (after its last start, or at once for a
        /// failure that is permanent). `None` when `worker` does not hold the lease any more.
        fn fail_job(
            id: JobId,
            worker: &TechnicalName,
            failure: &TechnicalName,
            kind: FailureKind,
            now: Timestamp
        ) -> Option<FailureOutcome>;
        /// Whether a job of this kind waits in the queue (not dead) for a time after `after`.
        fn later_job_waits(kind: &TechnicalName, after: Timestamp) -> bool;
        /// Deletes at most `limit` of the jobs on the dead-letter list whose last start was before
        /// `before` (their keep period, M1-F21), with their payload, which can hold the address
        /// and the text of a person: one step of the purge. Returns how many went.
        fn purge_dead_jobs(before: Timestamp, limit: u64) -> u64;
        /// Puts a job in the queue on its own: for the rest of a piece of work that a job did a
        /// step of (the step is bookkeeping of a run that is stored already, not a domain change).
        fn queue_job(
            id: JobId,
            kind: &TechnicalName,
            payload: &Value,
            run_at: Timestamp,
            now: Timestamp
        ) -> ();
    }

    writes! {
        /// Puts a job in the queue inside the change that needs the work done: both are written
        /// together or neither.
        fn enqueue_job(
            id: JobId,
            kind: &TechnicalName,
            payload: &Value,
            run_at: Timestamp,
            now: Timestamp
        ) -> ();
    }
}

/// How a job failed: the technical code the queue keeps, and whether another start can help.
struct JobFailure {
    code: TechnicalName,
    kind: FailureKind,
}

impl JobFailure {
    /// The failure of `error`: a refusal (the payload names nothing, the request is not allowed)
    /// can never succeed as it was asked for, so it is not tried again; every other error (the
    /// store broke, the database was busy with its upkeep) may pass.
    fn of(error: &AppError, code: &str, job: &Job) -> Self {
        Self {
            code: TechnicalName::new(code).unwrap_or_else(|_| job.kind.clone()),
            kind: match error {
                busy if busy.is_busy() => FailureKind::Temporary,
                AppError::Refused(_) => FailureKind::Permanent,
                _ => FailureKind::Temporary,
            },
        }
    }

    fn unknown_kind(job: &Job) -> Self {
        Self {
            code: TechnicalName::new(UNKNOWN_KIND).unwrap_or_else(|_| job.kind.clone()),
            kind: FailureKind::Permanent,
        }
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What a worker does with a job it holds: `Err` says how it failed, and the queue tries the
    /// job again later or, after its last start (or at once, for a failure that is permanent),
    /// puts it on the dead-letter list.
    async fn do_job(&self, job: &Job) -> Result<(), JobFailure> {
        match JobKind::from_code(job.kind.as_str()) {
            Some(kind) if kind.is_daily() => self.do_daily_job(job, kind).await,
            Some(kind) => self.do_one_off_job(job, kind).await,
            None => {
                tracing::error!(kind = job.kind.as_str(), "a job of a kind nobody knows");
                Err(JobFailure::unknown_kind(job))
            }
        }
    }

    /// The jobs that are queued by the work that needs them and do not come back by themselves
    /// (the kinds for which [`JobKind::is_daily`] is false).
    /// A job of the child process of the previews: the preview of a file, or the text of a file
    /// read for search (`documents::text`). A failure is logged and tried again.
    async fn child_job(&self, job: &Job, kind: JobKind) -> Result<(), JobFailure> {
        let done = if kind == JobKind::ReadDocumentText {
            Box::pin(self.run_read_text_step(&job.payload)).await
        } else {
            Box::pin(self.run_preview_step(&job.payload)).await
        };
        done.map_err(|error| {
            if kind == JobKind::ReadDocumentText {
                tracing::warn!(cause = %error, "the text of a file could not be read");
            } else {
                tracing::warn!(cause = %error, "the preview of a file could not be created");
            }
            JobFailure::of(&error, FAILED, job)
        })
    }

    async fn do_one_off_job(&self, job: &Job, kind: JobKind) -> Result<(), JobFailure> {
        match kind {
            JobKind::ManyChangesStep => Box::pin(self.run_many_changes_step(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a step of a change to many issues failed");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::RenewIds => {
                Box::pin(self.renew_ids_step(&job.payload))
                    .await
                    .map_err(|error| {
                        tracing::warn!(cause = %error, "a step of renewing issue IDs failed");
                        JobFailure::of(&error, FAILED, job)
                    })
            }
            JobKind::PreviewFile | JobKind::ReadDocumentText => self.child_job(job, kind).await,
            JobKind::CheckFile => self.do_check_file(job).await,
            JobKind::MailSend => Box::pin(self.run_mail_job(&job.payload))
                .await
                .map_err(|error| {
                    // The class only: the answer of the mail server can hold an address.
                    tracing::warn!(
                        refused = matches!(error, AppError::Refused(_)),
                        "an e-mail did not go"
                    );
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::HandOverRunsOut => Box::pin(self.run_hand_over_runs_out(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a hand-over could not be ended");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::AgentKeyRunsOutSoon => self.do_key_notice(job).await,
            JobKind::RuleRunsOut => Box::pin(self.run_rule_runs_out(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a standing rule could not be ended");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::RuleAboutToRunOut => Box::pin(self.run_rule_about_to_run_out(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a standing rule could not be told");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::RulesGetAnEnd => Box::pin(self.run_rules_get_an_end())
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "the rules that never ran out could not get an end");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::RuleMatches => Box::pin(self.run_rule_matches(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "the matches of a standing rule were not written");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::TimersLongRunning => Box::pin(self.run_long_timer(&job.payload))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a long timer could not be told");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::DataExport => Box::pin(self.run_export(job))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a file of a person's data could not be written");
                    JobFailure::of(&error, FAILED, job)
                }),
            JobKind::BackupNow => self.do_backup_now(job).await,
            JobKind::SearchMailSend => self.do_search_mail(job).await,
            JobKind::FinishRemoval => Box::pin(self.run_finish_removal(job))
                .await
                .map_err(|error| {
                    tracing::warn!(cause = %error, "a step of finishing a removal failed");
                    JobFailure::of(&error, FAILED, job)
                }),
            // The daily kinds go to `do_daily_job`; listed so that a new kind has to be placed.
            JobKind::PurgeDrafts
            | JobKind::DeleteOldExports
            | JobKind::CatchUpHistory
            | JobKind::PurgeNotifications
            | JobKind::PurgeDeadJobs
            | JobKind::PruneSecurityLog
            | JobKind::PurgeSessions
            | JobKind::DeleteOldAwayTimes
            | JobKind::RotateServerLog
            | JobKind::CleanUpFiles
            | JobKind::CheckStoredFiles
            | JobKind::CleanOldGrants
            | JobKind::RefreshStatistics
            | JobKind::ResumeRemovals
            | JobKind::EndFileLocks
            | JobKind::SearchMailFindDue
            | JobKind::BackupsDaily => Err(misrouted(job, kind)),
        }
    }

    /// The daily jobs (the kinds for which [`JobKind::is_daily`] is true): the jobs that delete what
    /// outlived its keep period, all through the one shape of `keeping`, the history catching up,
    /// the server log and the statistics of the database. Each queues its next round first
    /// (`run_daily`).
    async fn do_daily_job(&self, job: &Job, kind: JobKind) -> Result<(), JobFailure> {
        match kind {
            JobKind::PurgeDrafts
            | JobKind::PurgeNotifications
            | JobKind::PurgeDeadJobs
            | JobKind::PruneSecurityLog
            | JobKind::PurgeSessions
            | JobKind::DeleteOldAwayTimes
            | JobKind::CleanUpFiles
            | JobKind::CleanOldGrants
            | JobKind::DeleteOldExports => self.keep_daily(job, kind).await,
            JobKind::CatchUpHistory => Box::pin(self.run_daily(JobKind::CatchUpHistory, async {
                self.catch_up_history().await.map(|events| {
                    tracing::info!(events, "the history caught up with the events");
                })
            }))
            .await
            .map_err(|error| {
                tracing::warn!(cause = %error, "the history could not catch up");
                JobFailure::of(&error, FAILED, job)
            }),
            JobKind::ResumeRemovals => Box::pin(self.run_daily(JobKind::ResumeRemovals, async {
                self.resume_removals().await.map(|resumed| {
                    if resumed > 0 {
                        tracing::warn!(resumed, "removals that had stopped go on with a new job");
                    }
                })
            }))
            .await
            .map_err(|error| {
                tracing::warn!(cause = %error, "the removals that stopped could not go on");
                JobFailure::of(&error, FAILED, job)
            }),
            JobKind::EndFileLocks => Box::pin(self.run_daily(JobKind::EndFileLocks, async {
                self.end_old_file_locks().await.map(|step| {
                    if step.rows > 0 {
                        tracing::info!(ended = step.rows, "file locks ended after their days");
                    }
                })
            }))
            .await
            .map_err(|error| {
                tracing::warn!(cause = %error, "the file locks that are over could not end");
                JobFailure::of(&error, FAILED, job)
            }),
            JobKind::RotateServerLog => self.rotate_server_log_daily(job).await,
            JobKind::RefreshStatistics => self.refresh_statistics_daily(job).await,
            JobKind::BackupsDaily => self.backups_daily(job).await,
            JobKind::CheckStoredFiles => self.check_stored_files_daily(job).await,
            JobKind::SearchMailFindDue => self.search_mails_hourly(job).await,
            // The other kinds go to `do_one_off_job`; listed so that a new kind has to be placed.
            JobKind::ManyChangesStep
            | JobKind::RenewIds
            | JobKind::MailSend
            | JobKind::PreviewFile
            | JobKind::ReadDocumentText
            | JobKind::CheckFile
            | JobKind::TimersLongRunning
            | JobKind::HandOverRunsOut
            | JobKind::RuleRunsOut
            | JobKind::AgentKeyRunsOutSoon
            | JobKind::RuleAboutToRunOut
            | JobKind::RuleMatches
            | JobKind::RulesGetAnEnd
            | JobKind::DataExport
            | JobKind::BackupNow
            | JobKind::SearchMailSend
            | JobKind::FinishRemoval => Err(misrouted(job, kind)),
        }
    }

    /// What happens when a job is on the dead-letter list: the work that people can see ends in
    /// a state they can see. A change to many issues ends as failed with what it did so far; the
    /// renewal of issue IDs has no record of its own, so its death is an event of the project that
    /// the person who asked is told of (M3-F150).
    async fn job_gave_up(&self, job: &Job) {
        let ended = match JobKind::from_code(job.kind.as_str()) {
            Some(JobKind::ManyChangesStep) => self.fail_many_changes_run(&job.payload).await,
            Some(JobKind::RenewIds) => {
                tracing::error!("renewing issue IDs gave up; the job is on the dead-letter list");
                self.renewal_gave_up(&job.payload).await
            }
            Some(JobKind::MailSend) => self.mail_job_gave_up(&job.payload).await,
            Some(JobKind::PreviewFile) => self.preview_gave_up(&job.payload).await,
            Some(JobKind::ReadDocumentText) => self.read_text_gave_up(&job.payload).await,
            Some(JobKind::DataExport) => self.export_gave_up(&job.payload).await,
            // The dead job is the failure the list of backups shows; nothing was made.
            Some(JobKind::BackupNow) => {
                tracing::error!(
                    "a backup that was asked for gave up; the job is on the dead-letter list"
                );
                Ok(())
            }
            // The removal stays recorded as not finished: the dead job is kept while it is, the
            // status page counts it, and `privacy.resume-removals` gives it a new job.
            Some(JobKind::FinishRemoval) => {
                tracing::error!(
                    "finishing a removal gave up; it goes on with the next round of privacy.resume-removals"
                );
                Ok(())
            }
            // The daily kinds come back by themselves and leave no work that people can see; a
            // new kind has to be placed in one of these arms.
            Some(
                kind @ (JobKind::PurgeDrafts
                | JobKind::CatchUpHistory
                | JobKind::PurgeNotifications
                | JobKind::PurgeDeadJobs
                | JobKind::PruneSecurityLog
                | JobKind::PurgeSessions
                | JobKind::DeleteOldAwayTimes
                | JobKind::RotateServerLog
                | JobKind::CleanUpFiles
                | JobKind::CheckStoredFiles
                | JobKind::CleanOldGrants
                | JobKind::RefreshStatistics
                | JobKind::BackupsDaily
                | JobKind::ResumeRemovals
                | JobKind::EndFileLocks
                | JobKind::SearchMailFindDue
                | JobKind::DeleteOldExports),
            ) => {
                debug_assert!(kind.is_daily(), "the job kind {kind:?} is not a daily one");
                Ok(())
            }
            // Nobody waits for the note of a long timer: a timer that is not told runs on as
            // before. An e-mailed search that did not go goes at its next day. A file whose check
            // gave up goes on waiting, and the round of the stored files checks it again.
            Some(
                JobKind::CheckFile
                | JobKind::TimersLongRunning
                | JobKind::SearchMailSend
                | JobKind::HandOverRunsOut
                | JobKind::RuleRunsOut
                | JobKind::AgentKeyRunsOutSoon
                | JobKind::RuleAboutToRunOut
                | JobKind::RuleMatches
                | JobKind::RulesGetAnEnd,
            )
            | None => Ok(()),
        };
        if let Err(error) = ended {
            tracing::error!(cause = %error, "the work of a dead job could not be ended");
        }
    }

    /// Does the work of a job of a daily kind. Its next round is queued first (when its rhythm
    /// says), so a round that fails (and is tried again by the queue) or a worker that stops does
    /// not end the daily rounds; nothing is queued when a round for a later time waits already,
    /// so a server that starts again within the day (see [`Ctx::start_daily_jobs`]) does not add
    /// a second chain.
    async fn run_daily(
        &self,
        kind: JobKind,
        work: impl Future<Output = Result<(), AppError>>,
    ) -> Result<(), AppError> {
        let rhythm = kind.rhythm();
        let kind = kind.name()?;
        let now = self.now();
        let waits = self
            .store()
            .later_job_waits(&kind, now)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if !waits {
            let layers = self.setting_layers_of(None).await?;
            let next = rhythm.next_round(now, Region::of(&layers).zone())?;
            self.queue_daily(&kind, next).await?;
        }
        work.await
    }

    async fn queue_daily(&self, kind: &TechnicalName, at: Timestamp) -> Result<(), AppError> {
        let id = JobId::generate(&mut self.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        self.store()
            .queue_job(id, kind, &Value::Null, at, self.now())
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// Queues a round of every daily job: the server calls it when it starts, so old drafts are
    /// cleared and the history is caught up at every start, and the rounds after that come every
    /// [`DAILY`] from the jobs themselves. A kind that keeps to the quiet hour (the statistics of
    /// the database) is not in this round: its round is queued [`QUIET_KIND_AFTER_START`] later.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub async fn start_daily_jobs(&self) -> Result<(), AppError> {
        for kind in JobKind::daily() {
            let at = kind.rhythm().first_round(self.now())?;
            self.queue_daily(&kind.name()?, at).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
