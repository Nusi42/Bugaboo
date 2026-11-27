//! The working-hours part of the in-memory store, and the time entries a test books, which the
//! fake of the port of time spent reads (ADR-0035, decision 4).

use bb_core::DomainEvent;
use bb_core::event::{EntityKind, RecordKind};
use bb_core::id::{EntityId, IssueId, TimeEntryId, UserId, WorkDayId};
use bb_core::technical::TechnicalName;
use bb_core::time::Minutes;
use bb_core::time::entry::TimeEntry;
use bb_core::working_time::Warning;
use bb_core::working_time::record::StoredDay;
use jiff::Timestamp;
use jiff::civil::Date;

use super::fake::{FakeError, FakeStore, Tx};
use bb_core::keeping::KeepKind;

use crate::keeping::{OldCount, OldRecordStore};
use crate::working_hours::WorkingHoursStore;

/// The days of a person in a state, by date.
fn days_of(days: &[StoredDay], person: UserId) -> impl Iterator<Item = &StoredDay> {
    days.iter().filter(move |day| day.day.person == person)
}

/// How many records each person has, of the ones `old` holds for, by person.
fn counted<T>(rows: &[T], whose: impl Fn(&T) -> UserId, old: impl Fn(&T) -> bool) -> Vec<OldCount> {
    let mut found: Vec<OldCount> = Vec::new();
    for row in rows.iter().filter(|row| old(row)) {
        let person = whose(row);
        match found.iter_mut().find(|known| known.person == person) {
            Some(known) => known.count += 1,
            None => found.push(OldCount { person, count: 1 }),
        }
    }
    found.sort_by_key(|known| known.person);
    found
}

/// Whether a day is older than `before` and of `person`, or of anybody.
fn old_day(day: &StoredDay, before: Date, person: Option<UserId>) -> bool {
    day.day.date < before && person.is_none_or(|one| day.day.person == one)
}

/// Whether a time entry is older than `before` and of `person`, or of anybody.
fn old_entry(entry: &TimeEntry, before: Date, person: Option<UserId>) -> bool {
    entry.date < before && person.is_none_or(|one| entry.person == one)
}

impl OldRecordStore for FakeStore {
    async fn old_records(&self, kind: KeepKind, before: Date) -> Result<Vec<OldCount>, FakeError> {
        Ok(self.read(|state| match kind {
            KeepKind::WorkDays => counted(
                &state.work_days,
                |day| day.day.person,
                |day| old_day(day, before, None),
            ),
            KeepKind::TimeEntries => counted(
                &state.time_entries,
                |entry| entry.person,
                |entry| old_entry(entry, before, None),
            ),
            _ => Vec::new(),
        }))
    }

    async fn count_past(&self, kind: KeepKind, before: Timestamp) -> Result<u64, FakeError> {
        // The fake keeps the notifications only of the kinds Bugaboo deletes by itself.
        let count = self.read(|state| match kind {
            KeepKind::Notifications => state
                .notifications
                .iter()
                .filter(|row| row.at < before)
                .count(),
            _ => 0,
        });
        Ok(u64::try_from(count).unwrap_or(u64::MAX))
    }

    async fn purge_trashed_records(&self, before: Timestamp, limit: u64) -> Result<u64, FakeError> {
        let mut shared = self.lock();
        let state = &mut shared.state;
        let past = |deleted: Option<Timestamp>| deleted.is_some_and(|at| at < before);
        let mut left = usize::try_from(limit).unwrap_or(usize::MAX);
        let mut take = |past: bool| {
            let goes = past && left > 0;
            if goes {
                left -= 1;
            }
            goes
        };
        let searches: Vec<_> = state
            .saved_searches
            .iter()
            .filter(|search| take(past(search.deleted_at)))
            .map(|search| search.id)
            .collect();
        state
            .saved_searches
            .retain(|search| !searches.contains(&search.id));
        state
            .search_mails
            .retain(|mail| !searches.contains(&mail.search));
        let dashboards: Vec<_> = state
            .dashboards
            .records
            .iter()
            .filter(|dashboard| take(past(dashboard.deleted_at)))
            .map(|dashboard| dashboard.id)
            .collect();
        let all = &mut state.dashboards;
        all.records
            .retain(|dashboard| !dashboards.contains(&dashboard.id));
        all.boxes
            .retain(|each| !dashboards.contains(&each.dashboard));
        all.shares
            .retain(|share| !dashboards.contains(&share.dashboard));
        let named: Vec<_> = state
            .found_in
            .iter()
            .map(|row| row.release)
            .chain(
                state
                    .issues
                    .iter()
                    .filter_map(|issue| issue.planned_for_release),
            )
            .collect();
        let releases: Vec<_> = state
            .releases
            .iter()
            .filter(|release| take(past(release.deleted_at) && !named.contains(&release.id)))
            .map(|release| release.id)
            .collect();
        state
            .releases
            .retain(|release| !releases.contains(&release.id));
        Ok(u64::try_from(searches.len() + dashboards.len() + releases.len()).unwrap_or(u64::MAX))
    }

    async fn delete_old_records(
        tx: &mut Tx,
        kind: KeepKind,
        before: Date,
        person: Option<UserId>,
        limit: u64,
    ) -> Result<Vec<OldCount>, FakeError> {
        let state = &mut tx.state;
        let step = usize::try_from(limit).unwrap_or(usize::MAX);
        // The records of the step, at most `limit`, each with its person; the count is theirs.
        let chosen: Vec<(EntityId, UserId)> = match kind {
            KeepKind::WorkDays => state
                .work_days
                .iter()
                .filter(|day| old_day(day, before, person))
                .map(|day| (day.day.id.into(), day.day.person))
                .take(step)
                .collect(),
            KeepKind::TimeEntries => state
                .time_entries
                .iter()
                .filter(|entry| old_entry(entry, before, person))
                .map(|entry| (entry.id.into(), entry.person))
                .take(step)
                .collect(),
            _ => Vec::new(),
        };
        let found = counted(&chosen, |row| row.1, |_| true);
        let doomed: Vec<EntityId> = chosen.iter().map(|row| row.0).collect();
        state
            .work_days
            .retain(|day| !doomed.contains(&day.day.id.into()));
        state
            .time_entries
            .retain(|entry| !doomed.contains(&entry.id.into()));
        state
            .notifications
            .retain(|row| row.record.is_none_or(|record| !doomed.contains(&record)));
        Ok(found)
    }
}

/// Whether an event is about one of these days.
fn about(event: &DomainEvent, days: &[EntityId]) -> bool {
    event.entity.kind == EntityKind::from(RecordKind::WorkDay) && days.contains(&event.entity.id)
}

impl WorkingHoursStore for FakeStore {
    async fn work_day_in(
        tx: &mut Tx,
        person: UserId,
        date: Date,
    ) -> Result<Option<StoredDay>, FakeError> {
        Ok(days_of(&tx.state.work_days, person)
            .find(|day| day.day.date == date)
            .cloned())
    }

    async fn work_day_before_in(
        tx: &mut Tx,
        person: UserId,
        date: Date,
    ) -> Result<Option<StoredDay>, FakeError> {
        Ok(days_of(&tx.state.work_days, person)
            .filter(|day| day.day.date < date)
            .max_by_key(|day| day.day.date)
            .cloned())
    }

    async fn work_day_after_in(
        tx: &mut Tx,
        person: UserId,
        date: Date,
    ) -> Result<Option<StoredDay>, FakeError> {
        Ok(days_of(&tx.state.work_days, person)
            .filter(|day| day.day.date > date)
            .min_by_key(|day| day.day.date)
            .cloned())
    }

    async fn open_work_day_in(tx: &mut Tx, person: UserId) -> Result<Option<StoredDay>, FakeError> {
        Ok(days_of(&tx.state.work_days, person)
            .filter(|day| day.times.periods.iter().any(|period| period.end.is_none()))
            .max_by_key(|day| day.day.date)
            .cloned())
    }

    async fn last_work_day_change_in(
        tx: &mut Tx,
        person: UserId,
    ) -> Result<Option<Timestamp>, FakeError> {
        Ok(days_of(&tx.state.work_days, person)
            .map(|day| day.day.updated_at)
            .max())
    }

    async fn work_days(
        &self,
        person: UserId,
        first: Date,
        last: Date,
    ) -> Result<Vec<StoredDay>, FakeError> {
        Ok(self.read(|state| {
            let mut found: Vec<StoredDay> = days_of(&state.work_days, person)
                .filter(|day| first <= day.day.date && day.day.date <= last)
                .cloned()
                .collect();
            found.sort_by_key(|day| day.day.date);
            found
        }))
    }

    async fn work_day_by_id(&self, id: WorkDayId) -> Result<Option<StoredDay>, FakeError> {
        Ok(self.read(|state| state.work_days.iter().find(|day| day.day.id == id).cloned()))
    }

    async fn work_days_with_reasons(
        &self,
        ids: Vec<WorkDayId>,
    ) -> Result<Vec<WorkDayId>, FakeError> {
        let state = self.lock();
        Ok(ids
            .into_iter()
            .filter(|id| {
                state
                    .events
                    .iter()
                    .any(|event| about(event, &[(*id).into()]) && event.reason.is_some())
            })
            .collect())
    }

    async fn work_day_events(
        &self,
        id: WorkDayId,
        limit: u64,
    ) -> Result<Vec<DomainEvent>, FakeError> {
        let all: Vec<DomainEvent> = self
            .lock()
            .events
            .iter()
            .filter(|event| about(event, &[id.into()]))
            .cloned()
            .collect();
        let keep = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(all[all.len().saturating_sub(keep)..].to_vec())
    }

    async fn lock_work_days_of(_tx: &mut Tx, _person: UserId) -> Result<(), FakeError> {
        Ok(())
    }

    async fn insert_work_day(tx: &mut Tx, day: &StoredDay) -> Result<(), FakeError> {
        let taken = tx
            .state
            .work_days
            .iter()
            .any(|known| known.day.person == day.day.person && known.day.date == day.day.date);
        if taken {
            return Err(FakeError::Duplicate);
        }
        tx.state.work_days.push(day.clone());
        Ok(())
    }

    async fn update_work_day(
        tx: &mut Tx,
        day: &StoredDay,
        version: i64,
    ) -> Result<bool, FakeError> {
        let Some(known) = tx
            .state
            .work_days
            .iter_mut()
            .find(|known| known.day.id == day.day.id && known.day.version == version)
        else {
            return Ok(false);
        };
        *known = day.clone();
        Ok(true)
    }

    async fn set_work_day_warnings(
        tx: &mut Tx,
        id: WorkDayId,
        warnings: &[Warning],
    ) -> Result<(), FakeError> {
        if let Some(known) = tx.state.work_days.iter_mut().find(|day| day.day.id == id) {
            known.day.warnings = warnings.to_vec();
        }
        Ok(())
    }
}

impl FakeStore {
    /// Books `minutes` for `person` on `date`: a time entry, which the fake of the port of time
    /// spent (`fake_time.rs`) reads like the store.
    pub(crate) fn book(&self, person: UserId, date: Date, minutes: u32) {
        let mut shared = self.lock();
        // An ID of its own for each entry, also past 255 of them.
        let mut random = [7; 10];
        let number = u64::try_from(shared.state.time_entries.len()).unwrap_or(u64::MAX);
        random[2..].copy_from_slice(&number.to_be_bytes());
        let (Ok(id), Ok(issue)) = (
            TimeEntryId::from_parts(Timestamp::UNIX_EPOCH, random),
            IssueId::from_parts(Timestamp::UNIX_EPOCH, [7; 10]),
        ) else {
            return;
        };
        shared.state.time_entries.push(TimeEntry {
            id,
            person,
            issue,
            date,
            minutes: Minutes::new(minutes),
            note: String::new(),
            billable: false,
            started_at: None,
            created_at: Timestamp::UNIX_EPOCH,
            version: bb_core::version::FIRST_VERSION,
        });
    }
}

/// The starting roles still to make, for the fake of the policy.
pub(super) fn due_roles(tx: &Tx) -> Vec<TechnicalName> {
    tx.state.starting_roles_due.clone()
}
