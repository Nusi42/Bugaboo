//! What the timeline is asked and what it answers (PLAN-01, PLAN-08, PLAN-10, PLAN-13).

use bb_core::holidays::Holiday;
use bb_core::id::{IssueId, ProjectId, ReleaseId};
use bb_core::plan::Days;
use bb_core::plan::bar::WorkedOut;
use bb_core::plan::drivers::EndOf;
use bb_core::plan::warning::{Warning, WarningCause, WarningKind, WayOut};
use bb_core::saved_search::TimelineOptions;
use bb_core::time::Minutes;
use bb_core::work_times::{Halves, Share, UsualDays};
use bb_policy::{Authorized, Masked, PersonRef};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::Serialize;

use crate::issues::IssueView;
use crate::search::{ShownKey, ViewSearch};

/// Which part of the timeline a page is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelinePart {
    /// The rows with their bars, the dependencies between them and their warnings.
    Rows,
    /// The issues of *Not scheduled yet*: no date the reader may read.
    NotScheduled,
}

/// Ask for a page of the timeline.
pub struct TimelineQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The search.
    pub search: ViewSearch,
    /// The project whose timeline it is (the project and the projects inside it), by ID or short
    /// name; none for everywhere the reader sees.
    pub project: Option<String>,
    /// The options of the view: the date fields and *Plan by effort*.
    pub options: TimelineOptions,
    /// The field the rows are grouped by, by its search word.
    pub group_by: Option<String>,
    /// The first day of the span the screen shows.
    pub first: Date,
    /// The last day of the span.
    pub last: Date,
    /// Which part.
    pub part: TimelinePart,
    /// Where the page starts: the `next_cursor` of the page before.
    pub cursor: Option<String>,
    /// How many issues a page holds at most.
    pub limit: u32,
}

/// What a day of a bar holds that keeps the person from working on it, as the reader may know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Hatched {
    /// The person is away (only ever *Away*, never why).
    Away {
        /// In the morning.
        morning: bool,
        /// In the afternoon.
        afternoon: bool,
    },
    /// A public holiday that counts for the person.
    Holiday {
        /// Which one.
        holiday: Holiday,
    },
    /// Not one of the person's usual work days, or no share in the project.
    DayOff,
    /// A day without work of a person the reader does not see by name: away, a holiday and a day
    /// off all look the same, so nobody learns that a day was an absence.
    NoWork,
}

impl Hatched {
    /// The away halves as they are shown.
    #[must_use]
    pub const fn away(halves: Halves) -> Self {
        Self::Away {
            morning: halves.morning,
            afternoon: halves.afternoon,
        }
    }
}

/// One hatched day of a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HatchedDay {
    /// The day.
    pub date: Date,
    /// What it holds.
    pub what: Hatched,
}

/// The away days and public holidays of one person over the span, for their row in *Group by
/// person* (ADR-0030, M8-F90): only for a person the reader sees by name and whose work times they
/// may know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PersonDaysView {
    /// The person, by name: a row of *Group by person* is only made for a person shown by name.
    pub person: PersonRef,
    /// The days of the span on which they are away or have a public holiday.
    pub hatched: Vec<HatchedDay>,
}

/// The time factor of a bar, as its card shows it (*×1.25 · Lea's own estimate*).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FactorShown {
    /// In percent of the estimate.
    pub percent: u16,
    /// Whether the person on the bar set it themselves.
    pub own_estimate: bool,
}

/// The effort of a bar, as its card shows it (*"Estimate 8h · ×1.25 = 10 work days"*): only with an
/// estimate the reader may read and a person on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct EffortShown {
    /// *Estimated time*.
    pub estimate: Minutes,
    /// The estimate times the time factor the reader may read.
    pub effort: Minutes,
    /// How many of the person's work days the effort takes from the first day of the bar; only when
    /// the bars are planned by effort and the days the plan reads hold it.
    pub work_days: Option<u32>,
}

/// The time of the person on a bar, as its card shows it (*"Mon–Fri, 8 hours a day · 100 % in
/// Mobile app"*): only to a reader who may know the person's work times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WorkTimeShown {
    /// The usual work days with their work hours.
    pub usual: UsualDays,
    /// The share in the project of the issue that counts.
    pub share: Share,
}

/// The bar of an issue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BarView {
    /// The days it covers.
    pub days: Days,
    /// Which date the plan worked out (shown, never stored).
    pub worked_out: WorkedOut,
    /// How much of it is done, in percent; none without an estimate the reader may read.
    pub done: Option<u8>,
    /// The person on the bar, as the reader may see them; none for nobody, or when the reader may
    /// not see who it is.
    pub person: Option<PersonRef>,
    /// The time factor, when it is not ×1 and the reader may read it.
    pub factor: Option<FactorShown>,
    /// The days of the bar on which its person does not work, as *Who sees people* allows.
    pub hatched: Vec<HatchedDay>,
    /// The effort, with an estimate the reader may read and a person on the bar.
    pub effort: Option<EffortShown>,
    /// The time of the person on the bar, for a reader who may know their work times.
    pub work_time: Option<WorkTimeShown>,
}

/// One row of the timeline: an issue in a group, with its bar.
#[derive(Debug, Serialize)]
pub struct TimelineRow {
    /// The group the row is in; none when the rows are not grouped, or when the reader may not
    /// know the group.
    pub group: Option<ShownKey>,
    /// The issue, with what the reader may see of it.
    pub issue: Authorized<IssueView>,
    /// Its bar; none in *Not scheduled yet*.
    pub bar: Option<BarView>,
    /// Whether the row is that of an assigned person who is not the person on the bar: the bar is
    /// planned with the first person's work times (*Group by person*).
    pub copy: bool,
    /// Whether the reader may change both date fields of the view on this issue: only then can its
    /// bar be dragged (PLAN-03). The change itself is judged again when it is saved.
    pub may_move: bool,
}

/// A goal of the page: an issue with sub-issues that the reader sees, with its due date as the
/// diamond of the timeline and the span of its sub-issues' bars as its bracket (ADR-0043,
/// decision 7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GoalView {
    /// The goal.
    pub issue: IssueId,
    /// Its title, when the reader may read it: the head of its group names it.
    pub title: Option<String>,
    /// Its *Due date*, when it has one the reader may read.
    pub due: Option<Date>,
    /// The days from the first day to the last day of the bars of its sub-issues that the plan
    /// knows; none when none of them has a bar.
    pub span: Option<Days>,
}

/// A release of the page: one that an issue of the page is planned for and the reader may know.
/// With a *Release date* it is a diamond on that date (ADR-0043, amendment of 2026-11-24); its
/// name heads its group under *Group by release*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReleaseMark {
    /// The release.
    pub id: ReleaseId,
    /// The project it was made in.
    pub project: ProjectId,
    /// What it is called.
    pub name: String,
    /// Its *Release date*.
    pub release_date: Option<Date>,
    /// Counts up with every change: *Make it longer* of its *Delay* changes the release from it.
    pub version: i64,
}

/// An issue of the page that is a deadline driver, with the ends it sets (PLAN-05).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DriverView {
    /// The issue.
    pub issue: IssueId,
    /// The ends whose date it sets: a goal, a release, or the last day of the view.
    pub ends: Vec<EndOf>,
}

/// A plan warning someone accepted, as the reader may see who.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AcceptedView {
    /// Who accepted it.
    pub by: PersonRef,
    /// When.
    pub at: Timestamp,
}

/// An issue a warning names besides its own, as the reader may know it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WarningIssue {
    /// The issue.
    pub id: IssueId,
    /// Its readable ID.
    pub readable_id: String,
    /// Its title, when the reader may read it: the sentence of a late goal names it.
    pub title: Option<String>,
}

/// A plan warning of an issue, with what it names as the reader may know it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WarningView {
    /// The issue the warning is on.
    pub issue: IssueId,
    /// The kind.
    pub kind: WarningKind,
    /// The sentence of the warning, filled in with what it holds by the screen.
    pub sentence: bb_core::message::MessageKey,
    /// The days the warning is about.
    pub days: Days,
    /// What the warning holds.
    pub what: Warning,
    /// The other issue it names (the one it waits for, or the sub-issue).
    pub other: Option<WarningIssue>,
    /// The person on the bar it is about, for *Away* and *Too much at once*, and the person whose
    /// away time makes a goal late; none when the reader may not see who it is (*"the assigned
    /// person is away"*).
    pub person: Option<PersonRef>,
    /// The *Delay* of a goal that an away time of `person` causes: the away work days in the bar of
    /// the sub-issue (*"Lea's 3 away days move …"*); none for any other warning, and for a reader
    /// who may not know that person's away times.
    pub away_days: Option<u32>,
    /// The same away days as whole weeks, when they are whole weeks only (*"Lea's away week moves
    /// …"*); none otherwise.
    pub away_weeks: Option<u32>,
    /// The ways out that fit it.
    pub ways_out: Vec<WayOut>,
    /// The day *Move it after* starts the issue after, when it is a way out.
    pub move_after: Option<Date>,
    /// The due date *Make it longer* answers, when it is a way out; it changes only when the person
    /// confirms it.
    pub due_needed: Option<Date>,
    /// Whether and by whom it was accepted (*Keep and accept*); it then shows faded.
    pub accepted: Option<AcceptedView>,
}

/// A page of the timeline.
#[derive(Debug, Serialize)]
pub struct TimelinePage {
    /// The rows, in the order of the search (grouped rows keep it inside each group).
    pub rows: Vec<TimelineRow>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
    /// The dependencies between issues of the page: the issue that must finish first, then the
    /// one that waits.
    pub dependencies: Vec<(IssueId, IssueId)>,
    /// The warnings of the issues of the page.
    pub warnings: Vec<WarningView>,
    /// The goals of the issues of the page and the goals among them.
    pub goals: Vec<GoalView>,
    /// How many issues the search finds that wait in *Not scheduled yet*.
    pub not_scheduled: u64,
    /// Whether the bars were planned by effort: the view asked for it, and the reader is no access
    /// key (no key reads work times).
    pub planned_by_effort: bool,
    /// Under *Group by person*: the away days and holidays of each person of a row, as far as the
    /// reader may know them; empty for any other grouping.
    pub people_days: Vec<PersonDaysView>,
    /// The releases the issues of the page are planned for, as far as the reader may know them.
    pub releases: Vec<ReleaseMark>,
    /// The deadline drivers among the issues of the page, when *Deadline drivers* is on.
    pub drivers: Vec<DriverView>,
    /// The dependencies between issues of the page along which a delay moves an end: the links of
    /// the drivers' chains, with no slack.
    pub driving: Vec<(IssueId, IssueId)>,
}

impl Masked for TimelinePage {}

impl TimelinePage {
    /// A page with no rows: the search finds none the reader may see with a date, or no field of
    /// the view can give one. The count of *Not scheduled yet* still counts.
    #[must_use]
    pub const fn empty(not_scheduled: u64, planned_by_effort: bool) -> Self {
        Self {
            rows: Vec::new(),
            next_cursor: None,
            dependencies: Vec::new(),
            warnings: Vec::new(),
            goals: Vec::new(),
            not_scheduled,
            planned_by_effort,
            people_days: Vec::new(),
            releases: Vec::new(),
            drivers: Vec::new(),
            driving: Vec::new(),
        }
    }
}

/// Ask for the preview of *Move it after*.
pub struct MoveAfterQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The issue the warning is on, by its readable ID or internal ID.
    pub issue: String,
    /// The day the issue is to start after: the `move_after` of its warning.
    pub after: Date,
    /// The options of the view the warning was shown in: the date fields and *Plan by effort*.
    pub options: TimelineOptions,
}

/// One issue of the preview of *Move it after*, with its new dates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovePreview {
    /// The issue.
    pub issue: IssueId,
    /// Its readable ID.
    pub key: String,
    /// The version it has: the move takes it, so a change in between is caught.
    pub version: i64,
    /// The days of its bar now.
    pub from: Days,
    /// The days of its bar after the move.
    pub to: Days,
    /// The *Start date* it gets; none when it has none.
    pub start_date: Option<Date>,
    /// The *Due date* it gets; none when it has none.
    pub due_date: Option<Date>,
}

/// The preview of *Move it after*: every issue that moves and its new dates, before anything is
/// saved. The move itself is one run of `POST /api/v1/issues/move-dates`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovePreviewPage {
    /// The issues, in the order they move along the dependencies.
    pub issues: Vec<MovePreview>,
}

impl Masked for MovePreviewPage {}

/// Keep and accept a plan warning.
pub struct AcceptWarning {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The issue, by its readable ID or internal ID.
    pub issue: String,
    /// The version of the issue the person looked at.
    pub version: i64,
    /// The kind of the warning.
    pub kind: WarningKind,
    /// Its cause inside the kind; none accepts every cause of the kind the issue has now.
    pub cause: Option<WarningCause>,
    /// The options of the view the warning was shown in: only a view of *Start date* and *Due
    /// date* keeps an accepted warning.
    pub options: TimelineOptions,
}

/// A warning that was accepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AcceptedWarningView {
    /// The issue.
    pub issue: IssueId,
    /// The kind: it shows faded until the dates of its issue change.
    pub kind: WarningKind,
    /// The causes it was accepted for.
    pub causes: Vec<WarningCause>,
}

impl Masked for AcceptedWarningView {}
