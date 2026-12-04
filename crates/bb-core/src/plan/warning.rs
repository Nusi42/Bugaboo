//! The plan warnings (PLAN-13, ADR-0030, decision 5 and amendment M8, ADR-0043, decisions 5 and 7),
//! one enum.
//! A warning names issues by their IDs and no person at all: the use case shows them as the reader
//! may know them (with the person and the cause of a late goal), and leaves a warning out when the
//! reader may not see an issue in it. Warnings
//! never move anything: every way out is a person's choice.

use std::collections::{BTreeMap, HashMap};
use std::hash::BuildHasher;

use jiff::civil::Date;
use serde::Serialize;

use super::Days;
use super::bar::{Bar, Shortfall, WorkedOut};
use crate::id::{IssueId, ReleaseId};
use crate::message::MessageKey;
use crate::relation::Dependency;
use crate::work_times::DayMinutes;

words! {
    /// The kind of a plan warning. Its message is the sentence of the warning, filled in with what
    /// the warning holds (UX §4.7, *The list of plan warnings*).
    pub enum WarningKind {
        /// The person on the bar is away on days of the bar.
        Away => "away",
        /// The days from the start date to the due date do not hold the effort.
        NotEnoughDays => "not-enough-days",
        /// The issue starts before an issue it waits for ends, or a sub-issue ends after its due
        /// date.
        Delay => "delay",
        /// The person on the bar has more planned on a day in the project than their share there.
        TooMuchAtOnce => "too-much-at-once",
        /// The bar has days without work on its weekdays: away days, public holidays and days off
        /// alike. The one warning about days without work for a reader who does not see the person
        /// on the bar, so it never tells which they are (ADR-0030, amendment M8).
        DaysWithoutWork => "days-without-work",
        /// The issue waits, over its dependencies, for itself: a loop stored before loops were
        /// refused, so none of the issues on it can start (ADR-0043, amendment of 2026-11-24).
        Loop => "loop",
        /// The issue is due before the issues it waits for can end (ADR-0043, amendment of
        /// 2026-11-24).
        CannotFit => "cannot-fit",
    }
    messages sentence = "plan-warning.";
}

words! {
    /// What a plan warning comes from, inside its kind (ADR-0043, amendment M11): a *Delay* comes
    /// after an issue it waits for, after a sub-issue of a goal or after the *Release date* of its
    /// release; every other kind has one cause. *Keep and accept* is kept for each cause, so
    /// accepting one fades only that one.
    pub enum WarningCause {
        /// The one cause of a kind that has only one.
        Only => "only",
        /// A *Delay* after an issue it waits for.
        Dependency => "dependency",
        /// A *Delay* of a goal after one of its sub-issues.
        SubIssue => "sub-issue",
        /// A *Delay* after the *Release date* of its release.
        Release => "release",
    }
}

words! {
    /// A way out of a plan warning: each is a person's choice, and nothing moves until it is made
    /// (ADR-0030, decision 5).
    pub enum WayOut {
        /// Move the issue, and the issues that wait for it, to start after the days that are in the
        /// way; a preview names every issue and its new dates first.
        MoveItAfter => "move-it-after",
        /// Give the bar the days it needs: the due date it needs is answered, and it changes only
        /// when the person confirms it.
        MakeItLonger => "make-it-longer",
        /// The usual change of *Assigned to*, with nobody suggested (COMP-10).
        GiveToSomeoneElse => "give-to-someone-else",
        /// Leave the plan as it is: the warning stays, faded, until the dates of its issue change.
        KeepAndAccept => "keep-and-accept",
        /// Open the relation on the issue page, to take it away: the way out of a loop.
        OpenTheRelation => "open-the-relation",
    }
    messages label = "plan-way-out.";
}

words_in_api!(
    WayOut,
    "A way out of a plan warning: move the issue after what is in the way, make it longer, give it to someone else, keep the plan and accept the warning, or open the relation of a loop."
);

words_in_api!(
    WarningCause,
    "What a plan warning comes from inside its kind: a delay after an issue it waits for, after a sub-issue or after the release date of its release; every other kind has only one cause."
);

words_in_api!(
    WarningKind,
    "The kind of a plan warning: the person on the bar is away, not enough days before the due date, a delay along a dependency or after a sub-issue, too much at once for the person, days without work on the weekdays of the bar, a loop of dependencies, or a due date before what the issue waits for can end."
);

/// The sentence of *Delay* of a goal after one of its sub-issues (ADR-0043, decision 7).
pub const DELAY_OF_GOAL: MessageKey = crate::derived_key!("plan-warning.", "delay-goal");

/// The sentence of *Delay* of a goal whose sub-issue an away time of its person on the bar moves
/// past the due date ([`away_in`]), for a reader who may know that person's away times (UX §4.7,
/// ADR-0030 amendment M8).
pub const DELAY_OF_GOAL_AWAY: MessageKey = crate::derived_key!("plan-warning.", "delay-goal-away");

/// The same sentence for away days that are whole weeks (*"Lea's away week moves …"*).
pub const DELAY_OF_GOAL_AWAY_WEEKS: MessageKey =
    crate::derived_key!("plan-warning.", "delay-goal-away-weeks");

/// The sentence of *Cannot fit* of an issue due on the very day what it waits for ends: no day is
/// left for it (ADR-0043, amendment M11).
pub const CANNOT_FIT_ON_THE_DUE_DAY: MessageKey =
    crate::derived_key!("plan-warning.", "cannot-fit-on-the-due-day");

/// The sentence of *Delay* of an issue that ends after the *Release date* of its release (ADR-0043,
/// amendment of 2026-11-24).
pub const DELAY_OF_RELEASE: MessageKey = crate::derived_key!("plan-warning.", "delay-release");

/// Why an issue has the warning *Delay*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "cause", rename_all = "kebab-case")]
pub enum Delay {
    /// It waits for `first`, which ends `days` days after the day it starts (0: on that day;
    /// ADR-0043, decision 5).
    Dependency {
        /// The issue that must finish first.
        first: IssueId,
        /// How many days after its start `first` ends.
        days: u32,
        /// The last day of `first`: *Move it after* starts the issue on the day after it.
        after: Date,
    },
    /// Its sub-issue `sub_issue` ends `days` days after its due date (ADR-0043, decision 7).
    SubIssue {
        /// The sub-issue.
        sub_issue: IssueId,
        /// How many days after the due date it ends.
        days: u32,
        /// The last day of the sub-issue: the due date *Make it longer* answers.
        due_needed: Date,
    },
    /// It is planned for `release` and ends `days` days after its *Release date* (ADR-0043,
    /// amendment of 2026-11-24).
    Release {
        /// The release.
        release: ReleaseId,
        /// How many days after the release date it ends.
        days: u32,
        /// The last day of the issue: the release date *Make it longer* answers.
        due_needed: Date,
    },
}

/// A plan warning of one issue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Warning {
    /// The person on the bar is away on these days of a bar whose dates people set.
    Away {
        /// From the first to the last away day inside the bar.
        days: Days,
        /// The due date that gives back the work days the away days take (*Make it longer*); none
        /// when the known days do not reach it.
        due_needed: Option<Date>,
    },
    /// The days do not hold the effort.
    NotEnoughDays(Shortfall),
    /// A delay.
    Delay(Delay),
    /// More is planned for the person on the bar than they can work in the project.
    TooMuchAtOnce {
        /// From the first to the last day of the bar that holds too much.
        days: Days,
        /// The day with the most too much.
        worst: Date,
        /// The minutes planned for the person on that day in the project.
        planned: u32,
        /// The minutes the person can work on that day in the project.
        can: u32,
        /// The last day of the person's other work on those days: *Move it after* starts the
        /// issue on the day after it.
        after: Date,
    },
    /// The bar has days without work on its weekdays: away, a public holiday or a day off, which the
    /// warning does not tell apart.
    DaysWithoutWork {
        /// The days of the bar.
        days: Days,
    },
    /// The issue waits for itself over a loop of dependencies.
    Loop {
        /// The issue on the loop it waits for directly.
        waits_for: IssueId,
    },
    /// The issue is due before the issues it waits for can end.
    CannotFit {
        /// The issue it waits for that ends last.
        first: IssueId,
        /// Its *Due date*.
        due: Date,
        /// The earliest day the issues it waits for can end.
        ends: Date,
        /// The due date it needs to keep its number of days after them: what *Make it longer*
        /// answers.
        due_needed: Date,
    },
}

impl WarningKind {
    /// Whether a warning of this kind is about the person on the bar: it tells that the issue has
    /// one, and how openly it is told follows how the reader sees that person (ADR-0030, amendment
    /// M8).
    #[must_use]
    pub const fn about_person(self) -> bool {
        matches!(
            self,
            Self::Away | Self::TooMuchAtOnce | Self::DaysWithoutWork
        )
    }
}

impl Warning {
    /// Whether the warning is about the person on the bar ([`WarningKind::about_person`]).
    #[must_use]
    pub const fn about_person(&self) -> bool {
        self.kind().about_person()
    }

    /// The kind of the warning.
    #[must_use]
    pub const fn kind(&self) -> WarningKind {
        match self {
            Self::Away { .. } => WarningKind::Away,
            Self::NotEnoughDays(_) => WarningKind::NotEnoughDays,
            Self::Delay(_) => WarningKind::Delay,
            Self::TooMuchAtOnce { .. } => WarningKind::TooMuchAtOnce,
            Self::DaysWithoutWork { .. } => WarningKind::DaysWithoutWork,
            Self::Loop { .. } => WarningKind::Loop,
            Self::CannotFit { .. } => WarningKind::CannotFit,
        }
    }

    /// What the warning comes from inside its kind: *Keep and accept* is kept for each cause.
    #[must_use]
    pub const fn cause(&self) -> WarningCause {
        match self {
            Self::Delay(Delay::Dependency { .. }) => WarningCause::Dependency,
            Self::Delay(Delay::SubIssue { .. }) => WarningCause::SubIssue,
            Self::Delay(Delay::Release { .. }) => WarningCause::Release,
            Self::Away { .. }
            | Self::NotEnoughDays(_)
            | Self::TooMuchAtOnce { .. }
            | Self::DaysWithoutWork { .. }
            | Self::Loop { .. }
            | Self::CannotFit { .. } => WarningCause::Only,
        }
    }

    /// The sentence of the warning: the message of its kind, the sentence of a goal for a delay
    /// after a sub-issue or of a release for a delay after its date, and the sentence of no day
    /// left for *Cannot fit* on the day what the issue waits for ends.
    #[must_use]
    pub fn sentence(&self) -> MessageKey {
        match self {
            Self::Delay(Delay::SubIssue { .. }) => DELAY_OF_GOAL,
            Self::Delay(Delay::Release { .. }) => DELAY_OF_RELEASE,
            Self::CannotFit { due, ends, .. } if due == ends => CANNOT_FIT_ON_THE_DUE_DAY,
            _ => self.kind().sentence(),
        }
    }

    /// The ways out that fit the warning, in the order they are offered (UX §4.7).
    #[must_use]
    pub fn ways_out(&self) -> Vec<WayOut> {
        use WayOut::{
            GiveToSomeoneElse, KeepAndAccept, MakeItLonger, MoveItAfter, OpenTheRelation,
        };
        let longer = self.due_needed().map(|_| MakeItLonger);
        match self {
            Self::Away { .. } => [Some(MoveItAfter), longer, Some(GiveToSomeoneElse)]
                .into_iter()
                .flatten()
                .chain([KeepAndAccept])
                .collect(),
            Self::NotEnoughDays(_) => longer
                .into_iter()
                .chain([GiveToSomeoneElse, KeepAndAccept])
                .collect(),
            Self::Delay(Delay::Dependency { .. }) => vec![MoveItAfter, KeepAndAccept],
            Self::Delay(Delay::SubIssue { .. } | Delay::Release { .. })
            | Self::CannotFit { .. } => vec![MakeItLonger, KeepAndAccept],
            Self::TooMuchAtOnce { .. } => vec![MoveItAfter, GiveToSomeoneElse, KeepAndAccept],
            // Moving or lengthening the issue would tell which days are away.
            Self::DaysWithoutWork { .. } => vec![KeepAndAccept],
            Self::Loop { .. } => vec![OpenTheRelation, KeepAndAccept],
        }
    }

    /// The due date *Make it longer* answers, when it fits the warning and is known.
    #[must_use]
    pub const fn due_needed(&self) -> Option<Date> {
        match self {
            Self::Away { due_needed, .. } => *due_needed,
            Self::NotEnoughDays(shortfall) => shortfall.due_needed,
            Self::Delay(Delay::SubIssue { due_needed, .. } | Delay::Release { due_needed, .. })
            | Self::CannotFit { due_needed, .. } => Some(*due_needed),
            Self::Delay(Delay::Dependency { .. })
            | Self::TooMuchAtOnce { .. }
            | Self::DaysWithoutWork { .. }
            | Self::Loop { .. } => None,
        }
    }

    /// The day *Move it after* starts the issue after, when it fits the warning.
    #[must_use]
    pub const fn move_after(&self) -> Option<Date> {
        match self {
            Self::Away { days, .. } => Some(days.last),
            Self::Delay(Delay::Dependency { after, .. }) | Self::TooMuchAtOnce { after, .. } => {
                Some(*after)
            }
            Self::NotEnoughDays(_)
            | Self::Delay(Delay::SubIssue { .. } | Delay::Release { .. })
            | Self::DaysWithoutWork { .. }
            | Self::Loop { .. }
            | Self::CannotFit { .. } => None,
        }
    }

    /// The other issue the warning names, if it names one: an issue it waits for, or a sub-issue.
    #[must_use]
    pub const fn other_issue(&self) -> Option<IssueId> {
        match self {
            Self::Delay(Delay::Dependency { first, .. }) | Self::CannotFit { first, .. } => {
                Some(*first)
            }
            Self::Delay(Delay::SubIssue { sub_issue, .. }) => Some(*sub_issue),
            Self::Loop { waits_for } => Some(*waits_for),
            _ => None,
        }
    }
}

/// *Days without work*: a bar whose dates people set has, on one of its weekdays (Monday to Friday
/// by the calendar, not by the person's usual days), a day on which its person does not work: away,
/// a public holiday or not a usual work day. It is the same warning for all three, so it tells none
/// of them; a bar that *Plan by effort* worked out grows around such days and has no warning.
#[must_use]
pub fn days_without_work(bar: &Bar, days: &[DayMinutes]) -> Option<Warning> {
    if bar.worked_out != WorkedOut::Neither {
        return None;
    }
    days.iter()
        .any(|day| bar.days.contains(day.date) && !is_weekend(day.date) && day.minutes == 0)
        .then_some(Warning::DaysWithoutWork { days: bar.days })
}

/// The days of a bar on which its person on the bar is away, in order.
fn away_dates(bar: &Bar, days: &[DayMinutes]) -> Vec<Date> {
    days.iter()
        .filter(|day| bar.days.contains(day.date) && day.away.count() > 0)
        .map(|day| day.date)
        .collect()
}

/// The away time that made a goal late, as its sentence counts it (*"Lea's away week moves …"*):
/// how many work days of the week (Monday to Friday, by the calendar) the person is away inside the
/// bar, and how many whole weeks those are when they are only whole weeks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AwayCount {
    /// The away days from Monday to Friday inside the bar.
    pub days: u32,
    /// The whole weeks, Monday to Friday, the away days make; 0 unless they are whole weeks only.
    pub weeks: u32,
}

impl AwayCount {
    /// The sentence of the late goal it causes: in weeks when the away days are whole weeks.
    #[must_use]
    pub const fn sentence(self) -> MessageKey {
        if self.weeks > 0 {
            DELAY_OF_GOAL_AWAY_WEEKS
        } else {
            DELAY_OF_GOAL_AWAY
        }
    }
}

/// The days of the week a work week counts, Monday to Friday by the calendar.
const WORK_WEEK_DAYS: u32 = 5;

/// The away days of a bar that *Plan by effort* worked out around them, counted ([`AwayCount`]);
/// none when its person on the bar is away on no work day of the week inside it, or when people set
/// both dates (the away days then move nothing: that is *Away*).
#[must_use]
pub fn away_in(bar: &Bar, days: &[DayMinutes]) -> Option<AwayCount> {
    if bar.worked_out == WorkedOut::Neither {
        return None;
    }
    let weekdays: Vec<Date> = away_dates(bar, days)
        .into_iter()
        .filter(|date| !is_weekend(*date))
        .collect();
    let count = u32::try_from(weekdays.len())
        .ok()
        .filter(|count| *count > 0)?;
    // Whole weeks: every Monday of them has all five days of its week away.
    let mondays: Vec<&Date> = weekdays
        .iter()
        .filter(|date| date.weekday() == jiff::civil::Weekday::Monday)
        .collect();
    let whole = count % WORK_WEEK_DAYS == 0
        && u32::try_from(mondays.len()).is_ok_and(|weeks| weeks * WORK_WEEK_DAYS == count)
        && mondays.iter().all(|monday| {
            (1..i64::from(WORK_WEEK_DAYS)).all(|ahead| {
                monday
                    .checked_add(jiff::Span::new().days(ahead))
                    .is_ok_and(|day| weekdays.contains(&day))
            })
        });
    Some(AwayCount {
        days: count,
        weeks: if whole { count / WORK_WEEK_DAYS } else { 0 },
    })
}

/// Saturday or Sunday.
fn is_weekend(date: Date) -> bool {
    matches!(
        date.weekday(),
        jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday
    )
}

/// *Away*: the days of a bar whose dates people set on which its person on the bar is away. A bar
/// that *Plan by effort* worked out has its away days as a gap, and no warning.
#[must_use]
pub fn away(bar: &Bar, days: &[DayMinutes]) -> Option<Warning> {
    if bar.worked_out != WorkedOut::Neither {
        return None;
    }
    let away = away_dates(bar, days);
    let (first, last) = (*away.first()?, *away.last()?);
    // The away days given back after the bar, on days the person works.
    let due_needed = days
        .iter()
        .filter(|day| day.date > bar.days.last && day.minutes > 0)
        .nth(away.len() - 1)
        .map(|day| day.date);
    Some(Warning::Away {
        days: Days { first, last },
        due_needed,
    })
}

/// *Delay* along dependencies: each issue that starts on or before the last day of an issue it
/// waits for, with that issue (ADR-0043, decision 5). A dependency with an end that has no bar is
/// not checked.
#[must_use]
pub fn delays<H: BuildHasher>(
    dependencies: &[Dependency],
    bars: &HashMap<IssueId, Bar, H>,
) -> Vec<(IssueId, Warning)> {
    dependencies
        .iter()
        .filter_map(|(first, then)| {
            let (before, after) = (bars.get(first)?, bars.get(then)?);
            (after.days.first <= before.days.last).then(|| {
                let days = Days::between(after.days.first, before.days.last);
                (
                    *then,
                    Warning::Delay(Delay::Dependency {
                        first: *first,
                        days: u32::try_from(days).unwrap_or(u32::MAX),
                        after: before.days.last,
                    }),
                )
            })
        })
        .collect()
}

/// *Delay* of a goal: each issue with a due date and a sub-issue whose bar ends after it, with the
/// sub-issue that ends last (ADR-0043, decision 7). `parents` are pairs of a sub-issue and the
/// issue it sits under; `dues` the due dates the reader may read.
#[must_use]
pub fn sub_issue_delays<H: BuildHasher, G: BuildHasher>(
    parents: &[(IssueId, IssueId)],
    bars: &HashMap<IssueId, Bar, H>,
    dues: &HashMap<IssueId, Date, G>,
) -> Vec<(IssueId, Warning)> {
    let mut latest: BTreeMap<IssueId, (IssueId, Date)> = BTreeMap::new();
    for (child, parent) in parents {
        let (Some(bar), Some(due)) = (bars.get(child), dues.get(parent)) else {
            continue;
        };
        if bar.days.last <= *due {
            continue;
        }
        let entry = latest.entry(*parent).or_insert((*child, bar.days.last));
        if bar.days.last > entry.1 {
            *entry = (*child, bar.days.last);
        }
    }
    latest
        .into_iter()
        .filter_map(|(parent, (child, last))| {
            let days = Days::between(*dues.get(&parent)?, last);
            Some((
                parent,
                Warning::Delay(Delay::SubIssue {
                    sub_issue: child,
                    days: u32::try_from(days).unwrap_or(u32::MAX),
                    due_needed: last,
                }),
            ))
        })
        .collect()
}

/// *Delay* of a release: each issue planned for a release whose bar ends after its *Release date*
/// (ADR-0043, amendment of 2026-11-24). `planned` are pairs of an issue and the release it is
/// planned for; `dates` the release dates of the releases the reader may know.
#[must_use]
pub fn release_delays<H: BuildHasher, G: BuildHasher>(
    planned: &[(IssueId, ReleaseId)],
    bars: &HashMap<IssueId, Bar, H>,
    dates: &HashMap<ReleaseId, Date, G>,
) -> Vec<(IssueId, Warning)> {
    planned
        .iter()
        .filter_map(|(issue, release)| {
            let (bar, date) = (bars.get(issue)?, dates.get(release)?);
            (bar.days.last > *date).then(|| {
                let days = Days::between(*date, bar.days.last);
                (
                    *issue,
                    Warning::Delay(Delay::Release {
                        release: *release,
                        days: u32::try_from(days).unwrap_or(u32::MAX),
                        due_needed: bar.days.last,
                    }),
                )
            })
        })
        .collect()
}

/// *Too much at once* for one person in one project: each issue planned on a day on which the
/// minutes planned for the person add up to more than they can work there (work hours times the
/// share). `loads` are the minutes of each issue on each day ([`super::bar::load`]), only of the
/// issues the person is the person on the bar of; `days` the person's days.
#[must_use]
pub fn too_much_at_once(
    loads: &[(IssueId, Vec<(Date, u32)>)],
    days: &[DayMinutes],
) -> Vec<(IssueId, Warning)> {
    let mut planned: BTreeMap<Date, u32> = BTreeMap::new();
    for (_, load) in loads {
        for (date, minutes) in load {
            let sum = planned.entry(*date).or_default();
            *sum = sum.saturating_add(*minutes);
        }
    }
    let can: HashMap<Date, u32> = days.iter().map(|day| (day.date, day.minutes)).collect();
    let too_much: BTreeMap<Date, (u32, u32)> = planned
        .into_iter()
        .filter_map(|(date, sum)| {
            let can = can.get(&date).copied().unwrap_or(0);
            (sum > can).then_some((date, (sum, can)))
        })
        .collect();
    loads
        .iter()
        .filter_map(|(issue, load)| {
            let hit: Vec<(Date, u32, u32)> = load
                .iter()
                .filter_map(|(date, _)| too_much.get(date).map(|(sum, can)| (*date, *sum, *can)))
                .collect();
            let (first, last) = (hit.first()?.0, hit.last()?.0);
            let (worst, planned, can) = hit
                .iter()
                .copied()
                .max_by_key(|(date, sum, can)| (sum - can, std::cmp::Reverse(*date)))?;
            // The last day of the other work planned on those days.
            let after = loads
                .iter()
                .filter(|(other, load)| {
                    other != issue
                        && load
                            .iter()
                            .any(|(date, _)| hit.iter().any(|(hit, _, _)| hit == date))
                })
                .filter_map(|(_, load)| load.last().map(|(date, _)| *date))
                .max()
                .unwrap_or(last);
            Some((
                *issue,
                Warning::TooMuchAtOnce {
                    days: Days { first, last },
                    worst,
                    planned,
                    can,
                    after,
                },
            ))
        })
        .collect()
}
