//! The port of *Recently opened*: what the use cases need from storage.

use std::future::Future;

use bb_core::id::{EntityId, UserId};
use bb_core::recently_opened::{Opened, OpenedKind};
use jiff::Timestamp;

use crate::ports::ChangeStore;
use crate::store_macros::{queries, reads};

/// What the use cases of *Recently opened* need from storage.
pub trait OpenedStore: ChangeStore + 'static {
    queries! {
        /// What a person opened last, the newest first.
        fn opened_by(person: UserId) -> Vec<Opened> = opened_by_in;
    }

    reads! {
        /// Notes that the person opened the record at `at`, in one step under the lock of the person's lists: a
        /// record opened before moves to the front, and what falls beyond `RECENTLY_OPENED_MOST` is deleted. It
        /// writes no event: the list is the person's own, not a change of a record.
        fn note_opened(person: UserId, kind: OpenedKind, target: EntityId, at: Timestamp) -> ();
    }
}
