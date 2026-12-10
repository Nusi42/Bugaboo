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

    async fn note_opened(
        &self,
        person: UserId,
        kind: OpenedKind,
        target: EntityId,
        at: Timestamp,
    ) -> Result<(), FakeError> {
        let mut shared = self.lock();
        let state = &mut shared.state;
        state
            .opened
            .retain(|each| !(each.person == person && each.kind == kind && each.target == target));
        state.opened.push(Opened {
            person,
            kind,
            target,
            opened_at: at,
        });
        let mut mine: Vec<Opened> = state
            .opened
            .iter()
            .filter(|each| each.person == person)
            .cloned()
            .collect();
        mine.sort_by_key(|each| std::cmp::Reverse((each.opened_at, each.target)));
        for old in mine.into_iter().skip(RECENTLY_OPENED_MOST) {
            state.opened.retain(|each| {
                !(each.person == person && each.kind == old.kind && each.target == old.target)
            });
        }
        Ok(())
    }
}
