//! The permission catalogue (ADR-0025 decision 1, architecture §7): the one list of what a role
//! can allow.
//!
//! Every permission has a key (`see-projects`, also the value of `x-permission` in the API
//! description), a topic, a plain sentence as a message, where it counts and a kind. The API
//! description, the role page, SEC-MATRIX and the docs are made from this list. A later
//! milestone adds its permissions here with their sentences, kinds and starting values in the
//! same change. Enforced by: ARCH-PERMS (every route declares one of these keys or `public`,
//! `signed-in`, `own-account`; every permission is used and has its message).

use bb_core::agent::AgentOwner;
use bb_core::{words, words_in_api};

pub use crate::parts::{Counts, Kind, Topic};

/// The permissions an access key never keeps, whatever its choice, even *Everything I can do*
/// and single permissions (decisions on access keys and M3-Q6): a key cannot invite people,
/// change who has which role or change the settings of the organization (which could switch off
/// the two-step requirement, open signing up or change how long sessions last), take over
/// somebody's editing, change issue types, layouts, fields, labels and tags, or read or change
/// other people's working hours (ADR-0025, amendment M6), enter their work times (amendment M8) or
/// download their data or remove them (amendment M9).
/// These stay in the app, where the person is signed in. Defined once, here beside the kinds a
/// key's choice keeps; narrowing, the key form and the key's own checks all
/// read this list.
// The permissions of working hours, `OF_WORKING_HOURS` below, *Enter work times for others*
// (ADR-0025, amendment M8), *Download someone's data* and *Remove people* (amendment M9).
pub const NOT_FOR_KEYS: &[Permission] = &[
    Permission::ManageInvitations,
    Permission::ManagePeople,
    Permission::ManageGroups,
    Permission::ManageRoles,
    Permission::DecideRoles,
    Permission::DecideWhatRolesSee,
    Permission::ChangeOrganizationSettings,
    Permission::EditAnyway,
    Permission::ManageIssueTypes,
    Permission::ManageFields,
    Permission::ManageLabels,
    Permission::ManageReleases,
    Permission::ManageVersions,
    Permission::ManageWorkflows,
    Permission::SeeWorkingHoursOfOthers,
    Permission::ChangeWorkingHoursOfOthers,
    Permission::EnterWorkTimesForOthers,
    Permission::DownloadSomeonesData,
    Permission::RemovePeople,
];

/// The permissions an agent never holds besides every permission of kind *Manage* (AI-30,
/// ADR-0029): the permissions of working hours (ADR-0035, decision 9) and *Create agents that work
/// for you*, so an agent makes no agents. The rule that every permission of kind *Manage*, which
/// includes *Take over text someone else is editing*, is out too is in
/// [`Permission::agents_may_hold`], so a new permission of that kind needs no entry here. Defined
/// once, here beside [`NOT_FOR_KEYS`].
pub const NOT_FOR_AGENTS: &[Permission] = &[
    Permission::SeeWorkingHoursOfOthers,
    Permission::ChangeWorkingHoursOfOthers,
    Permission::CreateAgents,
];

/// The permissions only an agent of the organization may hold, never an agent of a person: the one
/// difference between the two owners (ADR-0029, ADR-0025). *Import issues* joins the list with the
/// imports; until then the two hold the same.
pub const ONLY_FOR_AGENTS_OF_THE_ORGANIZATION: &[Permission] = &[];

/// The permissions of working hours: what the starting role *HR* holds, what nobody holds at the
/// start, and what a person who decides every role gives without holding them (ADR-0025,
/// amendment M6; ADR-0035, decision 8). Defined once, here.
pub const OF_WORKING_HOURS: [Permission; 2] = [
    Permission::SeeWorkingHoursOfOthers,
    Permission::ChangeWorkingHoursOfOthers,
];

/// Declares the permissions: one line per permission, with the key, topic, where it counts and
/// kind. The sentence on the role page is the message `permission.<key>`. Everything else is made
/// from this list.
macro_rules! permissions {
    ($($(#[$doc:meta])* $variant:ident => ($key:literal, $topic:ident, $counts:ident, $kind:ident)),+ $(,)?) => {
        words! {
            /// One thing a role can allow. The key is as stored and as written in `x-permission`.
            pub enum Permission {
                $($(#[$doc])* $variant => $key),+
            }
            messages sentence = "permission.";
        }

        impl Permission {
            /// What the permission is about.
            #[must_use]
            pub const fn topic(self) -> Topic {
                match self { $(Self::$variant => Topic::$topic),+ }
            }

            /// Where the permission counts.
            #[must_use]
            pub const fn counts(self) -> Counts {
                match self { $(Self::$variant => Counts::$counts),+ }
            }

            /// What an access key's choice keeps.
            #[must_use]
            pub const fn kind(self) -> Kind {
                match self { $(Self::$variant => Kind::$kind),+ }
            }

            /// Whether an access key may hold the permission at all ([`NOT_FOR_KEYS`] says which it
            /// may not).
            #[must_use]
            pub fn keys_may_hold(self) -> bool {
                !NOT_FOR_KEYS.contains(&self)
            }

            /// Whether an agent with this owner may hold the permission at all: never one of kind
            /// *Manage*, never one of [`NOT_FOR_AGENTS`], and one of
            /// [`ONLY_FOR_AGENTS_OF_THE_ORGANIZATION`] only when the organization is responsible
            /// for the agent.
            #[must_use]
            pub fn agents_may_hold(self, owner: AgentOwner) -> bool {
                self.kind() != Kind::Manage
                    && !NOT_FOR_AGENTS.contains(&self)
                    && (matches!(owner, AgentOwner::Organization)
                        || !ONLY_FOR_AGENTS_OF_THE_ORGANIZATION.contains(&self))
            }

            /// Whether an agent with this owner keeps the permission of its role: the one rule of
            /// what an agent holds (ADR-0029). It holds it through its key, so it is a permission
            /// a key may hold and an agent with this owner may hold.
            #[must_use]
            pub fn kept_by_agent_of(self, owner: AgentOwner) -> bool {
                self.keys_may_hold() && self.agents_may_hold(owner)
            }
        }
    };
}

permissions! {
    /// See the project and what is in it.
    SeeProjects => ("see-projects", Projects, Project, See),
    /// Create projects at the top level.
    CreateProjects => ("create-projects", Projects, Organization, Change),
    /// Create sub-projects inside the project.
    CreateSubProjects => ("create-sub-projects", Projects, Project, Change),
    /// Move sub-projects into or out of the project.
    MoveProjects => ("move-projects", Projects, Project, Change),
    /// Change the project's name, short name and settings.
    ChangeProjectSettings => ("change-project-settings", Projects, Project, Manage),
    /// See every issue of the project; without it, only the issues the person reported.
    SeeIssues => ("see-issues", Issues, Project, See),
    /// Create issues in the project.
    CreateIssues => ("create-issues", Issues, Project, Change),
    /// Change anybody's issues, in the fields the person may change.
    ChangeIssues => ("change-issues", Issues, Project, Change),
    /// Change the issues the person reported, in the fields they may change.
    ChangeOwnIssues => ("change-own-issues", Issues, Project, Change),
    /// Write comments on the issues the person sees.
    Comment => ("comment", Issues, Project, Change),
    /// Delete issues into the trash.
    DeleteIssues => ("delete-issues", Issues, Project, Change),
    /// Move issues into or out of the project.
    MoveIssues => ("move-issues", Issues, Project, Change),
    /// Share saved searches with the project, or with a group the person is in.
    ShareSearches => ("share-searches", Issues, Project, Change),
    /// Share dashboards with the project, or with a group the person is in (CFG-03, ADR-0050,
    /// decision 2).
    ShareDashboards => ("share-dashboards", Issues, Project, Change),
    /// Take over long text that somebody else is editing; their text is kept.
    EditAnyway => ("edit-anyway", Issues, Project, Manage),
    /// Manage issue types, kinds of relation and layouts.
    ManageIssueTypes => ("manage-issue-types", WorkSettings, Project, Manage),
    /// Manage workflows: change statuses and status changes and make them count.
    ManageWorkflows => ("manage-workflows", WorkSettings, Project, Manage),
    /// Create, change and retire fields.
    ManageFields => ("manage-fields", WorkSettings, Organization, Manage),
    /// Manage labels and tags, also renaming and combining them.
    ManageLabels => ("manage-labels", WorkSettings, Project, Manage),
    /// Make, rename, date, mark and retire the releases of the project, and delete one that no
    /// issue names (ISS-08, ADR-0049, decision 5).
    ManageReleases => ("manage-releases", WorkSettings, Project, Manage),
    /// See the project's folders, pages and files (ADR-0025, amendment 2026-12-04; ADR-0051,
    /// decision 5).
    SeeDocuments => ("see-documents", Documents, Project, See),
    /// Create and change folders, pages and files, and upload new versions (ADR-0051, decision 5).
    ChangeDocuments => ("change-documents", Documents, Project, Change),
    /// Delete folders, pages and files into the trash and restore them (ADR-0051, decision 5).
    DeleteDocuments => ("delete-documents", Documents, Project, Change),
    /// Delete an older version of a document for good (ADR-0051, decisions 4 and 5).
    ManageVersions => ("manage-versions", Documents, Project, Manage),
    /// Decide who has which role, including *No access*.
    DecideRoles => ("decide-roles", People, Project, Manage),
    /// Decide which fields and which people information each role sees.
    DecideWhatRolesSee => ("decide-what-roles-see", People, Project, Manage),
    /// Check what other people can do, and why.
    CheckAccess => ("check-access", People, Project, See),
    /// See everybody's e-mail address and correct their names.
    ManagePeople => ("manage-people", People, Organization, Manage),
    /// Invite people and take invitations back.
    ManageInvitations => ("manage-invitations", People, Organization, Manage),
    /// Create, rename and delete groups and change who is in them.
    ManageGroups => ("manage-groups", People, Organization, Manage),
    /// Create, change and delete roles.
    ManageRoles => ("manage-roles", People, Organization, Manage),
    /// Change organization settings.
    ChangeOrganizationSettings => ("change-organization-settings", Settings, Organization, Manage),
    /// See how the server is doing.
    SeeStatus => ("see-status", Settings, Organization, See),
    /// Book one's own time on the issues one sees, and change and delete one's own time entries
    /// (ADR-0035, decision 2).
    BookTime => ("book-time", Time, Project, Change),
    /// Create agents of their own, and hand them work in the project (M7-Q1, ADR-0029).
    CreateAgents => ("create-agents", Agents, Project, Change),
    /// See other people's working hours on *Working hours of others* (ADR-0035, decision 8).
    SeeWorkingHoursOfOthers => ("see-working-hours-of-others", Time, Organization, See),
    /// Change other people's work days, always with a reason (ADR-0035, decision 7).
    ChangeWorkingHoursOfOthers => ("change-working-hours-of-others", Time, Organization, Manage),
    /// Enter and change other people's usual work days, work hours and away times, never the note
    /// of an away time (ADR-0030, decision 2; ADR-0025, amendment M8).
    EnterWorkTimesForOthers => ("enter-work-times-for-others", Time, Organization, Manage),
    /// Make the file of *Download my data* for somebody else, always with a reason; the person is
    /// told (ADR-0044, decision 4).
    DownloadSomeonesData => ("download-someones-data", People, Organization, Manage),
    /// Remove a switched-off person for good, after the plan of what is deleted, what stays as
    /// *Former user* and what the law keeps until when (ADR-0044, decision 6).
    RemovePeople => ("remove-people", People, Organization, Manage),
}

words_in_api!(Permission, "One permission of the catalogue.");

/// A set of permissions as bits, one per permission in the order of [`Permission::ALL`]: a
/// compact way for property tests to draw any set of the catalogue.
pub type PermissionBits = u64;

const _: () = assert!(
    Permission::ALL.len() < PermissionBits::BITS as usize,
    "the catalogue outgrew PermissionBits"
);

impl Permission {
    /// Every set of permissions of the catalogue, as bits.
    #[must_use]
    pub const fn every_set() -> std::ops::Range<PermissionBits> {
        0..(1 << Self::ALL.len())
    }

    /// The permissions whose bits are set.
    #[must_use]
    pub fn set_of(bits: PermissionBits) -> std::collections::BTreeSet<Self> {
        Self::ALL
            .iter()
            .enumerate()
            .filter(|(at, _)| bits & (1 << at) != 0)
            .map(|(_, permission)| *permission)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bb_core::UnknownWord;
    use bb_core::message::Message;
    use bb_core::technical::TechnicalName;

    use super::*;

    #[test]
    fn the_keys_are_technical_names_and_unique() {
        let mut seen = HashSet::new();
        for permission in Permission::ALL {
            assert!(TechnicalName::new(permission.code()).is_ok());
            assert!(seen.insert(permission.code()));
            assert_eq!(permission.code().parse(), Ok(*permission));
        }
        assert_eq!("see-everything".parse::<Permission>(), Err(UnknownWord));
    }

    #[test]
    fn every_permission_and_topic_has_its_own_sentence_in_the_catalog() {
        let mut seen = HashSet::new();
        for permission in Permission::ALL {
            let key = permission.sentence();
            assert_eq!(key.as_str(), format!("permission.{}", permission.code()));
            assert!(seen.insert(key));
            assert!(!Message::from(key).render().is_empty());
        }
        for topic in Topic::ALL {
            assert!(!Message::from(topic.name()).render().is_empty());
        }
    }

    #[test]
    fn ai_30_an_agent_holds_no_manage_permission_and_none_of_working_hours() {
        let owner = AgentOwner::Person(bb_core::id::UserId::from_random([1; 16]));
        for permission in Permission::ALL {
            if permission.kind() == Kind::Manage || OF_WORKING_HOURS.contains(permission) {
                assert!(!permission.agents_may_hold(owner), "{permission:?}");
            }
        }
        assert!(!Permission::EditAnyway.agents_may_hold(owner));
        assert!(!Permission::CreateAgents.agents_may_hold(owner));
        assert!(Permission::Comment.agents_may_hold(owner));
    }

    #[test]
    fn a_permission_is_written_as_its_key_in_json() {
        let json = serde_json::to_string(&Permission::SeeProjects).unwrap();
        assert_eq!(json, "\"see-projects\"");
        assert_eq!(
            serde_json::from_str::<Permission>(&json).unwrap(),
            Permission::SeeProjects
        );
        assert!(serde_json::from_str::<Permission>("\"nope\"").is_err());
    }
}
