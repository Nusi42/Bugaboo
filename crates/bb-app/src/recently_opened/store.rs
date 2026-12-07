//! The port of *Recently opened*: what the use cases need from storage.

use std::future::Future;

use bb_core::id::{EntityId, UserId};
use bb_core::recently_opened::{Opened, OpenedKind};
use jiff::Timestamp;

use crate::ports::ChangeStore;
use crate::store_macros::{queries, writes};

/// What the use cases of *Recently opened* need from storage.
pub trait OpenedStore: ChangeStore + 'static {
    queries! {
        /// What a person opened last, the newest first.
        fn opened_by(person: UserId) -> Vec<Opened> = opened_by_in;
    }

    writes! {
        /// Takes the lock of one person's list, so that two opens at the same moment are judged one
        /// after the other; does nothing where writes cannot overlap.
        fn lock_opened_of(person: UserId) -> ();
        /// Records that the person opened the record at `at`: a record opened before moves to the
        /// front, and what falls beyond `RECENTLY_OPENED_MOST` is deleted, in the same change.
        fn put_opened(person: UserId, kind: OpenedKind, target: EntityId, at: Timestamp) -> ();
    }
}
