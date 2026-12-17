//! Notifications (NTF-01, NTF-02, ADR-0033): what people are told about, in the app and by e-mail.
//!
//! A notification is a row for one person, built from one domain event by the outbox reader
//! `notifications`. The row keeps the facts and the fields that the person could see when it was
//! built; what is shown, and what is put in an e-mail, is decided again when it is read or sent.
//!
//! Every number of the mechanism (the 5 minutes of an e-mail, the size of a round; the keep period is
//! a setting, `keeping.notification-days`) is a named constant here, written once.

use jiff::Timestamp;

use crate::event::FieldChange;
use crate::id::{CommentId, DocumentId, EntityId, EventId, IssueId, NotificationId, UserId};
use crate::personal::Entity;
use crate::settings::{self, Bool, Setting};

/// The name of the outbox consumer that builds the notifications (ADR-0007): its place in the
/// outbox is kept under this name.
pub const CONSUMER: &str = "notifications";

/// How long changes to one issue wait for each other before one e-mail goes, in seconds
/// (M4-Q6): the first change starts the wait, everything that comes within it is in the same
/// e-mail.
pub const MAIL_BATCH_SECONDS: i64 = 300;

/// The longest wait `mail_batch_seconds` may name: one day. A longer one would hold changes back
/// for ever in practice, and a huge number would overflow the time arithmetic.
pub const MAIL_BATCH_SECONDS_MAX: u64 = 24 * 60 * 60;

/// The most changed fields a notification keeps, so a change to a hundred fields of an issue does
/// not make a row a page long.
pub const FIELDS_MAX: usize = 25;

/// The most characters of an issue title, a comment or a field in an e-mail; the rest is cut and
/// the link leads to it.
pub const MAIL_TEXT_MAX: usize = 2000;

/// The most notifications one e-mail names; the rest are in the app.
pub const MAIL_ENTRIES_MAX: usize = 20;

/// The most notifications one request takes in: the count of unread ones looks at this many and
/// shows never more, so what a person cannot see any more costs a bounded amount of reading and no
/// total ever includes it (ARCH-NO-COUNTERS); one *Mark as read* names this many at most.
pub const AT_ONCE_MAX: usize = 100;

/// How long changes to one issue are collected into one e-mail.
#[must_use]
pub const fn mail_batch() -> jiff::SignedDuration {
    jiff::SignedDuration::from_secs(MAIL_BATCH_SECONDS)
}

words! {
    /// What a notification is about: the rows of the table in ADR-0033 §1. A person decides for
    /// each kind whether they hear of it in the app, by e-mail or not at all (*Customize*).
    pub enum NotificationKind {
        /// The person, or a group or role they are in, was mentioned in a comment.
        Mentioned => "mentioned",
        /// An issue was assigned to the person.
        Assigned => "assigned",
        /// A status change, a comment or a file on an issue the person follows.
        FollowedActivity => "followed-activity",
        /// Other changes to fields of an issue the person follows.
        FollowedFields => "followed-fields",
        /// A run of many changes the person asked for has ended, or a job they asked for died.
        RunEnded => "run-ended",
        /// Somebody asked the person to finish editing, or took the editing over (*Ask … to
        /// finish*, *Edit anyway*).
        EditNotice => "edit-notice",
        /// The person's timer has run longer than the longest work day of the working-time rules
        /// (ADR-0035, decision 3); told once for each start.
        LongTimer => "long-timer",
        /// Somebody else changed one of the person's work days (ADR-0035, decision 7).
        WorkDayChanged => "work-day-changed",
        /// Somebody with *Enter work times for others* entered or changed an away time, the usual
        /// work days or the work hours of the person (ADR-0033, amendment M8).
        WorkTimesChanged => "work-times-changed",
        /// Somebody else changed the time factor of an issue the person is the person on the bar
        /// of (ADR-0033, amendment M8).
        TimeFactorChanged => "time-factor-changed",
        /// An agent of the person, or on an issue they handed over, asks a question (ADR-0029,
        /// decision 5).
        AgentAsks => "agent-asks",
        /// The plan of an attempt waits for *Approve plan*.
        PlanWaits => "plan-waits",
        /// An agent has a result ready for review.
        ReadyForReview => "ready-for-review",
        /// An agent gave up.
        AgentGaveUp => "agent-gave-up",
        /// A standing rule runs out in three days.
        RuleRunsOutSoon => "rule-runs-out-soon",
        /// An agent was stopped.
        AgentStopped => "agent-stopped",
        /// A key of an agent of the organization runs out in 14 days (ADR-0029): told to the
        /// administrators, always, because no person answers for the agent.
        AgentKeyRunsOutSoon => "agent-key-runs-out-soon",
        /// An agent of the organization reached a limit and was paused (ADR-0029): told to the
        /// administrators, always.
        OrganizationAgentPaused => "organization-agent-paused",
        /// The file of *Download my data* that the person asked for is ready to download (ADR-0044,
        /// decision 2).
        ExportReady => "export-ready",
        /// An administrator made a file of the person's data, with a reason (ADR-0044, decision 4).
        /// The person is always told, in the app and by e-mail: it cannot be switched off.
        ExportByAdministrator => "export-by-administrator",
        /// An administrator corrected the person's name or e-mail address, with a reason
        /// (ADR-0044, decision 9). The person is always told: it cannot be switched off.
        DetailsCorrected => "details-corrected",
        /// A program asks the person for agents; the request waits for *Approve* or *Decline*
        /// (ADR-0029, amendment M9).
        AgentsAskedFor => "agents-asked-for",
        /// Somebody tried to sign in to the person's account so often in a day that the tries from
        /// networks it never signed in from are refused for the rest of the day (SEC-14). The
        /// person is always told: it cannot be switched off.
        SignInCapped => "sign-in-capped",
        /// The virus check held back a file the person added (ATT-05). The person is always told:
        /// it cannot be switched off.
        FileHeldBack => "file-held-back",
        /// The virus check held back a file somebody added (ATT-05): told to the administrators,
        /// always.
        VirusFound => "virus-found",
        /// New files wait for their virus check because the scanner gives no usable answer
        /// (ATT-05): told to the administrators, always.
        FilesWaitForCheck => "files-wait-for-check",
        /// The person's lock for editing of a file ended after its days, somebody unlocked it, or
        /// somebody asks them to finish (DOC-07, ADR-0051, decision 10). The person is always told:
        /// it cannot be switched off, because the lock is theirs.
        FileLock => "file-lock",
    }
    messages label = "notification.kind."
}

words_in_api!(
    NotificationKind,
    "What a notification is about: a mention, an assignment, activity on an issue the person follows, other changes to what they follow, the end of a run of many changes, a note about their editing, a timer that runs long, work of an agent, a file of their data, a correction of their name or e-mail address, sign-in to their account refused for the day, a file the virus check held back, or files that wait for their virus check."
);

words! {
    /// Which notifications a list shows.
    pub enum NotificationFilter {
        /// Every one, newest first.
        All => "all",
        /// The ones not read yet.
        Unread => "unread",
        /// The ones that mention the person (the filter that replaces the *Mentions* block).
        Mentions => "mentions",
    }
}

words_in_api!(
    NotificationFilter as "NotificationTab",
    "Which notifications a list shows: all, the unread ones, or the ones that mention the person."
);

words! {
    /// Where a person hears of something.
    pub enum Via {
        /// In the app, under *Notifications*.
        App => "app",
        /// By e-mail.
        Mail => "mail",
    }
}

impl NotificationKind {
    /// Whether a switched-off person still hears of it: only of an administrator's export of their
    /// data, which they are told of at the address on record (ADR-0044, decisions 4 and 5).
    /// Everything else a switched-off person counts as nobody for.
    #[must_use]
    pub const fn reaches_a_switched_off_person(self) -> bool {
        matches!(self, Self::ExportByAdministrator)
    }

    /// The setting that says whether a person hears of this kind of event this way: one switch
    /// for each kind and way, with the starting values of M4-Q5 (ADR-0033 §1). The organization's
    /// value is the default of everybody; each person changes their own under *Customize*. `None`
    /// for a kind that nobody can switch off: the person always hears of it both ways.
    #[must_use]
    pub const fn setting(self, via: Via) -> Option<&'static Setting<Bool>> {
        use settings::data_exports::{
            NOTIFICATIONS_EXPORT_READY_BY_MAIL, NOTIFICATIONS_EXPORT_READY_IN_APP,
        };
        use settings::plan::{
            NOTIFICATIONS_TIME_FACTOR_CHANGED_BY_MAIL, NOTIFICATIONS_TIME_FACTOR_CHANGED_IN_APP,
        };
        use settings::work_times::{
            NOTIFICATIONS_WORK_TIMES_CHANGED_BY_MAIL, NOTIFICATIONS_WORK_TIMES_CHANGED_IN_APP,
        };
        use settings::working_hours::{
            NOTIFICATIONS_WORK_DAY_CHANGED_BY_MAIL, NOTIFICATIONS_WORK_DAY_CHANGED_IN_APP,
        };
        use settings::{
            NOTIFICATIONS_AGENT_ASKS_BY_MAIL, NOTIFICATIONS_AGENT_ASKS_IN_APP,
            NOTIFICATIONS_AGENT_GAVE_UP_BY_MAIL, NOTIFICATIONS_AGENT_GAVE_UP_IN_APP,
            NOTIFICATIONS_AGENT_STOPPED_BY_MAIL, NOTIFICATIONS_AGENT_STOPPED_IN_APP,
            NOTIFICATIONS_ASSIGNED_BY_MAIL, NOTIFICATIONS_ASSIGNED_IN_APP,
            NOTIFICATIONS_EDIT_NOTICE_BY_MAIL, NOTIFICATIONS_EDIT_NOTICE_IN_APP,
            NOTIFICATIONS_FOLLOWED_ACTIVITY_BY_MAIL, NOTIFICATIONS_FOLLOWED_ACTIVITY_IN_APP,
            NOTIFICATIONS_FOLLOWED_FIELDS_BY_MAIL, NOTIFICATIONS_FOLLOWED_FIELDS_IN_APP,
            NOTIFICATIONS_LONG_TIMER_BY_MAIL, NOTIFICATIONS_LONG_TIMER_IN_APP,
            NOTIFICATIONS_MENTIONED_BY_MAIL, NOTIFICATIONS_MENTIONED_IN_APP,
            NOTIFICATIONS_PLAN_WAITS_BY_MAIL, NOTIFICATIONS_PLAN_WAITS_IN_APP,
            NOTIFICATIONS_READY_FOR_REVIEW_BY_MAIL, NOTIFICATIONS_READY_FOR_REVIEW_IN_APP,
            NOTIFICATIONS_RULE_RUNS_OUT_SOON_BY_MAIL, NOTIFICATIONS_RULE_RUNS_OUT_SOON_IN_APP,
            NOTIFICATIONS_RUN_ENDED_BY_MAIL, NOTIFICATIONS_RUN_ENDED_IN_APP,
        };
        match (self, via) {
            (Self::Mentioned, Via::App) => Some(&NOTIFICATIONS_MENTIONED_IN_APP),
            (Self::Mentioned, Via::Mail) => Some(&NOTIFICATIONS_MENTIONED_BY_MAIL),
            (Self::Assigned, Via::App) => Some(&NOTIFICATIONS_ASSIGNED_IN_APP),
            (Self::Assigned, Via::Mail) => Some(&NOTIFICATIONS_ASSIGNED_BY_MAIL),
            (Self::FollowedActivity, Via::App) => Some(&NOTIFICATIONS_FOLLOWED_ACTIVITY_IN_APP),
            (Self::FollowedActivity, Via::Mail) => Some(&NOTIFICATIONS_FOLLOWED_ACTIVITY_BY_MAIL),
            (Self::FollowedFields, Via::App) => Some(&NOTIFICATIONS_FOLLOWED_FIELDS_IN_APP),
            (Self::FollowedFields, Via::Mail) => Some(&NOTIFICATIONS_FOLLOWED_FIELDS_BY_MAIL),
            (Self::RunEnded, Via::App) => Some(&NOTIFICATIONS_RUN_ENDED_IN_APP),
            (Self::RunEnded, Via::Mail) => Some(&NOTIFICATIONS_RUN_ENDED_BY_MAIL),
            (Self::EditNotice, Via::App) => Some(&NOTIFICATIONS_EDIT_NOTICE_IN_APP),
            (Self::EditNotice, Via::Mail) => Some(&NOTIFICATIONS_EDIT_NOTICE_BY_MAIL),
            (Self::LongTimer, Via::App) => Some(&NOTIFICATIONS_LONG_TIMER_IN_APP),
            (Self::LongTimer, Via::Mail) => Some(&NOTIFICATIONS_LONG_TIMER_BY_MAIL),
            (Self::WorkDayChanged, Via::App) => Some(&NOTIFICATIONS_WORK_DAY_CHANGED_IN_APP),
            (Self::WorkDayChanged, Via::Mail) => Some(&NOTIFICATIONS_WORK_DAY_CHANGED_BY_MAIL),
            (Self::WorkTimesChanged, Via::App) => Some(&NOTIFICATIONS_WORK_TIMES_CHANGED_IN_APP),
            (Self::WorkTimesChanged, Via::Mail) => Some(&NOTIFICATIONS_WORK_TIMES_CHANGED_BY_MAIL),
            (Self::TimeFactorChanged, Via::App) => Some(&NOTIFICATIONS_TIME_FACTOR_CHANGED_IN_APP),
            (Self::TimeFactorChanged, Via::Mail) => {
                Some(&NOTIFICATIONS_TIME_FACTOR_CHANGED_BY_MAIL)
            }
            (Self::AgentAsks, Via::App) => Some(&NOTIFICATIONS_AGENT_ASKS_IN_APP),
            (Self::AgentAsks, Via::Mail) => Some(&NOTIFICATIONS_AGENT_ASKS_BY_MAIL),
            (Self::PlanWaits, Via::App) => Some(&NOTIFICATIONS_PLAN_WAITS_IN_APP),
            (Self::PlanWaits, Via::Mail) => Some(&NOTIFICATIONS_PLAN_WAITS_BY_MAIL),
            (Self::ReadyForReview, Via::App) => Some(&NOTIFICATIONS_READY_FOR_REVIEW_IN_APP),
            (Self::ReadyForReview, Via::Mail) => Some(&NOTIFICATIONS_READY_FOR_REVIEW_BY_MAIL),
            (Self::AgentGaveUp, Via::App) => Some(&NOTIFICATIONS_AGENT_GAVE_UP_IN_APP),
            (Self::AgentGaveUp, Via::Mail) => Some(&NOTIFICATIONS_AGENT_GAVE_UP_BY_MAIL),
            (Self::RuleRunsOutSoon, Via::App) => Some(&NOTIFICATIONS_RULE_RUNS_OUT_SOON_IN_APP),
            (Self::RuleRunsOutSoon, Via::Mail) => Some(&NOTIFICATIONS_RULE_RUNS_OUT_SOON_BY_MAIL),
            (Self::AgentStopped, Via::App) => Some(&NOTIFICATIONS_AGENT_STOPPED_IN_APP),
            (Self::AgentStopped, Via::Mail) => Some(&NOTIFICATIONS_AGENT_STOPPED_BY_MAIL),
            (Self::ExportReady, Via::App) => Some(&NOTIFICATIONS_EXPORT_READY_IN_APP),
            (Self::ExportReady, Via::Mail) => Some(&NOTIFICATIONS_EXPORT_READY_BY_MAIL),
            // The person whose data an administrator took is told whatever they chose (ADR-0044,
            // decision 4).
            // So is the person whose details an administrator corrected (decision 9).
            // So is the person a program asks for agents: a request may lead to keys in their name
            // (ADR-0029, amendment M9).
            // So is the person whose account somebody tries to get into (SEC-14).
            // So are the person whose file the virus check held back and the administrators, who
            // are told of that and of files that wait for their check (ADR-0052).
            // So are the administrators of an agent of the organization, for whom no person answers
            // (ADR-0029).
            (
                Self::ExportByAdministrator
                | Self::DetailsCorrected
                | Self::AgentsAskedFor
                | Self::SignInCapped
                | Self::FileHeldBack
                | Self::VirusFound
                | Self::FilesWaitForCheck
                | Self::FileLock
                | Self::AgentKeyRunsOutSoon
                | Self::OrganizationAgentPaused,
                _,
            ) => None,
        }
    }
}

words! {
    /// Where the e-mail of a notification is.
    pub enum MailState {
        /// No e-mail is sent for it: the person did not want one, or e-mail was off.
        Never => "never",
        /// It waits for the 5 minutes to pass, to go with the other changes to the issue.
        Waiting => "waiting",
        /// It went.
        Sent => "sent",
    }
}

/// Which notifications of a person one e-mail gathers (M4-Q6; ADR-0033, amendment 2026-12-04): the
/// changes to one issue, the news of one document, or the rest, which is about neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MailBatch {
    /// The changes to this issue.
    Issue(IssueId),
    /// The news of this document (the row names it as its document and no issue).
    Document(DocumentId),
    /// What is about no issue and no document: the end of a run, a file of the person's data.
    Other,
}

impl MailBatch {
    /// The batch of a notification or of a job of e-mail about `issue` and `document`: the issue
    /// first, then the document, else the rest. The store gathers a batch by the same columns.
    #[must_use]
    pub const fn of(issue: Option<IssueId>, document: Option<DocumentId>) -> Self {
        match (issue, document) {
            (Some(issue), _) => Self::Issue(issue),
            (None, Some(document)) => Self::Document(document),
            (None, None) => Self::Other,
        }
    }
}

/// What makes a notification once for a person: a second one with the same key is not made, so
/// reading an event again, or an edited comment that still mentions the person, changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Once {
    /// The event the row was built from: the person hears of an event once.
    Event(EventId),
    /// The comment that mentions the person: they hear of a mention once, however often the
    /// comment is edited.
    Mention(CommentId),
}

// The ID of an event or of a comment: no personal data.
impl crate::personal::NotPersonal for Once {}

impl Once {
    const EVENT: &'static str = "event:";
    const MENTION: &'static str = "mention:";

    /// The text the key is stored as.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Event(event) => format!("{}{event}", Self::EVENT),
            Self::Mention(comment) => format!("{}{comment}", Self::MENTION),
        }
    }

    /// The key a stored text stands for.
    #[must_use]
    pub fn of_key(text: &str) -> Option<Self> {
        if let Some(event) = text.strip_prefix(Self::EVENT) {
            return event.parse().ok().map(Self::Event);
        }
        text.strip_prefix(Self::MENTION)?
            .parse()
            .ok()
            .map(Self::Mention)
    }
}

/// A notification for one person (NTF-01).
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct Notification {
    /// The ID of the notification.
    #[not_personal]
    pub id: NotificationId,
    /// Who it is for.
    #[personal(category = "activity", basis = "legitimate_interests")]
    #[person(recipient)]
    pub recipient: UserId,
    /// What it is about.
    #[not_personal]
    pub kind: NotificationKind,
    /// The issue it is about; none for the end of a run or a job that is not about one issue.
    #[not_personal]
    pub issue: Option<IssueId>,
    /// The document it is about, for the news of a document: with no issue it names the batch of
    /// its e-mail (`MailBatch::Document`), also after the document is deleted for good.
    #[not_personal]
    pub document: Option<DocumentId>,
    /// The event it was built from.
    #[not_personal]
    pub event: EventId,
    /// What makes it once for the person.
    #[not_personal]
    pub once: Once,
    /// The record it is about when that is not the issue: the comment, or the run.
    #[not_personal]
    #[names_no_person]
    pub record: Option<EntityId>,
    /// Who did it; nobody when Bugaboo did.
    #[personal(category = "activity", basis = "legitimate_interests")]
    #[person(actor)]
    pub by: Option<UserId>,
    /// When it happened.
    #[not_personal]
    pub at: Timestamp,
    /// The fields that changed, only those the person could see when the row was built. Read
    /// again with the person's mask when it is shown or sent.
    #[personal(category = "content", basis = "legitimate_interests")]
    #[person_in_changes]
    pub changes: Vec<FieldChange>,
    /// Whether the person hears of it in the app.
    #[not_personal]
    pub in_app: bool,
    /// Where its e-mail is.
    #[not_personal]
    pub mail: MailState,
    /// When the person read it; unread while empty. It says what a person did and when.
    #[personal(category = "activity", basis = "legitimate_interests")]
    pub read_at: Option<Timestamp>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntf_01_every_kind_has_a_setting_for_each_way_and_the_starting_values_are_the_answer_of_m4_q5()
     {
        // The table of ADR-0033 §1 / M4-Q5: (in the app, by e-mail).
        let expected = [
            (NotificationKind::Mentioned, (true, true)),
            (NotificationKind::Assigned, (true, true)),
            (NotificationKind::FollowedActivity, (true, false)),
            (NotificationKind::FollowedFields, (false, false)),
            (NotificationKind::RunEnded, (true, false)),
            (NotificationKind::EditNotice, (true, false)),
            (NotificationKind::LongTimer, (true, false)),
            (NotificationKind::WorkDayChanged, (true, true)),
            (NotificationKind::WorkTimesChanged, (true, false)),
            (NotificationKind::TimeFactorChanged, (true, false)),
            (NotificationKind::AgentAsks, (true, true)),
            (NotificationKind::PlanWaits, (true, true)),
            (NotificationKind::ReadyForReview, (true, true)),
            (NotificationKind::AgentGaveUp, (true, false)),
            (NotificationKind::RuleRunsOutSoon, (true, false)),
            (NotificationKind::AgentStopped, (true, false)),
            (NotificationKind::ExportReady, (true, true)),
        ];
        let always = [
            NotificationKind::ExportByAdministrator,
            NotificationKind::DetailsCorrected,
            NotificationKind::AgentsAskedFor,
            NotificationKind::SignInCapped,
            NotificationKind::FileHeldBack,
            NotificationKind::VirusFound,
            NotificationKind::FilesWaitForCheck,
            NotificationKind::FileLock,
            NotificationKind::AgentKeyRunsOutSoon,
            NotificationKind::OrganizationAgentPaused,
        ];
        assert_eq!(expected.len() + always.len(), NotificationKind::ALL.len());
        for (kind, (app, mail)) in expected {
            let value = |via| kind.setting(via).map(Setting::default_value);
            assert_eq!(value(Via::App), Some(Ok(app)), "{kind:?}");
            assert_eq!(value(Via::Mail), Some(Ok(mail)), "{kind:?}");
        }
        for kind in always {
            assert!(kind.setting(Via::App).is_none(), "{kind:?}");
            assert!(kind.setting(Via::Mail).is_none(), "{kind:?}");
        }
    }

    #[test]
    fn ntf_01_every_kind_has_a_sentence_for_the_customize_form() {
        for kind in NotificationKind::ALL {
            assert!(
                !crate::message::Message::from(kind.label())
                    .render()
                    .is_empty()
            );
        }
    }

    #[test]
    fn a_key_is_read_back_as_what_it_was_made_from() {
        let mut ids = crate::id::SequentialIds::default();
        let event = EventId::generate(&mut ids).unwrap();
        let comment = CommentId::generate(&mut ids).unwrap();
        for once in [Once::Event(event), Once::Mention(comment)] {
            assert_eq!(Once::of_key(&once.key()), Some(once));
        }
        assert_eq!(Once::of_key("mention:nothing"), None);
        assert_eq!(Once::of_key(""), None);
    }

    #[test]
    fn ntf_02_changes_wait_five_minutes_for_each_other() {
        assert_eq!(mail_batch().as_secs(), 300);
    }
}
