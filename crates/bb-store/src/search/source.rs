//! What a field reads: where its values are, and what kind of values they are.
//!
//! A field is either one column of the issue ([`Subject::Column`]) or values kept in rows of
//! another table, any number of them for one issue ([`Subject::Linked`]); "some value is" and "no
//! value is" are then `EXISTS` and `NOT EXISTS`, which is one way to say it for assigned people,
//! tags, labels and the own fields alike (ADR-0006).

use bb_app::search::FieldTarget;
use bb_app::search::{OwnReach, ReleasesKnown};
use bb_core::agent_work::AgentWorkState;
use bb_core::event::{EntityKind, RecordKind};
use bb_core::id::FieldId;
use bb_core::own_fields::FieldType;
use bb_core::people_kinds::PeopleKind;
use bb_core::tags::IssueSight;
use sea_query::{
    Alias, Cond, DynIden, Expr, ExprTrait as _, Func, Iden, IntoIden as _, JoinType, Query,
    SelectStatement,
};

use super::time::Clock;
use super::{CompileError, scalar};
use crate::db::StoredId as _;
use crate::fields::kind_text;
use crate::schema::{
    AgentRow, AssignedPersonRow, FieldValueRow, IssueFoundInRow, IssueLabelRow, IssueParentRow,
    IssueRow, IssueTagRow, IssueWorkRow, ReleaseRow,
};
use crate::sight::sight_condition_as;

/// The rows of a table that belong to the issue being judged: the table, and the condition that
/// ties a row to the issue and to what counts as a value. It is asked as a select
/// (`SELECT 1 FROM table WHERE table.issue = issue.id AND …`, for "some value is" and "no value
/// is") or joined to the issue (`LEFT JOIN table ON …`, for the groups), which is one way to say it.
#[derive(Clone)]
pub(super) struct Rows {
    table: DynIden,
    on: Cond,
    repeats: Repeats,
}

/// Whether one issue can have the same value in two of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Repeats {
    /// No: the key of the table is the issue and the value, so a group of the value counts the
    /// rows, one for each issue.
    Never,
    /// It may, so a group counts the distinct issues of its rows.
    Maybe,
}

impl Rows {
    /// The rows of `table` whose column `issue` is the issue of the statement.
    fn of(table: impl Iden + Copy + 'static, issue: impl Iden + Copy + 'static) -> Self {
        Self {
            table: table.into_iden(),
            on: Cond::all().add(Expr::col((table, issue)).equals((IssueRow::Table, IssueRow::Id))),
            repeats: Repeats::Maybe,
        }
    }

    /// The rows of `table`, whose key is the column `issue` and the value: an issue has a value
    /// once.
    fn keyed(table: impl Iden + Copy + 'static, issue: impl Iden + Copy + 'static) -> Self {
        Self {
            repeats: Repeats::Never,
            ..Self::of(table, issue)
        }
    }

    /// Whether one issue can have the same value in two of its rows.
    pub(super) const fn repeats(&self) -> Repeats {
        self.repeats
    }

    /// The rows only when `condition` holds too.
    fn and(mut self, condition: impl Into<Cond>) -> Self {
        self.on = self.on.add(condition);
        self
    }

    /// The select of the rows of the issue (`SELECT 1 FROM table WHERE …`).
    pub(super) fn select(&self) -> SelectStatement {
        let mut rows = Query::select();
        rows.expr(Expr::val(1))
            .from(self.table.clone())
            .cond_where(self.on.clone());
        rows
    }

    /// The one value `value` of these rows for the issue of the statement (the largest, for rows
    /// that hold one), as an expression: `NULL` without a row.
    pub(super) fn one_of(&self, value: Expr) -> Expr {
        let mut one = self.select();
        one.clear_selects();
        one.expr(Func::max(value));
        scalar(one)
    }

    /// The statement with the rows of each of its issues joined to it, an issue without any once,
    /// with empty values.
    pub(super) fn join_to(&self, select: &mut SelectStatement) {
        select.join(JoinType::LeftJoin, self.table.clone(), self.on.clone());
    }
}

/// Where the values of a field are.
#[derive(Clone)]
pub(super) enum Subject {
    /// One value in a column of the issue; none when the column is `NULL`.
    Column(Expr),
    /// Any number of values in the rows of a table, and the expression that is the value.
    Linked(Rows, Expr),
}

impl Subject {
    /// Some value of the field satisfies `condition`.
    pub(super) fn holds(&self, condition: impl FnOnce(Expr) -> Cond) -> Cond {
        match self {
            Self::Column(value) => condition(value.clone()),
            Self::Linked(rows, value) => {
                let mut rows = rows.select();
                rows.cond_where(condition(value.clone()));
                Cond::all().add(Expr::exists(rows))
            }
        }
    }

    /// The one value of a field that holds at most one for an issue (an own field of numbers), as
    /// an expression of the issue: `NULL` without a value. A sum adds it once for each issue.
    pub(super) fn one_value(&self) -> Expr {
        match self {
            Self::Column(value) => value.clone(),
            Self::Linked(rows, value) => rows.one_of(value.clone()),
        }
    }

    /// The field has no value.
    pub(super) fn empty(&self) -> Cond {
        match self {
            Self::Column(value) => Cond::all().add(value.clone().is_null()),
            Self::Linked(rows, _) => Cond::all().add(Expr::exists(rows.select()).not()),
        }
    }
}

/// What kind of values a field holds, which says how a value in a search is read and compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Domain {
    /// A text, compared as written (a database's case rules are never used, ADR-0005 decision 9).
    Text,
    /// The words of the priority.
    Priority,
    /// The names of the statuses.
    Status,
    /// The names of the status groups.
    StatusGroup,
    /// The names of the issue types.
    Type,
    /// A project by its short name.
    Project,
    /// An issue by its ID.
    Issue,
    /// A person by name or `me`, shown to the viewer as people of this kind (the names a viewer
    /// may use depend on the kind of the field, ADR-0022); none for a field of no kind.
    Person(Option<PeopleKind>),
    /// A group by name.
    Group,
    /// A tag by name.
    Tag,
    /// A label by name.
    Label,
    /// A release by name, sorted by its *Release date* (ADR-0049, decision 4).
    Release,
    /// A whole number or a decimal; the number is the count of parts in one.
    Number(i64),
    /// A length of time, held in seconds.
    Duration,
    /// A length of time of the issue, held in whole minutes (*Estimated time*, *Time left*, *Time
    /// spent*).
    Minutes,
    /// Yes or no.
    YesNo,
    /// A moment or a day.
    Time(Clock),
    /// A choice of an own field.
    Choice(FieldId),
}

fn issue_column(column: IssueRow) -> Expr {
    Expr::col((IssueRow::Table, column))
}

/// The values of an own field: the rows of the issue for the field that hold a value, only in the
/// projects the field reaches and for the issue types it is used for (a row that stays on an issue
/// that moved elsewhere is no value).
fn own_values(field: FieldId, column: FieldValueRow, reach: &[OwnReach]) -> Subject {
    let rows = Rows::of(FieldValueRow::Table, FieldValueRow::EntityId)
        .and(
            Expr::col((FieldValueRow::Table, FieldValueRow::EntityKind))
                .eq(kind_text(&EntityKind::from(RecordKind::Issue))),
        )
        .and(Expr::col((FieldValueRow::Table, FieldValueRow::Field)).eq(field.stored()))
        .and(Expr::col((FieldValueRow::Table, column)).is_not_null())
        .and(reach_condition(field, reach));
    Subject::Linked(rows, Expr::col((FieldValueRow::Table, column)))
}

/// Where the values of an own field count, on the issue of the statement: in a project the field
/// reaches and, when it is limited to some issue types, one of them; nowhere when it reaches
/// nothing. The one place that turns the reach of a field into a condition.
pub(super) fn reach_condition(field: FieldId, reach: &[OwnReach]) -> Cond {
    let Some(reached) = reach.iter().find(|each| each.field == field) else {
        return Cond::all().add(Expr::val(1).eq(2));
    };
    let mut cond = Cond::all().add(
        issue_column(IssueRow::Project)
            .is_in(reached.projects.iter().map(|project| project.stored())),
    );
    if let Some(types) = &reached.issue_types {
        cond = cond
            .add(issue_column(IssueRow::IssueType).is_in(types.iter().map(|kind| kind.stored())));
    }
    cond
}

/// The name the issue at the other end of a row has in the statement.
const OTHER_END: &str = "other_end";

/// A subject whose values are issues counts only the ones the person reads: a row that points to
/// an issue they do not read is no value, so nothing about that issue (that it exists, its code, how
/// many sit under it) can be found out by filtering, sorting or grouping (ADR-0004, PRIV-13).
fn reading_the_other_end(subject: Subject, sight: &IssueSight) -> Subject {
    let Subject::Linked(rows, value) = subject else {
        return subject;
    };
    let mut reads = Query::select();
    reads
        .expr(Expr::val(1))
        .from_as(IssueRow::Table, Alias::new(OTHER_END))
        .and_where(Expr::col((Alias::new(OTHER_END), IssueRow::Id)).eq(value.clone()))
        .cond_where(sight_condition_as(sight, OTHER_END));
    Subject::Linked(rows.and(Expr::exists(reads)), value)
}

/// What the target reads.
pub(super) fn subject_of(
    target: FieldTarget,
    sight: &IssueSight,
    reach: &[OwnReach],
    releases: Option<&ReleasesKnown>,
) -> Result<(Subject, Domain), CompileError> {
    use FieldTarget as T;
    let linked = Subject::Linked;
    Ok(match target {
        T::Title => (Subject::Column(issue_column(IssueRow::Title)), Domain::Text),
        T::Description => (
            Subject::Column(issue_column(IssueRow::Description)),
            Domain::Text,
        ),
        T::Status => (
            Subject::Column(issue_column(IssueRow::Status)),
            Domain::Status,
        ),
        T::StatusGroup => (
            Subject::Column(issue_column(IssueRow::Status)),
            Domain::StatusGroup,
        ),
        T::Priority => (
            Subject::Column(issue_column(IssueRow::Priority)),
            Domain::Priority,
        ),
        T::Type => (
            Subject::Column(issue_column(IssueRow::IssueType)),
            Domain::Type,
        ),
        T::Project => (
            Subject::Column(issue_column(IssueRow::Project)),
            Domain::Project,
        ),
        T::ReportedBy => (
            Subject::Column(issue_column(IssueRow::ReportedBy)),
            Domain::Person(target.people_kind()),
        ),
        T::AssignedTo => (
            linked(
                Rows::keyed(AssignedPersonRow::Table, AssignedPersonRow::Issue),
                Expr::col((AssignedPersonRow::Table, AssignedPersonRow::Person)),
            ),
            Domain::Person(target.people_kind()),
        ),
        T::Tags => (
            linked(
                Rows::keyed(IssueTagRow::Table, IssueTagRow::Issue),
                Expr::col((IssueTagRow::Table, IssueTagRow::Tag)),
            ),
            Domain::Tag,
        ),
        T::Labels => (
            linked(
                Rows::keyed(IssueLabelRow::Table, IssueLabelRow::Issue),
                Expr::col((IssueLabelRow::Table, IssueLabelRow::Label)),
            ),
            Domain::Label,
        ),
        T::FoundInRelease | T::PlannedForRelease => {
            (release_subject(target, releases)?, Domain::Release)
        }
        T::Parent => (
            reading_the_other_end(
                linked(
                    Rows::of(IssueParentRow::Table, IssueParentRow::Child),
                    Expr::col((IssueParentRow::Table, IssueParentRow::Parent)),
                ),
                sight,
            ),
            Domain::Issue,
        ),
        T::Created => (
            Subject::Column(issue_column(IssueRow::CreatedAt)),
            Domain::Time(Clock::Micros),
        ),
        T::Changed => (
            Subject::Column(issue_column(IssueRow::UpdatedAt)),
            Domain::Time(Clock::Micros),
        ),
        T::Closed => (
            Subject::Column(issue_column(IssueRow::ClosedAt)),
            Domain::Time(Clock::Micros),
        ),
        T::StartDate => (
            Subject::Column(issue_column(IssueRow::StartDate)),
            Domain::Time(Clock::Days),
        ),
        T::DueDate => (
            Subject::Column(issue_column(IssueRow::DueDate)),
            Domain::Time(Clock::Days),
        ),
        T::EstimatedTime => (
            Subject::Column(issue_column(IssueRow::EstimatedTime)),
            Domain::Minutes,
        ),
        T::TimeLeft => (Subject::Column(super::spent::time_left()), Domain::Minutes),
        T::TimeSpent => (
            Subject::Column(super::spent::minutes_spent()),
            Domain::Minutes,
        ),
        T::Agent | T::AgentState => agent_subject(target),
        T::Own { field, kind } => own_subject(field, kind, target.people_kind(), reach, sight),
    })
}

/// What *Found in release* (the rows of the issue, any number) or *Planned for release* (a column
/// of the issue) reads: the releases the person may know (ADR-0049, decision 4), read by the
/// statement itself from the projects they see, so it binds no value for each release. A release
/// of a project they do not see, or one in the trash, is no value for them, as the issue shows
/// none: `is empty` finds it, it sorts with the issues without one, and it is in the group of none,
/// never in a group of its own. A request without them cannot read a release field
/// (`ReleasesNotRead`), so no search reads every release as none by mistake.
fn release_subject(
    target: FieldTarget,
    known: Option<&ReleasesKnown>,
) -> Result<Subject, CompileError> {
    let known = known.ok_or(CompileError::ReleasesNotRead)?;
    let releases = || {
        let mut releases = Query::select();
        releases
            .column(ReleaseRow::Id)
            .from(ReleaseRow::Table)
            .and_where(
                Expr::col(ReleaseRow::Project)
                    .is_in(known.projects.iter().map(|project| project.stored())),
            )
            .and_where(Expr::col(ReleaseRow::DeletedAt).is_null());
        releases
    };
    // A release is one the person may know; none at all when they see no project.
    let known_where = |condition: Expr| -> Cond {
        if known.projects.is_empty() {
            return super::nothing();
        }
        Cond::all().add(condition)
    };
    if target == FieldTarget::FoundInRelease {
        let value = Expr::col((IssueFoundInRow::Table, IssueFoundInRow::Release));
        // Each row of the issue is asked about its release by ID: with the list of the releases
        // in the join, SQLite looked up every issue once for each release known.
        let mut known_one = releases();
        known_one.and_where(Expr::col((ReleaseRow::Table, ReleaseRow::Id)).eq(value.clone()));
        Ok(Subject::Linked(
            Rows::keyed(IssueFoundInRow::Table, IssueFoundInRow::Issue)
                .and(known_where(Expr::exists(known_one))),
            value,
        ))
    } else {
        let column = issue_column(IssueRow::PlannedForRelease);
        Ok(Subject::Column(
            Expr::case(known_where(column.clone().in_subquery(releases())), column)
                .finally(Expr::null())
                .into(),
        ))
    }
}

/// The agent with open work on an issue, or the state of that work.
fn agent_subject(target: FieldTarget) -> (Subject, Domain) {
    let subject = if target == FieldTarget::Agent {
        scalar(
            Query::select()
                .column((AgentRow::Table, AgentRow::Name))
                .from(AgentRow::Table)
                .and_where(
                    Expr::col((AgentRow::Table, AgentRow::Id))
                        .equals((IssueWorkRow::Table, IssueWorkRow::Agent)),
                )
                .to_owned(),
        )
    } else {
        Expr::col((IssueWorkRow::Table, IssueWorkRow::State))
    };
    // *Agent* is who works on the issue now: not work that was stopped or given up. *Agent state*
    // finds every state the work is in until a review closes it, those two included.
    let mut rows = work_rows_not_closed();
    if target == FieldTarget::Agent {
        rows = rows.and(
            Expr::col((IssueWorkRow::Table, IssueWorkRow::State))
                .is_not_in(AgentWorkState::ENDED.map(AgentWorkState::code)),
        );
    }
    (Subject::Linked(rows, subject), Domain::Text)
}

/// The agent work on an issue that has not been closed by a review.
fn work_rows_not_closed() -> Rows {
    Rows::keyed(IssueWorkRow::Table, IssueWorkRow::Issue)
        .and(Expr::col((IssueWorkRow::Table, IssueWorkRow::Closed)).eq(false))
}

/// What an own field of this kind reads: the column of its values that holds them.
fn own_subject(
    field: FieldId,
    kind: FieldType,
    people: Option<PeopleKind>,
    reach: &[OwnReach],
    sight: &IssueSight,
) -> (Subject, Domain) {
    match kind {
        FieldType::Text | FieldType::LongText | FieldType::WebAddress => (
            own_values(field, FieldValueRow::ValueText, reach),
            Domain::Text,
        ),
        FieldType::WholeNumber => (
            own_values(field, FieldValueRow::ValueNumber, reach),
            Domain::Number(1),
        ),
        FieldType::Duration => (
            own_values(field, FieldValueRow::ValueNumber, reach),
            Domain::Duration,
        ),
        FieldType::Decimal => (
            own_values(field, FieldValueRow::ValueNumber, reach),
            Domain::Number(bb_core::own_fields::DECIMAL_PARTS),
        ),
        FieldType::YesNo => (
            own_values(field, FieldValueRow::ValueNumber, reach),
            Domain::YesNo,
        ),
        FieldType::Date => (
            own_values(field, FieldValueRow::ValueDate, reach),
            Domain::Time(Clock::Days),
        ),
        FieldType::DateTime => (
            own_values(field, FieldValueRow::ValueDate, reach),
            Domain::Time(Clock::Micros),
        ),
        FieldType::PickOne | FieldType::PickSeveral => (
            own_values(field, FieldValueRow::ValueRef, reach),
            Domain::Choice(field),
        ),
        FieldType::Person | FieldType::People => (
            own_values(field, FieldValueRow::ValueRef, reach),
            Domain::Person(people),
        ),
        FieldType::Group => (
            own_values(field, FieldValueRow::ValueRef, reach),
            Domain::Group,
        ),
        FieldType::Issue => (
            reading_the_other_end(own_values(field, FieldValueRow::ValueRef, reach), sight),
            Domain::Issue,
        ),
    }
}
