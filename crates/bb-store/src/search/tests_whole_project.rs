//! The reads of a whole project on both databases (QRY-08, PLAN-06, PRIV-13, PERF-01): the totals
//! and the board of a generated project, with a sub-project, issues in the trash, issue types the
//! reader does not read and sums the reader reads only in some places, hold what an issue-by-issue
//! reading of the same rows gives. A statement made lighter for a big project must give the same
//! cells, counts and sums.

use std::collections::BTreeMap;

use bb_app::access::PolicyStore as _;
use bb_app::issues::IssueStore as _;
use bb_app::ports::ChangeStore;
use bb_app::search::{
    CellWindow, Cells, FieldPlace, FieldTarget, GroupBy, GroupKey, GroupPlace, ProjectLink,
    ReadableWhere, SearchRequest, SearchStore as _, Sum, SumAsked, Total, TotalsAsked,
};
use bb_app::time::TimeStore as _;
use bb_core::id::{
    IdSource, IssueId, IssueTypeId, ProjectId, RelationKindId, SequentialIds, TimeEntryId, UserId,
};
use bb_core::issue::{Issue, IssueIcon, IssueType, Priority, assigned_rows};
use bb_core::project::Project;
use bb_core::tags::IssueSight;
use bb_core::time::Minutes;
use bb_core::time::entry::TimeEntry;
use bb_core::time::left::time_left;
use bb_core::version::FIRST_VERSION;
use bb_core::workflow::{StatusKey, starter};
use bb_testing::{Failure, TestResult, each_database};

use super::tests::{Data, project_row, request_with};
use super::tests_time_spent::lengths;
use crate::AuthStorage;
use crate::test_support::{at, event, fixture, ids, issue};

/// How many issues the generated projects hold.
const ISSUES: i64 = 120;

/// The statuses of the issues, in the order of the columns of the board.
const STATUSES: [&str; 3] = [starter::OPEN, "in-progress", "done"];

/// How many cards of each cell the board reads at first.
const CARDS: u64 = 3;

/// The generated projects and what the reader of the tests is.
struct Generated {
    /// The project of the search and its sub-project.
    project: ProjectId,
    sub: ProjectId,
    /// The issue types: the reader does not read the bugs of the sub-project.
    bug: IssueTypeId,
    task: IssueTypeId,
    /// The person who asks.
    me: UserId,
    /// The people the issues are assigned to.
    people: [UserId; 2],
    /// Every issue, with the people assigned to it and its minutes spent; those of a project
    /// outside the search too.
    issues: Vec<(Issue, Vec<UserId>, Option<u32>)>,
    source: SequentialIds,
}

/// The `n`th issue of a generated project: its place, type, status, priority, lengths, people and
/// time spent come from its number, so every combination occurs.
fn nth_issue(
    source: &mut impl IdSource,
    (project, sub, outside): (ProjectId, ProjectId, ProjectId),
    (bug, task): (IssueTypeId, IssueTypeId),
    (me, people): (UserId, [UserId; 2]),
    n: i64,
) -> (Issue, Vec<UserId>, Option<u32>) {
    let place = match n % 7 {
        0 => outside,
        1 | 4 => sub,
        _ => project,
    };
    let kind = if n % 2 == 0 { bug } else { task };
    let mut made = issue(source, place, kind, n + 1);
    made.title = format!("Issue {n}");
    made.created_at = at(n * 10);
    made.updated_at = made.created_at;
    made.reported_by = me;
    made.priority = Priority::ALL[usize::try_from(n).unwrap_or(0) % Priority::ALL.len()];
    made.status = StatusKey::new(STATUSES[usize::try_from(n).unwrap_or(0) % STATUSES.len()])
        .unwrap_or_else(|_| starter::open());
    made.estimated_time =
        (n % 4 != 0).then(|| Minutes::new(u32::try_from(n % 5).unwrap_or(0) * 30));
    made.time_left = (n % 6 == 0).then(|| Minutes::new(u32::try_from(n % 7).unwrap_or(0) * 10));
    if n % 11 == 0 {
        made.deleted_at = Some(at(n * 10 + 5));
    }
    let assigned = match n % 4 {
        0 => vec![],
        1 => vec![people[0]],
        2 => vec![people[1]],
        _ => people.to_vec(),
    };
    let spent = (n % 3 != 0).then(|| u32::try_from(n % 4).unwrap_or(0) * 25 + 5);
    (made, assigned, spent)
}

/// Writes a parent project, its sub-project, a project outside the search, two issue types and the
/// issues of [`nth_issue`] with their people and one time entry each for their minutes spent.
async fn generate(storage: &AuthStorage) -> Result<Generated, Failure> {
    let mut source = ids();
    let project = ProjectId::generate(&mut source)?;
    let sub = ProjectId::generate(&mut source)?;
    let outside = ProjectId::generate(&mut source)?;
    let bug = IssueTypeId::generate(&mut source)?;
    let task = IssueTypeId::generate(&mut source)?;
    let me = UserId::generate(&mut source);
    let people = [UserId::generate(&mut source), UserId::generate(&mut source)];
    let issues: Vec<_> = (0..ISSUES)
        .map(|n| {
            nth_issue(
                &mut source,
                (project, sub, outside),
                (bug, task),
                (me, people),
                n,
            )
        })
        .collect();
    let mut entries = Vec::new();
    for (made, _, spent) in &issues {
        if let Some(minutes) = spent {
            entries.push(TimeEntry {
                id: TimeEntryId::generate(&mut source)?,
                person: me,
                issue: made.id,
                date: jiff::civil::date(2026, 1, 2),
                minutes: Minutes::new(*minutes),
                note: String::new(),
                billable: false,
                started_at: None,
                created_at: at(1),
                version: FIRST_VERSION,
            });
        }
    }
    let projects = vec![
        project_row(project, "ACME"),
        Project {
            parent: Some(project),
            ..project_row(sub, "SUB")
        },
        project_row(outside, "ELSE"),
    ];
    let types = [
        (bug, "Bug", IssueIcon::Bug),
        (task, "Task", IssueIcon::SquareCheck),
    ]
    .map(|(id, name, icon)| IssueType {
        project: None,
        id,
        name: name.to_owned(),
        icon,
        position: 0,
        retired_at: None,
        version: FIRST_VERSION,
    });
    let rows = issues.clone();
    ChangeStore::record_change(storage, &event(&mut source, 5), move |tx| {
        Box::pin(async move {
            for each in &projects {
                AuthStorage::insert_project(tx, each).await?;
            }
            for each in &types {
                AuthStorage::insert_issue_type(tx, each).await?;
            }
            for (made, assigned, _) in &rows {
                let assigned = assigned_rows(made.id, assigned, made.created_at);
                AuthStorage::insert_issue(tx, made, &assigned).await?;
            }
            for entry in &entries {
                AuthStorage::insert_time_entry(tx, entry).await?;
            }
            Ok(())
        })
    })
    .await?;
    Ok(Generated {
        project,
        sub,
        bug,
        task,
        me,
        people,
        issues,
        source,
    })
}

impl Generated {
    /// The search of everything the reader sees in the project and its sub-project, who may read
    /// the three lengths: every issue but the bugs of the sub-project and the issues in the trash.
    /// It is asked three ways, which find the same issues: of every project the reader sees, of
    /// the project as its scope, and with `project within` the project.
    fn requests(&mut self) -> Result<Vec<SearchRequest>, Failure> {
        let everywhere = self.request("")?;
        let scoped = SearchRequest {
            within_a_project: true,
            ..everywhere.clone()
        };
        let named = self.request("project within ACME")?;
        Ok(vec![everywhere, scoped, named])
    }

    /// The search of `text`, with the reader of [`Generated::requests`].
    fn request(&mut self, text: &str) -> Result<SearchRequest, Failure> {
        let mut source = std::mem::take(&mut self.source);
        let data = Data {
            tags: Vec::new(),
            project: self.project,
            me: self.me,
            blocks: RelationKindId::generate(&mut source)?,
            hidden: issue(&mut source, self.sub, self.bug, 0),
            issues: Vec::new(),
            issue_type: self.task,
            source,
        };
        let mut request = request_with(&data, text, None, 100, lengths(), Vec::new());
        self.source = data.source;
        request.sight = IssueSight {
            all: vec![self.project, self.sub],
            own: vec![],
            person: self.me,
            hidden: vec![(self.sub, self.bug)],
            with_trashed: false,
        };
        request.projects = vec![
            ProjectLink {
                id: self.project,
                parent: None,
                short_name: "ACME".parse()?,
            },
            ProjectLink {
                id: self.sub,
                parent: Some(self.project),
                short_name: "SUB".parse()?,
            },
        ];
        Ok(request)
    }

    /// The issues the search finds, newest first, with their people and their minutes spent.
    fn found(&self) -> Vec<&(Issue, Vec<UserId>, Option<u32>)> {
        let mut found: Vec<_> = self
            .issues
            .iter()
            .filter(|(made, _, _)| {
                made.deleted_at.is_none()
                    && (made.project == self.project
                        || (made.project == self.sub && made.issue_type != self.bug))
            })
            .collect();
        found.sort_by_key(|(made, _, _)| std::cmp::Reverse(made.created_at));
        found
    }

    /// The sums the tests ask for: *Estimated time* only on the tasks of the sub-project and every
    /// issue of the project, *Time left* everywhere, *Time spent* only in the project.
    fn sums(&self) -> Vec<SumAsked> {
        vec![
            SumAsked {
                target: FieldTarget::EstimatedTime,
                readable: ReadableWhere::In(vec![
                    FieldPlace {
                        project: self.project,
                        types: None,
                    },
                    FieldPlace {
                        project: self.sub,
                        types: Some(vec![self.task]),
                    },
                ]),
            },
            SumAsked {
                target: FieldTarget::TimeLeft,
                readable: ReadableWhere::Everywhere,
            },
            SumAsked {
                target: FieldTarget::TimeSpent,
                readable: ReadableWhere::In(vec![FieldPlace {
                    project: self.project,
                    types: None,
                }]),
            },
        ]
    }

    /// The three values of the sums of [`Generated::sums`] on one issue, where the reader reads them.
    fn values(&self, made: &Issue, spent: Option<u32>) -> [Option<i64>; 3] {
        let spent = Minutes::new(spent.unwrap_or(0));
        let left = time_left(made.estimated_time, spent, made.time_left);
        let in_project = made.project == self.project;
        [
            made.estimated_time
                .filter(|_| in_project || made.issue_type == self.task)
                .map(|minutes| i64::from(minutes.get())),
            left.map(|left| i64::from(left.minutes().get())),
            in_project.then(|| i64::from(spent.get())),
        ]
    }
}

/// The total of some issues as an issue-by-issue reading gives it.
fn added(values: &[[Option<i64>; 3]]) -> Total {
    Total {
        issues: u64::try_from(values.len()).unwrap_or(u64::MAX),
        sums: (0..3)
            .map(|at| {
                let given: Vec<i64> = values.iter().filter_map(|each| each[at]).collect();
                Sum {
                    sum: (!given.is_empty()).then(|| given.iter().sum()),
                    valued: u64::try_from(given.len()).unwrap_or(u64::MAX),
                }
            })
            .collect(),
    }
}

/// The group of a person, or of no person.
fn person_key(person: Option<UserId>) -> GroupKey {
    person.map_or(GroupKey::Empty, GroupKey::Person)
}

/// The rows of an issue on a board by *Assigned to*: one for each of its people, or the row
/// without a person.
fn rows_of(assigned: &[UserId]) -> Vec<GroupKey> {
    if assigned.is_empty() {
        vec![GroupKey::Empty]
    } else {
        assigned
            .iter()
            .map(|person| person_key(Some(*person)))
            .collect()
    }
}

/// The key of a status, as a group holds it.
fn status_key(made: &Issue) -> GroupKey {
    GroupKey::Text(made.status.as_str().to_owned())
}

/// The totals by priority, of *Time spent* alone and by person, held to the issues one by one.
async fn totals_hold(
    storage: &AuthStorage,
    generated: &Generated,
    request: &SearchRequest,
) -> TestResult {
    let sums = generated.sums();
    let found = generated.found();
    // By priority with the three lengths, and the total of all.
    let mut by_priority: BTreeMap<String, Vec<[Option<i64>; 3]>> = BTreeMap::new();
    let mut every = Vec::new();
    for (made, _, spent) in &found {
        let values = generated.values(made, *spent);
        by_priority
            .entry(made.priority.search_word())
            .or_default()
            .push(values);
        every.push(values);
    }
    let totals = storage
        .search_totals(
            request,
            &TotalsAsked {
                by: Some(GroupBy::of("priority")),
                sums: sums.clone(),
                all: true,
            },
        )
        .await
        .map_err(|failure| format!("{failure:?}"))?;
    assert_eq!(totals.all, added(&every), "the total of all");
    let read: BTreeMap<String, Total> = totals
        .groups
        .iter()
        .map(|group| match &group.key {
            GroupKey::Priority(priority) => Ok((priority.search_word(), group.total.clone())),
            other => Err(format!("a group of priority is {other:?}")),
        })
        .collect::<Result<_, _>>()?;
    let expected: BTreeMap<String, Total> = by_priority
        .iter()
        .map(|(priority, values)| (priority.clone(), added(values)))
        .collect();
    assert_eq!(read, expected, "the groups by priority");
    // *Time spent* alone, as the total of a project asks for it.
    let spent = storage
        .search_totals(
            request,
            &TotalsAsked {
                by: None,
                sums: sums.get(2..).ok_or("no sum")?.to_vec(),
                all: true,
            },
        )
        .await
        .map_err(|failure| format!("{failure:?}"))?;
    let only_spent = added(&every);
    assert_eq!(spent.all.issues, only_spent.issues);
    assert_eq!(spent.all.sums, only_spent.sums.get(2..).ok_or("no sum")?);
    // By the people assigned: an issue of two people stands in the group of each.
    let mut by_person: BTreeMap<GroupPlace, Vec<[Option<i64>; 3]>> = BTreeMap::new();
    for (made, assigned, spent) in &found {
        for row in rows_of(assigned) {
            by_person
                .entry(row.place())
                .or_default()
                .push(generated.values(made, *spent));
        }
    }
    let people = storage
        .search_totals(
            request,
            &TotalsAsked {
                by: Some(GroupBy::of("assignedTo")),
                sums,
                all: true,
            },
        )
        .await
        .map_err(|failure| format!("{failure:?}"))?;
    assert_eq!(
        people.all,
        added(&every),
        "each issue once in the total of all"
    );
    let read: BTreeMap<GroupPlace, Total> = people
        .groups
        .into_iter()
        .map(|group| (group.key.place(), group.total))
        .collect();
    let expected: BTreeMap<GroupPlace, Total> = by_person
        .iter()
        .map(|(key, values)| (key.clone(), added(values)))
        .collect();
    assert_eq!(read, expected, "the groups by person");
    assert_eq!(read.len(), generated.people.len() + 1);
    Ok(())
}

/// The counts of the columns and of the cells of a board by status and person, held to the issues
/// one by one; the issues of each cell, newest first, for the cards.
async fn counts_hold(
    storage: &AuthStorage,
    generated: &Generated,
    request: &SearchRequest,
) -> Result<BTreeMap<(GroupPlace, GroupPlace), Vec<IssueId>>, Failure> {
    let found = generated.found();
    // The counts of the columns: the issues of each status.
    let mut columns: BTreeMap<GroupPlace, u64> = BTreeMap::new();
    // The counts of the cells and their first cards, newest first.
    let mut cells: BTreeMap<(GroupPlace, GroupPlace), Vec<IssueId>> = BTreeMap::new();
    for (made, assigned, _) in &found {
        *columns.entry(status_key(made).place()).or_default() += 1;
        for row in rows_of(assigned) {
            cells
                .entry((row.place(), status_key(made).place()))
                .or_default()
                .push(made.id);
        }
    }
    let counted = |asked: GroupBy| async {
        storage
            .search_totals(
                request,
                &TotalsAsked {
                    by: Some(asked),
                    sums: Vec::new(),
                    all: true,
                },
            )
            .await
            .map_err(|failure| format!("{failure:?}"))
    };
    let read: BTreeMap<GroupPlace, u64> = counted(GroupBy::of("status"))
        .await?
        .groups
        .into_iter()
        .map(|group| (group.key.place(), group.total.issues))
        .collect();
    assert_eq!(read, columns, "the counts of the columns");
    let read: BTreeMap<(GroupPlace, GroupPlace), u64> =
        counted(GroupBy::of("assignedTo").split_by("status"))
            .await?
            .groups
            .into_iter()
            .map(|group| {
                let then = group.then.ok_or("a cell without its column")?;
                Ok::<_, Failure>(((group.key.place(), then.place()), group.total.issues))
            })
            .collect::<Result<_, _>>()?;
    let expected: BTreeMap<(GroupPlace, GroupPlace), u64> = cells
        .iter()
        .map(|(cell, issues)| (cell.clone(), u64::try_from(issues.len()).unwrap_or(0)))
        .collect();
    assert_eq!(read, expected, "the counts of the cells");
    Ok(cells)
}

/// The first cards of every cell, held to the first issues of each cell in the order of the search.
async fn cards_hold(
    storage: &AuthStorage,
    generated: &Generated,
    request: &SearchRequest,
    cells: BTreeMap<(GroupPlace, GroupPlace), Vec<IssueId>>,
) -> TestResult {
    // The first cards of every cell, in the order of the search.
    let column_of: Vec<(GroupKey, usize)> = STATUSES
        .iter()
        .enumerate()
        .map(|(at, status)| (GroupKey::Text((*status).to_owned()), at))
        .collect();
    let board = Cells {
        columns: "status".to_owned(),
        column_of: column_of.clone(),
        rows: Some(GroupBy::of("assignedTo")),
    };
    let mut rows: Vec<GroupKey> = generated
        .people
        .iter()
        .map(|person| person_key(Some(*person)))
        .collect();
    rows.push(GroupKey::Empty);
    let hits = storage
        .search_cell_pages(
            request,
            &board,
            &CellWindow {
                skip: 0,
                take: CARDS,
                only: None,
                rows,
            },
        )
        .await
        .map_err(|failure| format!("{failure:?}"))?;
    let mut read: BTreeMap<(GroupPlace, GroupPlace), Vec<IssueId>> = BTreeMap::new();
    for hit in hits {
        let column = column_of
            .iter()
            .find(|(_, at)| *at == hit.at.column)
            .map(|(key, _)| key.clone())
            .ok_or("a card in no column")?;
        let row = hit.at.row.clone().ok_or("a card in no row")?;
        read.entry((row.place(), column.place()))
            .or_default()
            .push(hit.issue.id);
    }
    let expected: BTreeMap<(GroupPlace, GroupPlace), Vec<IssueId>> = cells
        .into_iter()
        .map(|(cell, mut issues)| {
            issues.truncate(usize::try_from(CARDS).unwrap_or(0));
            (cell, issues)
        })
        .collect();
    assert_eq!(read, expected, "the first cards of every cell");
    Ok(())
}

#[tokio::test]
async fn qry_08_the_totals_of_the_biggest_project_are_the_same_after_the_cut() -> TestResult {
    each_database("qry_08_whole_project_totals", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut generated = generate(storage).await?;
        for request in generated.requests()? {
            totals_hold(storage, &generated, &request).await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn plan_06_the_board_of_a_project_is_the_same_after_the_cut() -> TestResult {
    each_database("plan_06_whole_project_board", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut generated = generate(storage).await?;
        for request in generated.requests()? {
            let cells = counts_hold(storage, &generated, &request).await?;
            cards_hold(storage, &generated, &request, cells).await?;
        }
        Ok(())
    })
    .await
}
