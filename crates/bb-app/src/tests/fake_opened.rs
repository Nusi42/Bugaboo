//! The part of the in-memory store that holds what each person opened last (CFG-03).

use bb_core::id::{EntityId, UserId};
use bb_core::recently_opened::{Opened, OpenedKind, RECENTLY_OPENED_MOST};
use jiff::Timestamp;

use super::fake::{FakeError, FakeStore, Tx};
use crate::recently_opened::OpenedStore;

impl OpenedStore for FakeStore {
    async fn opened_by_in(tx: &mut Tx, person: UserId) -> Result<Vec<Opened>, FakeError> {
        let mut found: Vec<Opened> = tx
            .state
            .opened
            .iter()
            .filter(|each| each.person == person)
            .cloned()
            .collect();
        found.sort_by_key(|each| std::cmp::Reverse((each.opened_at, each.target)));
        Ok(found)
    }

    async fn lock_opened_of(_tx: &mut Tx, _person: UserId) -> Result<(), FakeError> {
        Ok(())
    }

    async fn put_opened(
        tx: &mut Tx,
        person: UserId,
        kind: OpenedKind,
        target: EntityId,
        at: Timestamp,
    ) -> Result<(), FakeError> {
        tx.state
            .opened
            .retain(|each| !(each.person == person && each.kind == kind && each.target == target));
        tx.state.opened.push(Opened {
            person,
            kind,
            target,
            opened_at: at,
        });
        let mut mine = Self::opened_by_in(tx, person).await?;
        mine.drain(..RECENTLY_OPENED_MOST.min(mine.len()));
        for old in mine {
            tx.state.opened.retain(|each| {
                !(each.person == person && each.kind == old.kind && each.target == old.target)
            });
        }
        Ok(())
    }
}
