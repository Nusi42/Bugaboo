//! Issues, issue types and issue IDs (ISS-01, ISS-01a, ISS-02).
//!
//! The use cases are plain `async fn`s that take the context and an input (`types.rs`): *make an
//! issue* (`make.rs`), *change an issue* (`change.rs`), *delete into the trash and undo*
//! (`delete.rs`), *seeing issues* (`read.rs`) and the issue types (`issue_types.rs`). They depend
//! on storage only through the port [`IssueStore`] (`store.rs`) and on the policy engine for
//! every decision: what a person sees of an issue is `Evaluation::sees_issue`, what they change
//! is the mask of their roles.
//!
//! Three rules run through all of them:
//! - **An issue that a person may not see answers `resource.not-found`**, exactly like one that
//!   does not exist (or is in the trash).
//! - **No answer holds a count** of issues (PRIV-13): lists have a cursor and no total.
//! - **Every change is made on the version that was looked at**, and the readable ID of an issue
//!   is given out inside the change that makes it (`ids.rs`).

mod assigned_people;
mod change;
mod create;
mod dates;
mod delete;
mod description;
pub(crate) mod editing;
mod fields;
mod ids;
mod issue_types;
mod moving;
mod read;
mod releases;
pub(crate) use read::{ReadAhead, changeable_built_in};
pub(crate) use releases::{
    IssueReleases, known_release, release_change_seen, release_json, releases_seen_in,
};
mod store;
mod types;
mod views;
mod visible;
pub(crate) use fields::Given;
pub(crate) use views::{PagePlace, ReadOnRequest};
pub(crate) use visible::{Where, seen_by};

pub use assigned_people::{AssignablePeoplePage, AssignablePeopleQuery, assignable_people};
pub use change::{ChangeAnswer, ChangeOutcome, ChangedIssue, change_issue};
pub(crate) use create::NEEDED_TO_CREATE;
pub use create::create_issue;
pub use dates::{DatesMoved, DatesOf, MoveDates, MovedIssue, move_dates};
pub use delete::{delete_issue, restore_issue};
pub use description::save_description;
pub use issue_types::{
    CreateStartingIssueTypes, change_issue_type, create_issue_type, create_starting_issue_types,
    issue_types,
};
pub use moving::move_issue;
pub use read::{issue, issues};
pub use store::{InTrash, IssueFound, IssueStore, MovedStatus};
pub use types::*;

pub(crate) use fields::{ensure_may_change, member};
pub(crate) use ids::{ModeChange, Renewal, plan_renewals_in, renew_or_queue_in};
