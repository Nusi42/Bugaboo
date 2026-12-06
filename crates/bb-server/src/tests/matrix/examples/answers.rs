//! The answers some rows of the table of examples are let in with by a decision written down, and
//! the actors each decision covers (M10-F206): every other actor must get a real answer.

use bb_app::access::{Permission, StartingRole};

use super::super::actors::Actor;
use super::Quirk;

/// The code of a request the server could not take as it was sent, for the rows that may answer it.
pub(in crate::sign_in_tests::matrix) const INVALID_REQUEST: &str =
    bb_core::ErrorCode::InvalidRequest.code();

/// The people who may read *Priority* nowhere: who sees no project, *HR*, the person with no field
/// levels (a route that needs only to be signed in runs as the person with no permission), and an
/// agent without work, which reads no issue and so no field.
const READ_NO_PRIORITY: [Actor; 4] = [
    Actor::NoRole,
    Actor::Role(StartingRole::Hr),
    Actor::Exactly(None),
    Actor::AgentWithoutWork,
];

/// The people who may read *Estimate* nowhere: those of [`READ_NO_PRIORITY`] and a Guest.
const READ_NO_ESTIMATE: [Actor; 5] = [
    Actor::NoRole,
    Actor::Role(StartingRole::Hr),
    Actor::Role(StartingRole::Guest),
    Actor::Exactly(None),
    Actor::AgentWithoutWork,
];

/// The people with a role that sets no levels of people, who are not told *Too much at once*: the
/// person who holds only *Change issues*.
const SEE_NO_PEOPLE: [Actor; 1] = [Actor::Exactly(Some(Permission::ChangeIssues))];

/// A field the reader may read nowhere is refused as `request.invalid`, as an unknown field is
/// (architecture §7, *Totals*): grouping by *Priority* for who may read it nowhere.
pub(super) const GROUPED_BY_PRIORITY: [Quirk; 2] = [
    Quirk::KeysActAsThePerson,
    Quirk::AlsoAnswersFor(INVALID_REQUEST, &READ_NO_PRIORITY),
];

/// The same for summing *Estimate*, which a Guest may not read either.
pub(super) const SUMMED_BY_ESTIMATE: [Quirk; 2] = [
    Quirk::KeysActAsThePerson,
    Quirk::AlsoAnswersFor(INVALID_REQUEST, &READ_NO_ESTIMATE),
];

/// A warning that is not told to the reader (*Too much at once* names the person on the bar, whom a
/// role without levels of people does not see) is answered like a kind the issue does not have,
/// `request.invalid` (ADR-0030, amendment M8).
pub(super) const A_WARNING_ACCEPTED: [Quirk; 2] = [
    Quirk::AnIssueOfTheTarget,
    Quirk::AlsoAnswersFor(INVALID_REQUEST, &SEE_NO_PEOPLE),
];
