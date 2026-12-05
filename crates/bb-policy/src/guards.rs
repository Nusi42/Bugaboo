//! Nobody locks the organization out, and nobody gives what they do not have (ADR-0025
//! decision 6, SEC-02, SEC-08).
//!
//! Two rules, as pure functions the management use cases call inside their change:
//! - **The last administrator:** a change that would leave no person who holds both *Manage
//!   roles* and *Decide who has which role* for the whole organization (through their own row or
//!   a group) is refused. Enforced by: the test `sec_08_nobody_can_remove_the_last_way_to_manage_roles`.
//! - **No escalation:** a person can add a permission to a role, or give a role, only when they
//!   hold every permission of it at that place themselves. Enforced by: the tests
//!   `sec_08_nobody_adds_a_permission_they_do_not_hold_to_a_role` and
//!   `sec_02_nobody_gives_a_role_with_more_than_they_hold_there`. The rule has one exception, for
//!   the permissions of working hours that nobody holds at the start (ADR-0025, amendment M6): a
//!   person who holds both *Manage roles* and *Decide who has which role* for the whole organization
//!   gives, adds and resets them without holding them ([`ensure_no_escalation`]). Enforced by: the test
//!   `sec_02_a_person_who_decides_every_role_gives_adds_and_resets_hr_without_holding_its_permissions`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use bb_core::access::Assignment;
use bb_core::id::{GroupId, RoleId, UserId};

use crate::catalogue::{Counts, OF_WORKING_HOURS, Permission};
use crate::evaluate::{Evaluation, Place, RoleData};
use crate::tree::Policy;

/// The pair of the last-administrator rule: whoever holds both for the whole organization can
/// manage roles and decide who has which role there.
const MANAGE_AND_DECIDE: [Permission; 2] = [Permission::ManageRoles, Permission::DecideRoles];

/// Why a change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It would leave nobody who can manage roles and decide who has which role for the whole
    /// organization.
    WouldLockOut,
    /// It adds or gives more than the person holds at that place.
    TooMuch,
    /// A group has a *No access* in a project the person may not decide in, so they may not lift it
    /// by taking people out of the group or deleting it.
    CannotLift,
    /// A role that is in use cannot be deleted without saying which role takes its place.
    InUse,
}

/// A person or a group that holds a role for the whole organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// A person, by their own row.
    Person(UserId),
    /// A group; its members hold the role through it.
    Group(GroupId),
}

/// The rows for the whole organization that give a role, with the roles and the groups'
/// members: all that the last-administrator rule needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrganizationState {
    /// The roles.
    pub roles: Vec<RoleData>,
    /// The rows for the whole organization that give a role (not *No access*).
    pub rows: Vec<(Holder, RoleId)>,
    /// Who is in which group.
    pub members: Vec<(GroupId, UserId)>,
}

/// A stored row of *Who has which role* that is for neither a person nor a group: the data is
/// broken, and no rule may guess what it meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowForNobody;

impl fmt::Display for RowForNobody {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a row for nobody")
    }
}

impl std::error::Error for RowForNobody {}

/// The one step from a stored row to who it is for: a person by their own row, else a group, and
/// a row for neither is refused.
impl TryFrom<&Assignment> for Holder {
    type Error = RowForNobody;

    fn try_from(row: &Assignment) -> Result<Self, Self::Error> {
        match (row.person, row.group) {
            (Some(person), _) => Ok(Self::Person(person)),
            (None, Some(group)) => Ok(Self::Group(group)),
            (None, None) => Err(RowForNobody),
        }
    }
}

impl OrganizationState {
    /// The state of an organization as the policy has it: the rows on the whole organization that
    /// give a role, the roles those name, and the members of the groups that hold one. The one
    /// definition, whether the policy came from the store or from a test double. Every row of the
    /// policy is checked first, so a row for nobody is an error wherever it is.
    ///
    /// # Errors
    /// [`RowForNobody`] when a row is for neither a person nor a group.
    pub fn of(policy: &Policy) -> Result<Self, RowForNobody> {
        let holders = policy
            .assignments
            .iter()
            .map(|row| Holder::try_from(row).map(|holder| (row, holder)))
            .collect::<Result<Vec<_>, _>>()?;
        let rows: Vec<(Holder, RoleId)> = holders
            .into_iter()
            .filter(|(row, _)| row.project.is_none())
            .filter_map(|(row, holder)| Some((holder, row.role?)))
            .collect();
        let groups: BTreeSet<GroupId> = rows
            .iter()
            .filter_map(|(holder, _)| match holder {
                Holder::Group(group) => Some(*group),
                Holder::Person(_) => None,
            })
            .collect();
        Ok(Self {
            roles: policy
                .roles
                .iter()
                .filter(|role| rows.iter().any(|(_, named)| *named == role.id))
                .cloned()
                .collect(),
            members: policy
                .members
                .iter()
                .filter(|member| groups.contains(&member.group))
                .map(|member| (member.group, member.person))
                .collect(),
            rows,
        })
    }

    /// The state without the rows and memberships of `people`: the people who are switched off
    /// or removed hold nothing that counts, so the last-administrator rule never counts on them
    /// (ADR-0044, decision 5).
    #[must_use]
    pub fn without(mut self, people: &BTreeSet<UserId>) -> Self {
        self.rows.retain(|(holder, _)| match holder {
            Holder::Person(person) => !people.contains(person),
            Holder::Group(_) => true,
        });
        self.members.retain(|(_, person)| !people.contains(person));
        self
    }
}

/// The people who hold both *Manage roles* and *Decide who has which role* for the whole
/// organization, through their own row or a group.
#[must_use]
pub fn role_managers(state: &OrganizationState) -> BTreeSet<UserId> {
    people_holding(state, &MANAGE_AND_DECIDE)
}

/// The people who hold every one of `permissions` for the whole organization, through their own
/// row or a group: the administrators a notice of the whole server goes to are those who hold
/// *Change organization settings*.
#[must_use]
pub fn people_holding(state: &OrganizationState, permissions: &[Permission]) -> BTreeSet<UserId> {
    let roles: BTreeMap<RoleId, &RoleData> =
        state.roles.iter().map(|role| (role.id, role)).collect();
    let mut held: BTreeMap<UserId, BTreeSet<Permission>> = BTreeMap::new();
    for (holder, role) in &state.rows {
        let Some(role) = roles.get(role) else {
            continue;
        };
        match holder {
            Holder::Person(person) => {
                held.entry(*person)
                    .or_default()
                    .extend(role.permissions.iter().copied());
            }
            Holder::Group(group) => {
                for (member_of, person) in &state.members {
                    if member_of == group {
                        held.entry(*person)
                            .or_default()
                            .extend(role.permissions.iter().copied());
                    }
                }
            }
        }
    }
    held.into_iter()
        .filter(|(_, held)| {
            permissions
                .iter()
                .all(|permission| held.contains(permission))
        })
        .map(|(person, _)| person)
        .collect()
}

/// Whether somebody can still manage roles for the whole organization.
#[must_use]
pub fn anybody_manages_roles(state: &OrganizationState) -> bool {
    !role_managers(state).is_empty()
}

/// A change may not leave nobody who manages roles when somebody did before. A state that had
/// nobody already (a fresh installation, where setup is open) is no reason to refuse.
///
/// # Errors
/// [`Refusal::WouldLockOut`] when the change takes the last way to manage roles away.
pub fn ensure_a_manager_remains(
    before: &OrganizationState,
    after: &OrganizationState,
) -> Result<(), Refusal> {
    if anybody_manages_roles(before) && !anybody_manages_roles(after) {
        Err(Refusal::WouldLockOut)
    } else {
        Ok(())
    }
}

/// The permissions of `wanted` that count at the place of the evaluation: a role given on a
/// project holds organization permissions that count nowhere there, so they are left out.
fn counting_here(
    wanted: &BTreeSet<Permission>,
    place: Place,
) -> impl Iterator<Item = Permission> + '_ {
    wanted.iter().copied().filter(move |permission| {
        place == Place::Organization || permission.counts() == Counts::Project
    })
}

/// A person may add permissions to a role, give a role, or reset one to its starting permissions,
/// only when they hold all of them at that place themselves. `held` is the evaluation of the person
/// at the place; `wanted` the permissions to be added or the permissions of the role.
///
/// The one exception, decided here and nowhere else (ADR-0025, amendment M6): a person who holds
/// both *Manage roles* and *Decide who has which role* for the whole organization (the pair of the
/// last-administrator rule) needs not hold the permissions of working hours
/// ([`OF_WORKING_HOURS`]). Nobody holds them at the start, so without it nobody could give *HR*,
/// nor put them back on a role after *HR* was deleted or stripped; it adds no power, because the
/// pair can give *HR* anyway.
///
/// # Errors
/// [`Refusal::TooMuch`] when one of them is missing from the person.
pub fn ensure_no_escalation(
    held: &Evaluation,
    wanted: &BTreeSet<Permission>,
) -> Result<(), Refusal> {
    let decides_every_role = held.place() == Place::Organization
        && MANAGE_AND_DECIDE
            .iter()
            .all(|permission| held.allows(*permission));
    let excepted =
        |permission: &Permission| decides_every_role && OF_WORKING_HOURS.contains(permission);
    if counting_here(wanted, held.place())
        .filter(|permission| !excepted(permission))
        .all(|permission| held.allows(permission))
    {
        Ok(())
    } else {
        Err(Refusal::TooMuch)
    }
}
