//! Which backups the schedule keeps (ADR-0046, decision 3): the newest backup of each of the
//! newest `keep-daily` days and of each of the newest `keep-weekly` weeks, counted in the time zone
//! of the organization (*Region › Time zone*, UTC when none is set) and a week as ISO 8601 counts
//! it. A backup made by hand counts among them like one of the schedule, and is also kept for
//! `keep-daily` days from its moment, so the next round of the same day does not delete it. The
//! backup a restore made of the present stays for the keep period of the security log and goes
//! after it (decision 4); of the backups made before an upgrade the newest `keep-before-upgrade`
//! stay (decision 5). A name the module [`super::name`] does not read never comes here, so it is
//! never deleted.

use jiff::civil::ISOWeekDate;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::name::{BackupName, Purpose};
use crate::time::days;

/// How many backups the schedule keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keep {
    /// How many days keep their newest backup, and for how many days each one made by hand is kept.
    pub daily: usize,
    /// How many weeks keep their newest backup.
    pub weekly: usize,
    /// How long a backup made before a restore is kept: the keep period of the security log.
    pub before_restore: SignedDuration,
    /// How many of the backups made before an upgrade are kept, the newest.
    pub before_upgrade: usize,
}

/// The backups among `backups` that the rotation deletes at `now`, in the order given, with the
/// days and weeks counted in `zone`.
#[must_use]
pub fn to_delete<'a>(
    backups: &'a [BackupName],
    keep: Keep,
    zone: &TimeZone,
    now: Timestamp,
) -> Vec<&'a BackupName> {
    let newest_first = |purposes: &[Purpose]| {
        let mut of: Vec<&BackupName> = backups
            .iter()
            .filter(|backup| purposes.contains(&backup.purpose))
            .collect();
        of.sort_by_key(|backup| core::cmp::Reverse(backup.moment));
        of
    };
    let of_days_and_weeks = newest_first(&[Purpose::Regular, Purpose::ByHand]);
    let upgrades = newest_first(&[Purpose::BeforeUpgrade]);
    let kept_upgrades = &upgrades[..keep.before_upgrade.min(upgrades.len())];
    let mut dates = Vec::new();
    let mut weeks = Vec::new();
    let mut kept: Vec<&BackupName> = Vec::new();
    for backup in of_days_and_weeks {
        let date = backup.moment.to_zoned(zone.clone()).date();
        let week = ISOWeekDate::from_date(date);
        let week = (week.year(), week.week());
        let mut keep_it = false;
        if !dates.contains(&date) && dates.len() < keep.daily {
            dates.push(date);
            keep_it = true;
        }
        if !weeks.contains(&week) && weeks.len() < keep.weekly {
            weeks.push(week);
            keep_it = true;
        }
        if keep_it {
            kept.push(backup);
        }
    }
    let by_hand = days(i64::try_from(keep.daily).unwrap_or(i64::MAX));
    let is_past = |backup: &BackupName, period: SignedDuration| {
        backup
            .moment
            .checked_add(period)
            .is_ok_and(|until| until < now)
    };
    let is_in = |kept: &[&BackupName], backup: &BackupName| {
        kept.iter().any(|kept| std::ptr::eq(*kept, backup))
    };
    backups
        .iter()
        .filter(|backup| match backup.purpose {
            Purpose::Regular => !is_in(&kept, backup),
            Purpose::ByHand => !is_in(&kept, backup) && is_past(backup, by_hand),
            Purpose::BeforeRestore => is_past(backup, keep.before_restore),
            Purpose::BeforeUpgrade => !is_in(kept_upgrades, backup),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    fn at(day: i64) -> Timestamp {
        // 2026-01-05 is a Monday; each backup is at three in the morning.
        Timestamp::from_second(1_767_571_200 + 3 * 3_600 + day * DAY).unwrap()
    }

    fn keep() -> Keep {
        Keep {
            daily: 7,
            weekly: 4,
            before_restore: SignedDuration::from_hours(24 * 365),
            before_upgrade: 3,
        }
    }

    #[test]
    fn the_rotation_keeps_the_newest_of_seven_days_and_four_weeks() {
        let backups: Vec<BackupName> = (0..40)
            .map(|day| BackupName::new(Purpose::Regular, at(day), "0.6.0"))
            .collect();
        let deleted = to_delete(&backups, keep(), &TimeZone::UTC, at(40));
        let kept: Vec<i64> = (0..40)
            .filter(|day| !deleted.iter().any(|gone| gone.moment == at(*day)))
            .collect();
        // Day 39 is a Friday: the seven newest days, and the newest backup (the Sunday) of each
        // of the two weeks before them.
        assert_eq!(kept, [20, 27, 33, 34, 35, 36, 37, 38, 39]);
    }

    /// A backup of `purpose`, made `minutes` after three in the morning of `day`.
    fn made(purpose: Purpose, day: i64, minutes: i64) -> BackupName {
        let moment = at(day)
            .checked_add(SignedDuration::from_mins(minutes))
            .unwrap();
        BackupName::new(purpose, moment, "0.7.0")
    }

    #[test]
    fn ops_07_a_backup_made_by_hand_outlives_the_daily_one_of_the_same_day() {
        // By hand at 02:50 before a change, the daily one at 03:00 after it.
        let backups = [made(Purpose::ByHand, 0, -10), made(Purpose::Regular, 0, 0)];
        let gone = |now| to_delete(&backups, keep(), &TimeZone::UTC, now);
        assert!(gone(at(0)).is_empty(), "the round of the same day");
        assert!(gone(at(6)).is_empty(), "inside the seven days");
        assert_eq!(gone(at(7)), [&backups[0]], "after the seven days");
        // A file with the name of before follows the rule of before.
        let older = [made(Purpose::Regular, 0, -10), made(Purpose::Regular, 0, 0)];
        assert_eq!(
            to_delete(&older, keep(), &TimeZone::UTC, at(0)),
            [&older[0]]
        );
    }

    #[test]
    fn ops_07_two_backups_made_by_hand_on_one_day_both_stay_their_days() {
        let backups = [
            made(Purpose::ByHand, 0, 60),
            made(Purpose::ByHand, 0, 120),
            made(Purpose::Regular, 1, 0),
        ];
        let gone = |now| to_delete(&backups, keep(), &TimeZone::UTC, now);
        assert!(gone(at(7)).is_empty());
        // Then the rule of the days and weeks keeps the newest of the day, as for every backup.
        assert_eq!(gone(at(8)), [&backups[0]]);
    }

    #[test]
    fn ops_07_by_hand_alone_the_newest_of_the_days_and_weeks_stay_whatever_their_age() {
        let of =
            |purpose| -> Vec<BackupName> { (0..40).map(|day| made(purpose, day, 0)).collect() };
        let kept_days = |backups: &[BackupName], now| -> Vec<i64> {
            let gone = to_delete(backups, keep(), &TimeZone::UTC, now);
            (0..40)
                .filter(|day| !gone.iter().any(|gone| gone.moment == at(*day)))
                .collect()
        };
        for now in [at(40), at(400)] {
            let by_hand = kept_days(&of(Purpose::ByHand), now);
            assert_eq!(by_hand, [20, 27, 33, 34, 35, 36, 37, 38, 39]);
            assert_eq!(by_hand, kept_days(&of(Purpose::Regular), now));
        }
    }

    /// Forty days with a daily backup, and on every second day one of `by_hand`: an hour after the
    /// daily one, or `early` minutes before it.
    fn days_with_one_by_hand(by_hand: Purpose, early: i64) -> Vec<BackupName> {
        (0..40)
            .flat_map(|day| {
                let minutes = if day % 4 == 0 { 60 } else { -early };
                let more = (day % 2 == 0).then(|| made(by_hand, day, minutes));
                core::iter::once(made(Purpose::Regular, day, 0)).chain(more)
            })
            .collect()
    }

    #[test]
    fn ops_07_a_backup_made_by_hand_changes_nothing_for_the_others() {
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        // The daily and weekly numbers, the zone, how early, the day of the round, and how many
        // backups made by hand stay besides those the rule of the days and weeks keeps.
        let cases = [
            (7, 4, TimeZone::UTC, 60, 40, 2),
            (7, 0, TimeZone::UTC, 60, 40, 2),
            (1, 4, TimeZone::UTC, 60, 40, 0),
            // 23:30 in UTC, past midnight in Berlin: the day of the daily one after it.
            (7, 4, berlin, 210, 40, 2),
            (7, 4, TimeZone::UTC, 210, 40, 0),
            // Rounds at a moment before the newest backups: a clock that was put back.
            (7, 4, TimeZone::UTC, 60, 38, 3),
            (1, 4, TimeZone::UTC, 60, 38, 1),
        ];
        for (daily, weekly, zone, early, day, more) in cases {
            let keep = Keep {
                daily,
                weekly,
                ..keep()
            };
            let gone = |purpose| -> Vec<Timestamp> {
                to_delete(&days_with_one_by_hand(purpose, early), keep, &zone, at(day))
                    .iter()
                    .map(|gone| gone.moment)
                    .collect()
            };
            let (before, now) = (gone(Purpose::Regular), gone(Purpose::ByHand));
            let case = format!("{daily} days, {weekly} weeks, {early} min early, day {day}");
            assert!(now.iter().all(|gone| before.contains(gone)), "{case}");
            assert_eq!(before.len() - now.len(), more, "{case}");
        }
    }

    #[test]
    fn ops_07_the_days_of_the_rotation_are_the_days_of_the_organization() {
        // 23:30 and 22:30 in UTC on one day; in Berlin the first is past midnight, the next day.
        let late = Timestamp::from_second(1_767_571_200 + 23 * 3_600 + 1_800).unwrap();
        let earlier = late.checked_sub(SignedDuration::from_hours(1)).unwrap();
        let backups = vec![
            BackupName::new(Purpose::Regular, late, "0.6.0"),
            BackupName::new(Purpose::Regular, earlier, "0.6.0"),
        ];
        let now = late.checked_add(SignedDuration::from_hours(2)).unwrap();
        assert_eq!(
            to_delete(&backups, keep(), &TimeZone::UTC, now),
            [&backups[1]],
            "one day in UTC"
        );
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        assert!(
            to_delete(&backups, keep(), &berlin, now).is_empty(),
            "two days in Berlin"
        );
    }

    #[test]
    fn a_second_backup_of_a_day_goes_and_a_backup_before_a_restore_stays_its_period() {
        let backups = vec![
            BackupName::new(Purpose::Regular, at(5), "0.6.0"),
            BackupName::new(
                Purpose::Regular,
                at(5).checked_sub(SignedDuration::from_hours(1)).unwrap(),
                "0.6.0",
            ),
            BackupName::new(Purpose::BeforeRestore, at(0), "0.6.0"),
        ];
        let deleted = to_delete(&backups, keep(), &TimeZone::UTC, at(6));
        assert_eq!(deleted, [&backups[1]]);
        let a_year_later = at(366);
        let deleted = to_delete(&backups, keep(), &TimeZone::UTC, a_year_later);
        assert_eq!(deleted, [&backups[1], &backups[2]]);
    }

    #[test]
    fn ops_06_the_newest_three_backups_before_an_upgrade_are_kept() {
        let backups: Vec<BackupName> = (0..5)
            .map(|day| BackupName::new(Purpose::BeforeUpgrade, at(day), "0.6.0"))
            .chain([BackupName::new(Purpose::Regular, at(4), "0.6.0")])
            .collect();
        let deleted = to_delete(&backups, keep(), &TimeZone::UTC, at(5));
        assert_eq!(deleted, [&backups[0], &backups[1]], "the two oldest go");
        let none = Keep {
            before_upgrade: 0,
            ..keep()
        };
        assert_eq!(
            to_delete(&backups, none, &TimeZone::UTC, at(5)).len(),
            5,
            "the regular backup stays by its own rule"
        );
    }
}
