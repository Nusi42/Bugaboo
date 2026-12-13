//! The length of a keep period, and the two ways it is used: the moment before which a record is
//! past it, and the dates a record is kept through.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Timestamp};

use crate::time::HOURS_PER_DAY;

/// Days in a year when two periods are compared (see [`Length::in_days`]).
const DAYS_PER_YEAR_FOR_COMPARING: i64 = 365;

words! {
    /// What a keep period counts in.
    pub enum LengthUnit {
        /// Hours of 60 minutes.
        Hours => "hours",
        /// Days of 24 hours.
        Days => "days",
        /// Calendar years.
        Years => "years",
    }
    messages name = "keep-length."
}

/// How long a kind of data is kept: a count and what it counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Length {
    /// How many.
    pub count: i64,
    /// Of what.
    pub unit: LengthUnit,
}

impl Length {
    /// A number of hours.
    #[must_use]
    pub const fn hours(count: i64) -> Self {
        Self {
            count,
            unit: LengthUnit::Hours,
        }
    }

    /// A number of days.
    #[must_use]
    pub const fn days(count: i64) -> Self {
        Self {
            count,
            unit: LengthUnit::Days,
        }
    }

    /// A number of years.
    #[must_use]
    pub const fn years(count: i64) -> Self {
        Self {
            count,
            unit: LengthUnit::Years,
        }
    }

    /// The period in whole days, for comparing two periods: hours are rounded up and a year counts 365 days, so the answer
    /// is only for comparing, not for dates (use [`Self::before`] for those). Saturates instead of overflowing.
    #[must_use]
    pub fn in_days(self) -> i64 {
        let hours_per_day = i64::from(HOURS_PER_DAY);
        match self.unit {
            LengthUnit::Hours => {
                self.count.div_euclid(hours_per_day)
                    + i64::from(self.count.rem_euclid(hours_per_day) != 0)
            }
            LengthUnit::Days => self.count,
            LengthUnit::Years => self.count.saturating_mul(DAYS_PER_YEAR_FOR_COMPARING),
        }
    }

    /// The moment before which a record is past the period, at `now`. Hours and days are counted
    /// as lengths of time (a day is 24 hours, `crate::time::days`); years on the calendar of
    /// `zone`, so a year is a year in a leap year too. `None` only at the start of time.
    #[must_use]
    pub fn before(self, now: Timestamp, zone: &TimeZone) -> Option<Timestamp> {
        match self.unit {
            LengthUnit::Hours => now.checked_sub(SignedDuration::from_hours(self.count)).ok(),
            LengthUnit::Days => now.checked_sub(crate::time::days(self.count)).ok(),
            LengthUnit::Years => now
                .to_zoned(zone.clone())
                .checked_sub(Span::new().try_years(self.count).ok()?)
                .ok()
                .map(|zoned| zoned.timestamp()),
        }
    }

    /// The period on the calendar and one day more, for a record that has a date (see
    /// `KeepRule::kept_from`): hours are rounded up to whole days, so a record is never deleted
    /// early.
    fn on_the_calendar(self) -> Option<Span> {
        match self.unit {
            LengthUnit::Hours | LengthUnit::Days => {
                Span::new().try_days(self.in_days().checked_add(1)?).ok()
            }
            LengthUnit::Years => Span::new().try_years(self.count).ok()?.try_days(1).ok(),
        }
    }

    /// The first date that is still inside the period on `today`: an earlier date is past it.
    #[must_use]
    pub fn first_kept(self, today: Date) -> Option<Date> {
        today.checked_sub(self.on_the_calendar()?).ok()
    }

    /// The last day a record dated `date` is kept: on the day after it, [`Self::first_kept`] is
    /// later than `date`.
    #[must_use]
    pub fn last_kept(self, date: Date) -> Option<Date> {
        date.checked_add(self.on_the_calendar()?).ok()
    }
}

#[cfg(test)]
mod in_days_tests {
    use super::*;

    #[test]
    fn two_periods_are_compared_in_days_whatever_they_count_in() {
        assert_eq!(Length::days(30).in_days(), 30);
        assert_eq!(Length::hours(48).in_days(), 2);
        assert_eq!(Length::hours(49).in_days(), 3);
        assert_eq!(Length::years(2).in_days(), 730);
        assert_eq!(Length::years(i64::MAX).in_days(), i64::MAX);
    }

    #[test]
    fn hours_and_the_days_they_round_up_to_keep_a_record_to_the_same_date() {
        let today = Date::constant(2027, 3, 22);
        assert_eq!(
            Length::hours(72).first_kept(today),
            Length::days(3).first_kept(today)
        );
        assert_eq!(
            Length::hours(73).first_kept(today),
            Length::days(4).first_kept(today)
        );
        assert_eq!(
            Length::hours(1).last_kept(today),
            Length::days(1).last_kept(today)
        );
    }
}
