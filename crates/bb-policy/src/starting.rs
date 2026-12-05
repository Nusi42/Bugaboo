//! The starting roles (SEC-08, ADR-0025 decision 4 and amendment M6, M2-Q5): the one definition of
//! the seven roles every organization starts with.
//!
//! A system use case makes editable copies from it once, at the first start (never a migration);
//! after that the definition is read only by *Reset to the starting permissions*. The permissions,
//! field levels, *Who sees people* levels and the order are the tables of architecture §7
//! (*Starting roles*) and are written into the page from this code by `cargo xtask gen roles`
//! (DOC-GENERATED fails when the page differs), so there is no second copy to keep in step.

use std::collections::BTreeSet;

use bb_core::access::{FieldLevel, PeopleLevel};
use bb_core::fields::Field;
use bb_core::people_kinds::PeopleKind;
use bb_core::words;

use crate::catalogue::{OF_WORKING_HOURS, Permission};

words! {
    /// One of the seven roles every organization starts with, in the starting order (which is also
    /// the order for role labels). The word is the key that a copy keeps in its `starting` mark,
    /// also when it is renamed.
    pub enum StartingRole {
        /// Everything.
        Administrator => "administrator",
        /// Manages their projects, their sub-projects and who has which role there.
        ProjectLead => "project-lead",
        /// Works on issues.
        TeamMember => "team-member",
        /// Makes issues and changes their own.
        Contributor => "contributor",
        /// Only looks.
        Viewer => "viewer",
        /// Sees only what they reported, and sees people by role only.
        Guest => "guest",
        /// Sees and changes other people's working hours, and nothing else (ADR-0035, decision 8).
        /// Nobody has it at the start.
        Hr => "hr",
    }
    messages name = "starting-role.";
}

const C: FieldLevel = FieldLevel::CanChange;
const S: FieldLevel = FieldLevel::CanSee;
const H: FieldLevel = FieldLevel::Hidden;

const N: PeopleLevel = PeopleLevel::Names;
const R: PeopleLevel = PeopleLevel::RoleOnly;
const O: PeopleLevel = PeopleLevel::Hidden;

/// The permissions of a Contributor, which every role above it has too (M3-Q6). *Book time* starts
/// here (ADR-0035, decision 2). *Share dashboards* starts with the roles of *Share searches*
/// (ADR-0025, amendment 2026-11-24).
/// *See documents* starts here too (ADR-0025, amendment 2026-12-04).
const CONTRIBUTOR: [Permission; 9] = [
    Permission::SeeProjects,
    Permission::SeeIssues,
    Permission::CreateIssues,
    Permission::ChangeOwnIssues,
    Permission::Comment,
    Permission::ShareSearches,
    Permission::ShareDashboards,
    Permission::BookTime,
    Permission::SeeDocuments,
];

/// What a Team member has beyond a Contributor: also changing and deleting documents (ADR-0025,
/// amendment 2026-12-04).
const TEAM_MEMBER: [Permission; 6] = [
    Permission::CreateAgents,
    Permission::ChangeIssues,
    Permission::DeleteIssues,
    Permission::MoveIssues,
    Permission::ChangeDocuments,
    Permission::DeleteDocuments,
];

/// What a Project lead has beyond a Team member: also *Manage versions* (ADR-0025, amendment
/// 2026-12-04).
const PROJECT_LEAD: [Permission; 12] = [
    Permission::CreateSubProjects,
    Permission::MoveProjects,
    Permission::ChangeProjectSettings,
    Permission::DecideRoles,
    Permission::DecideWhatRolesSee,
    Permission::CheckAccess,
    Permission::EditAnyway,
    Permission::ManageIssueTypes,
    Permission::ManageLabels,
    Permission::ManageReleases,
    Permission::ManageWorkflows,
    Permission::ManageVersions,
];

/// A Viewer only looks, and shares what they found (ADR-0034, decision 2).
const VIEWER: [Permission; 5] = [
    Permission::SeeProjects,
    Permission::SeeIssues,
    Permission::ShareSearches,
    Permission::ShareDashboards,
    Permission::SeeDocuments,
];

/// A Guest sees only the issues they reported (no *See issues*), makes issues, changes their own
/// and comments on them.
const GUEST: [Permission; 4] = [
    Permission::SeeProjects,
    Permission::CreateIssues,
    Permission::ChangeOwnIssues,
    Permission::Comment,
];

/// Field levels of a field, in the order of the roles of [`StartingRole::ALL`]. A `match` with no
/// catch-all arm: a field without a row does not compile, so no field falls back to hidden. *HR*
/// gives no work in projects, so every field is hidden for it.
const fn field_levels(field: Field) -> [FieldLevel; 7] {
    match field {
        Field::Title | Field::Description | Field::FoundInRelease => [C, C, C, C, S, C, H],
        Field::Status
        | Field::Priority
        | Field::AssignedTo
        | Field::Labels
        | Field::PlannedForRelease => [C, C, C, S, S, S, H],
        Field::ReportedBy => [C, C, S, S, S, S, H],
        // *Time factor*: *Can change* for Project lead and Team member, *Hidden* for Guest
        // (ADR-0030, decision 4); the person on the bar may change it on their issue whatever this
        // says.
        Field::StartDate
        | Field::DueDate
        | Field::EstimatedTime
        | Field::TimeLeft
        | Field::TimeSpent
        | Field::TimeFactor => [C, C, C, S, S, H, H],
        Field::Tags => [C, C, C, C, S, S, H],
    }
}

/// *Who sees people* levels of a kind, in the order of the roles of [`StartingRole::ALL`]. A
/// `match` with no catch-all arm, like [`field_levels`]. *HR* sees every kind as *Hidden*.
const fn people_levels(kind: PeopleKind) -> [PeopleLevel; 7] {
    match kind {
        PeopleKind::AssignedTo
        | PeopleKind::LastChangedBy
        | PeopleKind::Authors
        | PeopleKind::Mentions => [N, N, N, N, N, R, O],
        PeopleKind::ReportedBy | PeopleKind::Editing | PeopleKind::Pictures => {
            [N, N, N, N, N, O, O]
        }
        // *Work times* start like *Project members*: Names for Administrator, Project lead and Team
        // member, Role only for Contributor and Viewer, Hidden for Guest and for HR (ADR-0030,
        // amendment M8).
        PeopleKind::Followers | PeopleKind::ProjectMembers | PeopleKind::WorkTimes => {
            [N, N, N, R, R, O, O]
        }
        PeopleKind::TimeEntries => [N, N, N, O, O, O, O],
    }
}

/// The level a new own field starts with for a role (architecture section 7, *The field
/// catalogue*): *Can see* for every role that sees projects, *Can change* for the roles that also
/// hold `changes_with` (*Change issues* for a field of issues). Whoever makes the field can change
/// it at once. The same rule gives a custom role its level when the field is made, and a starting
/// role its level again when it is reset.
#[must_use]
pub fn starting_own_field_level(
    permissions: &BTreeSet<Permission>,
    changes_with: Permission,
) -> FieldLevel {
    if !permissions.contains(&Permission::SeeProjects) {
        FieldLevel::Hidden
    } else if permissions.contains(&changes_with) {
        FieldLevel::CanChange
    } else {
        FieldLevel::CanSee
    }
}

impl StartingRole {
    /// The place of the role in the starting order, counting from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The permissions of the role.
    #[must_use]
    pub fn permissions(self) -> Vec<Permission> {
        match self {
            // Everything but the permissions of working hours: an administrator gives *HR* on
            // purpose (ADR-0035, decision 8).
            Self::Administrator => Permission::ALL
                .iter()
                .copied()
                .filter(|permission| !OF_WORKING_HOURS.contains(permission))
                .collect(),
            Self::ProjectLead => [&CONTRIBUTOR[..], &TEAM_MEMBER, &PROJECT_LEAD].concat(),
            Self::TeamMember => [&CONTRIBUTOR[..], &TEAM_MEMBER].concat(),
            Self::Contributor => CONTRIBUTOR.to_vec(),
            Self::Viewer => VIEWER.to_vec(),
            Self::Guest => GUEST.to_vec(),
            // Sees and changes working hours and nothing of the work in projects (ADR-0035).
            Self::Hr => OF_WORKING_HOURS.to_vec(),
        }
    }

    /// The level of a field for the role.
    #[must_use]
    pub fn field_level(self, field: Field) -> FieldLevel {
        field_levels(field)[self.index()]
    }

    /// The built-in fields the role cannot see.
    pub fn hidden_fields(self) -> impl Iterator<Item = Field> {
        Field::ALL
            .iter()
            .copied()
            .filter(move |field| self.field_level(*field) == FieldLevel::Hidden)
    }

    /// How the role sees people of a kind.
    #[must_use]
    pub fn people_level(self, kind: PeopleKind) -> PeopleLevel {
        people_levels(kind)[self.index()]
    }

    /// Whether everybody with the role needs two-step sign-in at the start: off for all.
    #[must_use]
    pub const fn two_step(self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::catalogue::Counts;

    #[test]
    fn the_roles_come_in_the_starting_order_with_their_own_keys_and_names() {
        let mut names = HashSet::new();
        for (at, role) in StartingRole::ALL.iter().copied().enumerate() {
            assert_eq!(role.index(), at);
            assert_eq!(StartingRole::from_code(role.code()), Some(role));
            assert_eq!(
                role.name().as_str(),
                format!("starting-role.{}", role.code())
            );
            assert!(names.insert(role.name()));
            assert!(
                !role.two_step(),
                "two-step sign-in is off for every starting role"
            );
        }
        assert_eq!(StartingRole::from_code("owner"), None);
    }

    #[test]
    fn sec_02_starting_roles_have_the_m4_permission_words() {
        // The words to create are the ones of M4, in the catalogue, the starting roles and the
        // generated table of the architecture chapter, and no role keeps the old words.
        let words = [
            (Permission::CreateIssues, "create-issues"),
            (Permission::CreateProjects, "create-projects"),
            (Permission::CreateSubProjects, "create-sub-projects"),
        ];
        let page = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/architecture/07-cross-cutting.md"),
        )
        .unwrap();
        for (permission, word) in words {
            assert_eq!(permission.code(), word);
            assert!(
                page.contains(&format!("| `{word}` |")),
                "the generated table lacks `{word}`"
            );
        }
        let held = |role: StartingRole| -> Vec<&'static str> {
            role.permissions()
                .iter()
                .map(|permission| permission.code())
                .collect()
        };
        for role in StartingRole::ALL.iter().copied() {
            for code in held(role) {
                assert!(
                    !code.starts_with("make-"),
                    "{role:?} holds the old word {code}"
                );
            }
        }
        assert!(held(StartingRole::Administrator).contains(&"create-projects"));
        assert!(held(StartingRole::ProjectLead).contains(&"create-sub-projects"));
        assert!(held(StartingRole::Guest).contains(&"create-issues"));
    }

    #[test]
    fn qry_06_every_starting_role_but_guest_starts_with_share_searches_and_it_counts_in_projects() {
        // *HR* gives no work in projects (ADR-0035, decision 8), so it shares nothing either.
        for role in StartingRole::ALL.iter().copied() {
            assert_eq!(
                role.permissions().contains(&Permission::ShareSearches),
                !matches!(role, StartingRole::Guest | StartingRole::Hr),
                "{role:?}"
            );
        }
        assert_eq!(Permission::ShareSearches.counts(), Counts::Project);
        assert!(Permission::ShareSearches.keys_may_hold());
    }

    #[test]
    fn cf_06_a_new_own_field_starts_can_see_for_all_and_can_change_from_team_member_up() {
        let level = |role: StartingRole| {
            starting_own_field_level(
                &role.permissions().into_iter().collect(),
                Permission::ChangeIssues,
            )
        };
        for role in [
            StartingRole::Administrator,
            StartingRole::ProjectLead,
            StartingRole::TeamMember,
        ] {
            assert_eq!(level(role), FieldLevel::CanChange, "{role:?}");
        }
        for role in [
            StartingRole::Contributor,
            StartingRole::Viewer,
            StartingRole::Guest,
        ] {
            assert_eq!(level(role), FieldLevel::CanSee, "{role:?}");
        }
        assert_eq!(
            starting_own_field_level(&BTreeSet::new(), Permission::ChangeIssues),
            FieldLevel::Hidden
        );
    }

    #[test]
    fn time_12_hr_holds_the_permissions_of_working_hours_and_nobody_else_does() {
        let hr = OF_WORKING_HOURS;
        assert_eq!(StartingRole::Hr.permissions(), hr.to_vec());
        for role in StartingRole::ALL.iter().copied() {
            if role != StartingRole::Hr {
                for permission in hr {
                    assert!(!role.permissions().contains(&permission), "{role:?}");
                }
            }
        }
        // It comes after *Guest*, gives no work in projects and sees nobody in projects.
        assert_eq!(StartingRole::ALL.last(), Some(&StartingRole::Hr));
        assert_eq!(StartingRole::Hr.hidden_fields().count(), Field::ALL.len());
        for kind in PeopleKind::ALL.iter().copied() {
            assert_eq!(StartingRole::Hr.people_level(kind), PeopleLevel::Hidden);
        }
        // Both count for the whole organization, and no access key holds them.
        for permission in hr {
            assert_eq!(permission.counts(), Counts::Organization);
            assert!(!permission.keys_may_hold());
        }
    }
}
