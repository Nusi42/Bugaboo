//! The search compiler (QRY-04, QRY-05, SEC-17, ADR-0005): the checked tree of a search becomes one
//! parameterized statement that finds the issues the person may read, filtered, sorted and counted
//! only by the fields they may read, on both databases.
//!
//! The statement is made with the query builder only. A value in a search text is always a bound
//! value (`sec_17_a_search_text_never_becomes_sql`), a name is a table or column from `schema`, and
//! a word of the search is looked up among the readable fields: a word that is not one cannot be
//! compiled, so a field the person may not read is not reachable even if a caller forgets to check.
//! The visibility of ADR-0004 (the sight) is the first condition of every statement, and every
//! lookup of an issue by its ID (`under`, `blocks`, `parent is`, …) is held to it too, so a search
//! cannot tell a hidden issue from one that does not exist.
//!
//! The pieces: `filter` (the tree), `source` (what a field reads), `values` (what a value means),
//! `time` (relative times in the zone of the person), `order` (sorting and the cursor),
//! `statements` (the statements and their results) and `spent` (the minutes spent on an issue, the
//! one definition of time spent in SQL).

use std::cell::{Cell, RefCell};

use bb_app::search::{
    CellHit, CellWindow, Cells, FieldTarget, MapStep, SearchFailure, SearchHit, SearchRequest,
    SearchStore, Total, Totals, TotalsAsked, target_of,
};
use bb_core::id::IssueId;
use sea_query::{CommonTableExpression, Cond, Expr, ExprTrait as _};

use self::statements::{
    Forms, SET_ROWS_AT_MOST, SortPlan, count_statement, page_statement, place_statement,
    probe_statement, read_count, read_forms, read_hit, read_place,
};
use crate::auth::AuthStorage;
use crate::db::{Dialect, Statement};
use crate::error::StoreError;

mod cells;
pub(crate) mod filter;
mod order;
mod source;
pub(crate) mod spent;
mod statements;

pub(crate) use self::order::bigint;
pub(crate) use self::statements::seen_by;
mod text;
mod time;
mod totals;
mod values;

/// Why a search cannot be compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CompileError {
    /// A word that is not among the readable fields.
    UnknownField,
    /// A test the compiler does not know for the field.
    Unsupported(&'static str),
    /// A release field in a request that did not read the releases the person may know.
    ReleasesNotRead,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownField => formatter.write_str("a word that is not a readable field"),
            Self::Unsupported(what) => write!(formatter, "not supported yet: {what}"),
            Self::ReleasesNotRead => {
                formatter.write_str("a release field without the releases the person may know")
            }
        }
    }
}

/// The compiler of one request: it holds the common table expressions that the helpers of the
/// search need (`under`, `connected to`), which the statement starts with.
pub(crate) struct Compiler<'a> {
    pub(crate) request: &'a SearchRequest,
    pub(crate) dialect: Dialect,
    /// How the words of a `contains` are found (see [`Form`]); a page is cut after its first rows,
    /// so it asks about the issues one at a time.
    pub(crate) form: Cell<Form>,
    /// Whether the condition made so far asks the text index anything.
    text_used: Cell<bool>,
    /// Whether the issues are known to have the words that decide the order by title hits (they
    /// have them in the title), so a `contains` of those words anywhere is true without asking.
    pub(crate) has_the_words: Cell<bool>,
    /// Whether the condition made so far has a `project within` anywhere in it. A hint for speed
    /// only (`statements::found_in_table_order`): under `or` or `not` it may keep more than one
    /// project, and the statement finds the same issues either way.
    within_a_project: Cell<bool>,
    tables: RefCell<Vec<CommonTableExpression>>,
}

/// How a statement finds the issues that have the words of a `contains`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// The issues that have the words, made once (`id IN (...)`): for a count or the groups, which
    /// ask about all of them.
    Set,
    /// Each issue is asked (`EXISTS`): a page that is cut after its first rows stops at the first
    /// ones, which is quick when many issues have the words.
    Each,
    /// The issues that have one word of the words, made once, and each of them asked about the
    /// other words: quick when that word is in few texts. The number is the place of the word.
    Driven(usize),
}

impl<'a> Compiler<'a> {
    pub(crate) const fn new(request: &'a SearchRequest, dialect: Dialect) -> Self {
        Self {
            request,
            dialect,
            form: Cell::new(Form::Set),
            text_used: Cell::new(false),
            has_the_words: Cell::new(false),
            within_a_project: Cell::new(false),
            tables: RefCell::new(Vec::new()),
        }
    }

    /// The compiler of a statement that is a page.
    pub(crate) const fn paged(mut self) -> Self {
        self.form = Cell::new(Form::Each);
        self
    }

    /// Whether the condition made so far asks the text index.
    pub(crate) fn text_used(&self) -> bool {
        self.text_used.get()
    }

    /// Whether the issues of the statement are likely a part of the issues the person sees: the
    /// search looks within one project, or its condition names `project within`. A hint for speed
    /// only; what the statement finds does not depend on it.
    pub(crate) fn within_a_project(&self) -> bool {
        self.request.within_a_project || self.within_a_project.get()
    }

    /// What the word reads. The word of a field that is not among the readable ones cannot be
    /// compiled.
    pub(crate) fn target(&self, word: &str) -> Result<FieldTarget, CompileError> {
        target_of(&self.request.fields, word).ok_or(CompileError::UnknownField)
    }

    /// What the target reads, with the sight and the reach of the own fields of this request.
    fn subject_of(
        &self,
        target: FieldTarget,
    ) -> Result<(source::Subject, source::Domain), CompileError> {
        source::subject_of(
            target,
            &self.request.sight,
            &self.request.own_reach,
            self.request.releases_known.as_ref(),
        )
    }

    /// The number the next walk is named with (`walk0`, `walk1`, …).
    pub(crate) fn next_table(&self) -> usize {
        self.tables.borrow().len()
    }

    /// Keeps a common table expression, already named, for the head of the statement.
    pub(crate) fn keep(&self, table: CommonTableExpression) {
        self.tables.borrow_mut().push(table);
    }

    pub(crate) fn take_tables(&self) -> Vec<CommonTableExpression> {
        self.tables.take()
    }
}

/// A select that answers one value, as an expression: the one place that turns a query into a value.
pub(crate) fn scalar(select: sea_query::SelectStatement) -> Expr {
    Expr::from(sea_query::SubQueryStatement::SelectStatement(select))
}

/// A condition that is never true.
pub(crate) fn nothing() -> Cond {
    Cond::all().add(never())
}

/// The expression of [`nothing`], where an expression is wanted (a condition of the text index).
pub(crate) fn never() -> sea_query::SimpleExpr {
    Expr::val(1).eq(2)
}

/// How long a search may run on the database (SEC-17, architecture §7 *Search limits*).
pub(crate) const SEARCH_TIME: std::time::Duration = std::time::Duration::from_secs(2);

/// What is left of the time of a search that began at `began`, for its next statement: one deadline
/// for every statement of one search.
///
/// # Errors
/// `TooSlow` when nothing is left.
pub(crate) fn time_left(began: std::time::Instant) -> Result<std::time::Duration, SearchFailure> {
    let left = SEARCH_TIME.saturating_sub(began.elapsed());
    if left.is_zero() {
        Err(SearchFailure::TooSlow)
    } else {
        Ok(left)
    }
}

pub(crate) fn failed(error: impl std::fmt::Display) -> SearchFailure {
    SearchFailure::Failed(error.to_string())
}

pub(crate) fn stopped(error: StoreError) -> SearchFailure {
    match error {
        StoreError::TimedOut => SearchFailure::TooSlow,
        other => failed(other),
    }
}

impl AuthStorage {
    /// How the words that decide the order by title hits are found (see [`Form`]), by asking the
    /// text index how many rows each word has; every issue is asked about when the order is not by
    /// title hits.
    async fn forms_of(
        &self,
        request: &SearchRequest,
        at_most: i64,
    ) -> Result<Forms, SearchFailure> {
        let database = self.database();
        let Some(probe) = probe_statement(request, database.dialect(), at_most) else {
            return Ok(Forms::EACH);
        };
        let rows = database
            .fetch_all_within(Statement::Select(&probe), SEARCH_TIME)
            .await
            .map_err(stopped)?;
        read_forms(&rows, at_most).map_err(failed)
    }

    /// A page of a search, with the forms the words are found in.
    async fn search_page_in(
        &self,
        request: &SearchRequest,
        forms: Forms,
    ) -> Result<Vec<SearchHit>, SearchFailure> {
        let database = self.database();
        let dialect = database.dialect();
        let plan = SortPlan::of(request, dialect).map_err(failed)?;
        // To continue after an issue the store reads where it stands in the order: a cursor holds
        // nothing but its ID, so no value of any issue is ever written into one.
        let place = match request.after {
            Some(after) => {
                let built = place_statement(request, &plan, after);
                let rows = database
                    .fetch_all_within(&built, SEARCH_TIME)
                    .await
                    .map_err(stopped)?;
                let row = rows.first().ok_or(SearchFailure::BadCursor)?;
                Some((read_place(row, plan.kinds()).map_err(failed)?, after))
            }
            None => None,
        };
        let last = place.as_ref().map(|(values, id)| (values.as_slice(), *id));
        let built = page_statement(request, dialect, &plan, last, forms).map_err(failed)?;
        let rows = database
            .fetch_all_within(&built, SEARCH_TIME)
            .await
            .map_err(stopped)?;
        rows.iter()
            .map(read_hit)
            .collect::<Result<_, _>>()
            .map_err(failed)
    }
}

impl SearchStore for AuthStorage {
    async fn map_step(
        &self,
        request: &SearchRequest,
        step: &MapStep,
    ) -> Result<Vec<IssueId>, SearchFailure> {
        self.map_step_in(request, step).await
    }

    async fn search_page(&self, request: &SearchRequest) -> Result<Vec<SearchHit>, SearchFailure> {
        let forms = self.forms_of(request, SET_ROWS_AT_MOST).await?;
        self.search_page_in(request, forms).await
    }

    async fn search_count(&self, request: &SearchRequest) -> Result<u64, SearchFailure> {
        let built = count_statement(request, self.database().dialect()).map_err(failed)?;
        let rows = self
            .database()
            .fetch_all_within(&built, SEARCH_TIME)
            .await
            .map_err(stopped)?;
        rows.first()
            .map(read_count)
            .transpose()
            .map_err(failed)
            .map(Option::unwrap_or_default)
    }

    async fn search_totals(
        &self,
        request: &SearchRequest,
        asked: &TotalsAsked,
    ) -> Result<Totals, SearchFailure> {
        let database = self.database();
        let plan = totals::totals_statements(request, database.dialect(), asked).map_err(failed)?;
        let sums = asked.sums.len();
        let (groups, outside, read) = match &plan.groups {
            Some((built, what, then)) => {
                let rows = database
                    .fetch_all_within(built, SEARCH_TIME)
                    .await
                    .map_err(stopped)?;
                let (groups, outside) =
                    totals::read_groups(&rows, (*what, *then), sums).map_err(failed)?;
                (groups, outside, rows.len())
            }
            None => (Vec::new(), Total::default(), 0),
        };
        // The total of all is read after the groups: a first page that holds every group adds up to
        // it without its statement.
        let all = match &plan.all {
            Some(built) if plan.reads_all(read) => Some(
                database
                    .fetch_all_within(built, SEARCH_TIME)
                    .await
                    .map_err(stopped)?,
            ),
            _ => None,
        };
        let all = totals::read_all(&plan, all.as_deref(), (&groups, &outside, read), sums)
            .map_err(failed)?;
        Ok(totals::totals_of(groups, all))
    }

    async fn search_cell_pages(
        &self,
        request: &SearchRequest,
        cells: &Cells,
        window: &CellWindow,
    ) -> Result<Vec<CellHit>, SearchFailure> {
        let (built, rows) =
            cells::cell_pages_statement(request, self.database().dialect(), cells, window)
                .map_err(failed)?;
        self.database()
            .fetch_all_within(&built, SEARCH_TIME)
            .await
            .map_err(stopped)?
            .iter()
            .map(|row| cells::read_cell_hit(row, rows))
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()
            .map_err(failed)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) mod tests_agent;
#[cfg(test)]
mod tests_agent_history;
#[cfg(test)]
mod tests_agent_rule_removal;
#[cfg(test)]
mod tests_agent_work;
#[cfg(test)]
mod tests_agent_work_count;
#[cfg(test)]
mod tests_agent_work_current;
#[cfg(test)]
mod tests_agent_work_more;
#[cfg(test)]
mod tests_ai;
#[cfg(test)]
mod tests_cells;
#[cfg(test)]
mod tests_map;
#[cfg(test)]
mod tests_map_property;
#[cfg(test)]
mod tests_more;
#[cfg(test)]
mod tests_order_ids;
#[cfg(test)]
mod tests_releases;
#[cfg(test)]
mod tests_rest;
#[cfg(test)]
mod tests_spent;
#[cfg(test)]
mod tests_streams;
#[cfg(test)]
mod tests_time;
#[cfg(test)]
mod tests_time_spent;
#[cfg(test)]
mod tests_totals;
#[cfg(test)]
mod tests_whole_project;
