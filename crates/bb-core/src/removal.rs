//! What *Remove a person* does with each kind of record that names the person (PRIV-04, ADR-0044,
//! decision 6): the one table the plan of a removal reads. A kind is deleted with the account when
//! it only serves the person, kept by law for its keep period (ADR-0045), or kept as a record of the
//! organization, which shows the person as *Former user* from then on. Every kind that is not named
//! here is kept: deleting a record of the organization has to be decided, never fallen into.

use jiff::Timestamp;

use crate::id::{JobId, UserId};
use crate::keeping::KeepKind;
use crate::personal::{Entity, EntityMarks, Link};

/// What a removal does with the records of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtRemoval {
    /// The rows in which the person is one of `by` are deleted in the change that removes the
    /// person: they only served their account. Rows that name the person in another way (a
    /// notification they caused for somebody else, an agent of another person they made) are
    /// kept, shown with *Former user*.
    Deleted {
        /// What the person is to a row that goes.
        by: &'static [Link],
    },
    /// Kept; the person is shown as *Former user* in it.
    KeptAsFormerUser,
    /// Kept for the keep period of this kind of the keep rules, then deleted by them.
    KeptByLaw(KeepKind),
}

const fn marks<E: Entity>() -> EntityMarks {
    E::MARKS
}

/// A kind of record of the account and what the person is to a row of it that goes.
const fn deleted<E: Entity>(by: &'static [Link]) -> (EntityMarks, &'static [Link]) {
    (E::MARKS, by)
}

/// The person holds it, is its subject, wrote it or is its recipient: their own row.
const OWN: &[Link] = &[Link::Holder, Link::Subject, Link::Author, Link::Recipient];
const HOLDER: &[Link] = &[Link::Holder];
const SUBJECT: &[Link] = &[Link::Subject];
const AUTHOR: &[Link] = &[Link::Author];
const RECIPIENT: &[Link] = &[Link::Recipient];

/// The kinds that only serve the person's account (ADR-0044, decision 6), each with what the
/// person is to a row that goes: sign-in, keys and grants, handle, settings, private saved
/// searches and their e-mailed searches, drafts, locks and the notes for and from them, the notifications they get and their
/// follows of issues and of documents, work times and the away times that are theirs, the agents they hold and their standing
/// rules, the requests of programs for agents asked of them, the hand-overs they made, the rows
/// that give them roles (their memberships end), the
/// invitations they made or got (sign-in records of the account, used or not), and the files of
/// *Download my data* made of them, and the jobs whose payload names them. A note of an edit goes
/// where the person is its recipient; a note they caused for somebody else stays, like a
/// notification. Rows that name nobody themselves
/// (the projects and permissions of a key or a grant, the codes and tokens of a grant, the columns
/// of a search) go with the row they belong to, through the module that deletes it.
const DELETED: &[(EntityMarks, &[Link])] = &[
    deleted::<crate::sign_in::PasswordLogin>(HOLDER),
    deleted::<crate::sign_in::SignInSession>(HOLDER),
    deleted::<crate::sign_in::TwoStep>(HOLDER),
    deleted::<crate::sign_in::BackupCode>(HOLDER),
    deleted::<crate::sign_in::StoredPasskey>(HOLDER),
    deleted::<crate::access_key::AccessKey>(HOLDER),
    deleted::<crate::oauth::OAuthGrant>(HOLDER),
    deleted::<crate::handle::PersonHandle>(SUBJECT),
    deleted::<crate::settings::StoredPersonSetting>(SUBJECT),
    deleted::<crate::settings::PersonSettingCounter>(SUBJECT),
    deleted::<crate::saved_search::SavedSearch>(AUTHOR),
    deleted::<crate::dashboard::Dashboard>(AUTHOR),
    deleted::<crate::search_mail::SearchMail>(HOLDER),
    deleted::<crate::edit::Draft>(AUTHOR),
    deleted::<crate::edit::EditLock>(HOLDER),
    deleted::<crate::edit::EditNotice>(RECIPIENT),
    deleted::<crate::notification::Notification>(RECIPIENT),
    deleted::<crate::follow::Follower>(SUBJECT),
    deleted::<crate::document::links::DocumentFollower>(SUBJECT),
    deleted::<crate::pin::Pin>(HOLDER),
    deleted::<crate::recently_opened::Opened>(HOLDER),
    deleted::<crate::document::FileLock>(HOLDER),
    deleted::<crate::work_times::record::UsualWorkDay>(SUBJECT),
    deleted::<crate::work_times::record::AwayTime>(SUBJECT),
    deleted::<crate::work_times::record::ProjectShare>(SUBJECT),
    deleted::<crate::time::entry::Timer>(SUBJECT),
    deleted::<crate::agent::Agent>(HOLDER),
    deleted::<crate::agent_request::AgentRequest>(HOLDER),
    deleted::<crate::agent_records::StandingRule>(AUTHOR),
    deleted::<crate::agent_records::HandOver>(&[Link::Actor]),
    deleted::<crate::access::Assignment>(HOLDER),
    deleted::<crate::access::GroupMember>(SUBJECT),
    deleted::<crate::sign_in::Invitation>(&[Link::Author, Link::Recipient]),
    deleted::<crate::data_export::DataExport>(OWN),
    // A job that waits names the person in its payload (a queued e-mail to them); one that names
    // them only by the address is found by it (`RemovalStore::delete_jobs_with_address`).
    deleted::<crate::job::Job>(SUBJECT),
];

words! {
    /// The module that deletes the records of a kind a removal deletes together with their parts
    /// (M10-F213): a part names nobody itself, so the links of the removal never find it, and only
    /// the module of its record takes it along. The change of a removal calls each of them once.
    pub enum RecordModule {
        /// The access keys, with their permissions and projects.
        AccessKeys => "access-keys",
        /// The grants of AI apps, with their projects, codes and tokens.
        ConnectedApps => "connected-apps",
        /// The standing rules of agents, with what they found and their open proposals.
        StandingRules => "standing-rules",
        /// The private saved searches, with their columns, limits, shares and pins.
        SavedSearches => "saved-searches",
        /// The private dashboards and *Home*, with their boxes, shares and pins.
        Dashboards => "dashboards",
    }
}

/// What a removal does with a part of a record it deletes (M10-F213, M10-F215).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartAtRemoval {
    /// It goes with its record, deleted by the module of the record.
    GoesWith(RecordModule),
    /// It goes with its record while it is open, and stays as history of its issue once it is
    /// decided: the plan of the removal names it among what stays of a record it deletes.
    StaysWhenDecided(RecordModule),
}

impl PartAtRemoval {
    /// The module that deletes the record of the part.
    #[must_use]
    pub const fn module(self) -> RecordModule {
        match self {
            Self::GoesWith(module) | Self::StaysWhenDecided(module) => module,
        }
    }
}

/// Every part of a record of a kind the removal deletes, with what becomes of it: the one place
/// that joins the deleted kinds of [`DELETED`], the parts of a record (`#[person_for(part_of)]`)
/// and the module that deletes them (M10-F213). A part of a deleted kind that is missing here
/// fails `priv_04_every_part_of_a_deleted_kind_goes_with_it`.
const PARTS: &[(EntityMarks, PartAtRemoval)] = &[
    (
        marks::<crate::access_key::AccessKeyPermission>(),
        PartAtRemoval::GoesWith(RecordModule::AccessKeys),
    ),
    (
        marks::<crate::access_key::AccessKeyProject>(),
        PartAtRemoval::GoesWith(RecordModule::AccessKeys),
    ),
    (
        marks::<crate::oauth::OAuthGrantProject>(),
        PartAtRemoval::GoesWith(RecordModule::ConnectedApps),
    ),
    (
        marks::<crate::agent_records::RuleMatch>(),
        PartAtRemoval::GoesWith(RecordModule::StandingRules),
    ),
    (
        marks::<crate::agent_records::Proposal>(),
        PartAtRemoval::StaysWhenDecided(RecordModule::StandingRules),
    ),
    (
        marks::<crate::saved_search::SearchColumn>(),
        PartAtRemoval::GoesWith(RecordModule::SavedSearches),
    ),
    (
        marks::<crate::saved_search::SearchCardLimit>(),
        PartAtRemoval::GoesWith(RecordModule::SavedSearches),
    ),
    (
        marks::<crate::saved_search::SearchShare>(),
        PartAtRemoval::GoesWith(RecordModule::SavedSearches),
    ),
    (
        marks::<crate::dashboard::DashboardBox>(),
        PartAtRemoval::GoesWith(RecordModule::Dashboards),
    ),
    (
        marks::<crate::dashboard::DashboardShare>(),
        PartAtRemoval::GoesWith(RecordModule::Dashboards),
    ),
];

/// Every part of a record of a kind the removal deletes, with what becomes of it.
pub fn parts_of_deleted() -> impl Iterator<Item = (EntityMarks, PartAtRemoval)> {
    PARTS.iter().copied()
}

/// What a removal does with the part of the entity of `kind`; none when it is no part of a record
/// the removal deletes.
#[must_use]
pub fn part_at_removal(kind: &EntityMarks) -> Option<PartAtRemoval> {
    PARTS
        .iter()
        .find(|(part, _)| part.name() == kind.name())
        .map(|(_, fate)| *fate)
}

/// A removal that is not finished yet (ADR-0044, decision 6): the change of the removal writes it
/// and the job `privacy.finish-removal` deletes it with its last step, so a person is being removed
/// exactly while this row exists. The name, the address and the handles the job still scrubs from
/// the changes are no part of it: they are a stored secret of their own (`privacy.removal.<ID>`),
/// encrypted with a key of their own, which goes with the row. While the row exists, the comments that go are already hidden (in the trash, kept from being
/// restored and from every search), but the person's name, handles and address may still stand in
/// the changes of the events, the history and the notifications that name them only by those
/// words: the job scrubs them a page of each table at a time, right after the change, without
/// undue delay (GDPR Art. 17(1)). A job that gives up is tried again every day, and the status page
/// counts the removal until it is finished.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct PendingRemoval {
    /// The person who is being removed.
    #[personal(category = "identity", basis = "legal_obligation")]
    #[person(subject)]
    pub person: UserId,
    /// Whether the person's comments go (the choice of the removal); they are hidden from the
    /// change of the removal on, and deleted by the job.
    #[not_personal]
    pub comments_go: bool,
    /// The job that does the next step; only this job may do it, so a step that runs twice never
    /// queues a second chain.
    #[not_personal]
    pub job: JobId,
    /// The next step, as the payload of the job writes it: IDs and a place in a table, no word of
    /// the person.
    #[personal(category = "technical", basis = "legal_obligation")]
    pub step: String,
    /// When the person was removed.
    #[personal(category = "activity", basis = "legal_obligation")]
    pub created_at: Timestamp,
    /// When the last step ended.
    #[not_personal]
    pub updated_at: Timestamp,
}

/// Every kind a removal deletes rows of, each with what the person is to a row that goes.
pub fn deleted_kinds() -> impl Iterator<Item = (EntityMarks, &'static [Link])> {
    DELETED.iter().copied()
}

/// Whether `kind` is the files of *Download my data*: the plan names them in words of their own,
/// so an administrator gives a file that was not fetched yet to the person before it goes.
#[must_use]
pub fn is_data_export(kind: &EntityMarks) -> bool {
    kind.name() == marks::<crate::data_export::DataExport>().name()
}

/// Whether rows of `kind` stay when they are shared with others: a saved search or a dashboard
/// shared with a group or a project is no longer the person's alone, so the removal keeps it,
/// shown with *Former user* as its maker (M5-F62, ADR-0050, decision 11); a private one, and the
/// person's *Home*, go with the account.
#[must_use]
pub fn kept_when_shared(kind: &EntityMarks) -> bool {
    [
        marks::<crate::saved_search::SavedSearch>(),
        marks::<crate::dashboard::Dashboard>(),
    ]
    .iter()
    .any(|shared| shared.name() == kind.name())
}

/// The kinds the law keeps for their period: work days, whose periods and breaks belong to them
/// (`ArbZG` §16, ADR-0035, decision 7), and the security log.
const KEPT_BY_LAW: &[(EntityMarks, KeepKind)] = &[
    (
        marks::<crate::working_time::record::WorkDay>(),
        KeepKind::WorkDays,
    ),
    (
        marks::<crate::security_log::SecurityLogEntry>(),
        KeepKind::SecurityLog,
    ),
];

/// What a removal does with the records of the entity of `kind`.
#[must_use]
pub fn at_removal(kind: &EntityMarks) -> AtRemoval {
    if let Some((_, by)) = DELETED
        .iter()
        .find(|(deleted, _)| deleted.name() == kind.name())
    {
        return AtRemoval::Deleted { by };
    }
    KEPT_BY_LAW
        .iter()
        .find(|(kept, _)| kept.name() == kind.name())
        .map_or(AtRemoval::KeptAsFormerUser, |(_, period)| {
            AtRemoval::KeptByLaw(*period)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priv_04_every_kind_named_by_the_removal_names_a_person_and_is_named_once() {
        let mut names: Vec<&str> = DELETED
            .iter()
            .map(|(marks, _)| marks)
            .chain(KEPT_BY_LAW.iter().map(|(marks, _)| marks))
            .map(EntityMarks::name)
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "a kind is named twice");
        let nobody: Vec<&str> = DELETED
            .iter()
            .map(|(marks, _)| marks)
            .chain(KEPT_BY_LAW.iter().map(|(marks, _)| marks))
            .filter(|marks| marks.person_links().links().is_empty())
            .map(EntityMarks::name)
            .collect();
        assert!(
            nobody.is_empty(),
            "these name nobody, so the walk never finds them: {nobody:?}"
        );
        // Every link a deleted kind goes by is a link the kind has.
        let unknown: Vec<&str> = DELETED
            .iter()
            .filter(|(marks, by)| {
                !by.iter().any(|link| {
                    marks
                        .person_links()
                        .links()
                        .iter()
                        .any(|has| has.link() == Some(*link))
                })
            })
            .map(|(marks, _)| marks.name())
            .collect();
        assert!(unknown.is_empty(), "no link of these goes: {unknown:?}");
    }

    /// The kinds whose rows name a person as their holder or subject and that the table above does
    /// not name, each decided: records of the organization kept with *Former user* (work, time,
    /// history, events), rows that go with the row they belong to through their own module (the
    /// projects of a key or a grant, a value of a time entry), and the person and their removal
    /// themselves. A new kind that names its holder or subject has to be added to one of these.
    const KEPT_ON_PURPOSE: &[&str] = &[
        "IssueWork",
        "Proposal",
        "LegacyAdministrator",
        "AccessKeyPermission",
        "AccessKeyProject",
        "OAuthGrantProject",
        "ManyChangeRun",
        "EmailChange",
        "TimeEntry",
        "TimeEntryValue",
        "DomainEvent",
        "AssignedPerson",
        "IssueTimeFactor",
        "WorkBreak",
        "WorkPeriod",
        "StoredFieldValue",
        "Person",
        "PersonStanding",
        "PendingRemoval",
        "HistoryRowNamingPerson",
        "RowNamingPerson",
    ];

    #[test]
    fn priv_04_every_kind_held_by_a_person_or_about_one_is_decided_at_removal() {
        let named = |kind: &EntityMarks| {
            DELETED
                .iter()
                .map(|(marks, _)| marks)
                .chain(KEPT_BY_LAW.iter().map(|(marks, _)| marks))
                .any(|marks| marks.name() == kind.name())
                || KEPT_ON_PURPOSE.contains(&kind.name())
        };
        let undecided: Vec<&str> = crate::entities::ALL
            .iter()
            .filter(|kind| {
                kind.person_links()
                    .links()
                    .iter()
                    .any(|link| matches!(link.link(), Some(Link::Holder | Link::Subject)))
            })
            .filter(|kind| !named(kind))
            .map(EntityMarks::name)
            .collect();
        assert!(
            undecided.is_empty(),
            "say whether a removal deletes these or keeps them as Former user: {undecided:?}"
        );
    }

    #[test]
    fn priv_04_every_part_of_a_deleted_kind_goes_with_it() {
        use crate::personal::LinkScope;
        // Every entity that is a part of a record a removal deletes is named with the module
        // that deletes it, and nothing else is.
        let mut parts: Vec<&str> = crate::entities::ALL
            .iter()
            .filter(|entity| {
                entity
                    .person_links()
                    .links()
                    .iter()
                    .any(|link| match link.scope() {
                        LinkScope::PartOf { of } => {
                            matches!(at_removal(&of.marks), AtRemoval::Deleted { .. })
                        }
                        _ => false,
                    })
            })
            .map(EntityMarks::name)
            .collect();
        parts.sort_unstable();
        let mut named: Vec<&str> = PARTS.iter().map(|(part, _)| part.name()).collect();
        named.sort_unstable();
        assert_eq!(parts, named, "a part of a deleted kind without its module");
        // Every module is the module of a deleted kind with parts.
        for module in RecordModule::ALL {
            assert!(
                PARTS.iter().any(|(_, fate)| fate.module() == *module),
                "{module:?} deletes no part"
            );
        }
        assert_eq!(
            part_at_removal(&marks::<crate::agent_records::Proposal>()),
            Some(PartAtRemoval::StaysWhenDecided(RecordModule::StandingRules))
        );
    }

    #[test]
    fn priv_04_the_work_days_and_the_security_log_are_kept_by_law_and_comments_stay() {
        assert_eq!(
            at_removal(&marks::<crate::working_time::record::WorkDay>()),
            AtRemoval::KeptByLaw(KeepKind::WorkDays)
        );
        assert_eq!(
            at_removal(&marks::<crate::security_log::SecurityLogEntry>()),
            AtRemoval::KeptByLaw(KeepKind::SecurityLog)
        );
        assert_eq!(
            at_removal(&marks::<crate::comment::Comment>()),
            AtRemoval::KeptAsFormerUser
        );
        assert_eq!(
            at_removal(&marks::<crate::sign_in::PasswordLogin>()),
            AtRemoval::Deleted { by: HOLDER }
        );
        // A notification goes with the person it was for, not with the person who caused it.
        assert_eq!(
            at_removal(&marks::<crate::notification::Notification>()),
            AtRemoval::Deleted { by: RECIPIENT }
        );
    }
}
