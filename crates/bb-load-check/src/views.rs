//! The rules of ten people on the views at once (architecture §11, "Ten people on the views",
//! TEST-CONCURRENT, PLAN-06, PLAN-09, CFG-03, ISS-08, QRY-07):
//!
//! - The board shows each card once, in the status the issue has, which is the status of the last
//!   status change that was kept (the rule of the statuses in [`crate::judge`]).
//! - A change that came second (a card dropped, a day dragged, a date typed, a dashboard saved) is
//!   told the version the record has now and the person who made it, so the screen can ask *Keep
//!   Ben's change* or *Use mine*; that version is a change somebody kept.
//! - A move sent after the workflow changed is judged by the newer workflow: refused as a change
//!   that does not exist when the workflow took it away, never refused for that when it allows it.
//! - A dashboard holds what its last kept change made of it, its versions run up one by one with an
//!   event each, and a box a tab added is still there: two tabs lose nothing.
//! - A retired release is refused for a new choice after it was retired, stays on the issues that
//!   name it, and a change of another field of those issues is kept.
//! - The e-mailed searches of a saved search that is no longer shared with their people are paused
//!   and send nothing after the round the stop came in; the maker's goes on.
//!
//! Every kept change of an issue is judged with the others too (its event, the versions one by
//! one, the status and the dates of the last kept change); these rules look only at what is
//! special about the views.

use bb_core::ErrorCode;
use bb_core::event::{DomainEvent, EntityRef, RecordKind};
use bb_core::id::{DashboardId, EntityId, IssueId, SavedSearchId, UserId};
use bb_store::Database;

use crate::book::Book;
use crate::facts::{Facts, Failure, MOST_EVENTS, describe};

/// The *Planned for release* of an issue as the database holds it.
#[derive(Debug)]
pub struct PlannedFacts {
    /// The readable ID of the issue.
    pub key: String,
    /// The ID of the release it is planned for.
    pub release: Option<String>,
}

/// A dashboard as the database holds it.
#[derive(Debug, Default)]
pub struct DashboardFacts {
    /// The ID of the dashboard.
    pub id: String,
    /// Its version.
    pub version: i64,
    /// Its name.
    pub name: String,
    /// The titles of its boxes, in their order.
    pub boxes: Vec<String>,
    /// The version after each of its events that counted one, in the order they were committed.
    pub event_versions: Vec<i64>,
}

/// An e-mailed search as the database holds it.
#[derive(Debug)]
pub struct MailFacts {
    /// The ID of the person.
    pub person: String,
    /// The ID of the saved search.
    pub search: String,
    /// Why it waits for its person, as the API writes it; none while it sends.
    pub paused: Option<String>,
}

/// What the database holds about the views the book names.
#[derive(Debug, Default)]
pub struct ViewFacts {
    /// The *Planned for release* of every issue the book planned while a release was retired.
    pub planned_for: Vec<PlannedFacts>,
    /// The dashboards the book changed.
    pub dashboards: Vec<DashboardFacts>,
    /// The e-mailed searches the book names.
    pub mails: Vec<MailFacts>,
}

/// The numbers from 2 up to and including `to`: the versions of the changes of a record made at 1.
fn from_two(to: i64) -> Vec<i64> {
    (2..=to).collect()
}

/// The board shows each card once, in the status its issue has.
fn the_board_shows_each_status(book: &Book, facts: &Facts) -> Vec<String> {
    let mut found = Vec::new();
    for issue in &facts.issues {
        let shown: Vec<&str> = book
            .board
            .iter()
            .filter(|card| card.key == issue.key)
            .map(|card| card.status.as_str())
            .collect();
        let moved = book
            .kept
            .iter()
            .any(|each| each.key == issue.key && each.status.is_some());
        match shown.as_slice() {
            [] if moved && !book.board.is_empty() => found.push(format!(
                "{}: a card that was moved is not on the board",
                issue.key
            )),
            [] => {}
            [status] if *status != issue.status => found.push(format!(
                "{}: the board shows it in {status}, the issue is in {}",
                issue.key, issue.status
            )),
            [_] => {}
            more => found.push(format!(
                "{}: the board shows {} cards of it",
                issue.key,
                more.len()
            )),
        }
    }
    found
}

/// A change that came second was told the version the record has now and who made it, and that
/// version is a change somebody kept.
fn a_change_that_came_second_names_the_one_before(book: &Book) -> Vec<String> {
    let mut found = Vec::new();
    for told in &book.told {
        let key = &told.key;
        if told.newer <= told.sent_on {
            found.push(format!(
                "{key}: a change sent on version {} was told of version {}, which is not newer",
                told.sent_on, told.newer
            ));
        }
        if told.by.as_ref() != Some(&told.keeper) {
            found.push(format!(
                "{key}: a change that came second was told of {:?}, the change before it was kept by {}",
                told.by, told.keeper
            ));
        }
        let kept = book
            .kept
            .iter()
            .any(|each| &each.key == key && each.version == told.newer)
            || book
                .dashboards
                .iter()
                .any(|each| &each.dashboard == key && each.version == told.newer);
        if !kept {
            found.push(format!(
                "{key}: a change that came second was told of version {}, which nobody kept",
                told.newer
            ));
        }
    }
    found
}

/// A move sent after the workflow changed is judged by the workflow as it was then.
fn moves_are_judged_by_the_newer_workflow(book: &Book) -> Vec<String> {
    let no_such_change = ErrorCode::WorkflowNoSuchChange.code();
    let mut found = Vec::new();
    for moved in &book.under_workflow {
        let refused_as_missing = moved.refused.as_deref() == Some(no_such_change);
        if moved.allowed && refused_as_missing {
            found.push(format!(
                "{}: a move to {} was refused as a change that does not exist, but the workflow allows it",
                moved.key, moved.to
            ));
        }
        if !moved.allowed && !refused_as_missing {
            found.push(format!(
                "{}: a move to {} was answered {:?}, but the newer workflow has no such change",
                moved.key, moved.to, moved.refused
            ));
        }
    }
    found
}

/// A dashboard holds what its last kept change made of it, its versions run up one by one with an
/// event each, and every box a tab added is on it.
fn dashboards_lose_nothing(book: &Book, facts: &ViewFacts) -> Vec<String> {
    let mut found = Vec::new();
    for dashboard in &facts.dashboards {
        let id = &dashboard.id;
        let mut kept: Vec<_> = book
            .dashboards
            .iter()
            .filter(|each| &each.dashboard == id)
            .collect();
        kept.sort_by_key(|each| each.version);
        let versions: Vec<i64> = kept.iter().map(|each| each.version).collect();
        if versions != from_two(dashboard.version) {
            found.push(format!(
                "the dashboard {id}: the changes that were kept have the versions {versions:?}, not 2 up to {}",
                dashboard.version
            ));
        }
        if dashboard.event_versions != from_two(dashboard.version) {
            found.push(format!(
                "the dashboard {id}: its events have the versions {:?}, not 2 up to {}",
                dashboard.event_versions, dashboard.version
            ));
        }
        if let Some(last) = kept.last()
            && (last.name != dashboard.name || last.boxes != dashboard.boxes)
        {
            found.push(format!(
                "the dashboard {id}: it holds {:?} with {:?}, the last change kept made {:?} with {:?}",
                dashboard.name, dashboard.boxes, last.name, last.boxes
            ));
        }
        for added in book.boxes_added.iter().filter(|each| &each.dashboard == id) {
            if !dashboard.boxes.contains(&added.title) {
                found.push(format!(
                    "the dashboard {id}: the box {} that a tab added is lost",
                    added.title
                ));
            }
        }
    }
    found
}

/// A retired release is refused for a new choice, a change of another field of an issue that names
/// it is kept, and each issue is planned for what its last kept choice chose.
fn a_retired_release_stays_on_its_issues(book: &Book, facts: &ViewFacts) -> Vec<String> {
    let Some(retired) = &book.retired else {
        return Vec::new();
    };
    let not_offered = ErrorCode::ReleaseNotOffered.code();
    let mut found = Vec::new();
    for change in book.planned_for.iter().filter(|each| each.after_retired) {
        match &change.release {
            Some(release) if *release == retired.release => {
                if change.refused.as_deref() != Some(not_offered) {
                    found.push(format!(
                        "{}: a choice of the retired release was answered {:?}, not refused as not offered",
                        change.key, change.refused
                    ));
                }
            }
            Some(_) => {}
            None => {
                if change.refused.is_some() || change.version.is_none() {
                    found.push(format!(
                        "{}: a change of another field of an issue that names the retired release was refused with {:?}",
                        change.key, change.refused
                    ));
                }
            }
        }
    }
    for issue in &facts.planned_for {
        let last = book
            .planned_for
            .iter()
            .filter(|each| each.key == issue.key && each.release.is_some())
            .filter_map(|each| each.version.map(|version| (version, &each.release)))
            .max_by_key(|(version, _)| *version);
        if let Some((version, release)) = last
            && *release != issue.release
        {
            found.push(format!(
                "{}: the last choice that was kept (version {version}) chose {release:?}, the issue is planned for {:?}",
                issue.key, issue.release
            ));
        }
    }
    found
}

/// The e-mailed searches of people who lost their saved search are paused and send nothing after the
/// round the stop came in; the maker's is not paused; each due time sends at most once.
fn an_unshared_search_pauses_its_schedules(book: &Book, facts: &ViewFacts) -> Vec<String> {
    let no_longer_opens = bb_core::search_mail::MailPause::NoLongerOpens.code();
    let mut found = Vec::new();
    for mailed in &book.mailed {
        let who = &mailed.person;
        let Some(stored) = facts
            .mails
            .iter()
            .find(|each| &each.person == who && each.search == mailed.search)
        else {
            found.push(format!("the e-mailed search of {who} is gone"));
            continue;
        };
        if mailed.while_stopped > 1 {
            found.push(format!(
                "the e-mailed search of {who} sent {} e-mails in one round",
                mailed.while_stopped
            ));
        }
        if mailed.keeps {
            if stored.paused.is_some() {
                found.push(format!(
                    "the e-mailed search of {who}, who still opens the search, is paused: {:?}",
                    stored.paused
                ));
            }
        } else {
            if stored.paused.as_deref() != Some(no_longer_opens) {
                found.push(format!(
                    "the e-mailed search of {who}, who can no longer open the search, is {:?}, not paused",
                    stored.paused
                ));
            }
            if mailed.after > 0 {
                found.push(format!(
                    "the e-mailed search of {who} sent {} e-mails after the share was stopped",
                    mailed.after
                ));
            }
        }
    }
    found
}

/// What does not hold of the views of a run, in words.
pub(crate) fn views_hold_the_rules(book: &Book, facts: &Facts) -> Vec<String> {
    let mut found = the_board_shows_each_status(book, facts);
    found.extend(a_change_that_came_second_names_the_one_before(book));
    found.extend(moves_are_judged_by_the_newer_workflow(book));
    found.extend(dashboards_lose_nothing(book, &facts.views));
    found.extend(a_retired_release_stays_on_its_issues(book, &facts.views));
    found.extend(an_unshared_search_pauses_its_schedules(book, &facts.views));
    found
}

/// The ID of the issue with this readable ID in the book.
fn issue_id(book: &Book, key: &str) -> Result<IssueId, Failure> {
    let work = book
        .issues
        .iter()
        .find(|work| work.key == key)
        .ok_or_else(|| describe(key, "an issue the book does not name"))?;
    work.id.parse().map_err(|e| describe(&work.id, e))
}

/// A dashboard of the book as the database holds it.
async fn dashboard(database: &Database, id: &str) -> Result<DashboardFacts, Failure> {
    let dashboard: DashboardId = id.parse().map_err(|e| describe(id, e))?;
    let (row, boxes) = database
        .stored_dashboard(dashboard)
        .await?
        .ok_or_else(|| describe(id, "the dashboard row is missing"))?;
    let record = EntityRef {
        kind: RecordKind::Dashboard.into(),
        id: id.parse::<EntityId>().map_err(|e| describe(id, e))?,
    };
    let events = database.events_about(&record, MOST_EVENTS).await?;
    Ok(DashboardFacts {
        id: id.to_owned(),
        version: row.version,
        name: row.name,
        boxes: boxes.into_iter().map(|each| each.spec.title).collect(),
        event_versions: events
            .iter()
            .filter_map(DomainEvent::version_after)
            .collect(),
    })
}

/// Reads what the rules of the views look at: the releases of the issues the book planned, the
/// dashboards it changed and the e-mailed searches it names.
///
/// # Errors
/// Fails when the database cannot be read or the book names something that is not there.
pub(crate) async fn gather(database: &Database, book: &Book) -> Result<ViewFacts, Failure> {
    let mut facts = ViewFacts::default();
    let mut keys: Vec<&String> = book.planned_for.iter().map(|each| &each.key).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let row = database
            .stored_issue(issue_id(book, key)?)
            .await?
            .ok_or_else(|| describe(key, "the issue row is missing"))?;
        facts.planned_for.push(PlannedFacts {
            key: key.clone(),
            release: row.planned_for_release.map(|release| release.to_string()),
        });
    }
    let mut ids: Vec<&String> = book.dashboards.iter().map(|each| &each.dashboard).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        facts.dashboards.push(dashboard(database, id).await?);
    }
    for mailed in &book.mailed {
        let holder: UserId = mailed
            .person
            .parse()
            .map_err(|e| describe(&mailed.person, e))?;
        let search: SavedSearchId = mailed
            .search
            .parse()
            .map_err(|e| describe(&mailed.search, e))?;
        if let Some(stored) = database.stored_search_mail(holder, search).await? {
            facts.mails.push(MailFacts {
                person: mailed.person.clone(),
                search: mailed.search.clone(),
                paused: stored.paused.map(|pause| pause.code().to_owned()),
            });
        }
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{
        BoxAdded, DashboardKept, Kept, Mailed, MovedUnderWorkflow, OnBoard, PlannedFor, Retired,
        Told,
    };
    use crate::facts::IssueFacts;

    const BEN: &str = "ben";
    const ADA: &str = "ada";

    fn issue(key: &str, status: &str) -> IssueFacts {
        IssueFacts {
            key: key.to_owned(),
            event_versions: Vec::new(),
            comment_events: 0,
            version: 1,
            description: String::new(),
            title: String::new(),
            status: status.to_owned(),
            attachments: 0,
            timer_entries: Vec::new(),
            start_date: None,
            due_date: None,
            accepted_on: Vec::new(),
        }
    }

    fn kept(key: &str, version: i64, status: Option<&str>) -> Kept {
        Kept {
            key: key.to_owned(),
            version,
            status: status.map(str::to_owned),
            ..Kept::default()
        }
    }

    fn told(key: &str, (sent_on, newer): (i64, i64), by: Option<&str>) -> Told {
        Told {
            key: key.to_owned(),
            sent_on,
            newer,
            by: by.map(str::to_owned),
            keeper: BEN.to_owned(),
        }
    }

    fn on_board(key: &str, status: &str) -> OnBoard {
        OnBoard {
            key: key.to_owned(),
            status: status.to_owned(),
        }
    }

    #[test]
    fn plan_06_ten_people_drag_cards_and_no_status_is_lost() {
        // Two people dropped A-1 on two columns: Ben's came first, Ada's second was told and sent
        // again on Ben's version (*Use mine*).
        let book = Book {
            kept: vec![
                kept("A-1", 2, Some("done")),
                kept("A-1", 3, Some("testing")),
            ],
            told: vec![told("A-1", (1, 2), Some(BEN))],
            board: vec![on_board("A-1", "testing")],
            ..Book::default()
        };
        let facts = Facts {
            issues: vec![issue("A-1", "testing")],
            ..Facts::default()
        };
        assert!(views_hold_the_rules(&book, &facts).is_empty());
        // The board shows the card in another column than the status of the issue.
        let elsewhere = Book {
            board: vec![on_board("A-1", "done")],
            ..Book::default()
        };
        assert_eq!(the_board_shows_each_status(&elsewhere, &facts).len(), 1);
        // The card is twice on the board, or a moved card is missing.
        let twice = Book {
            board: vec![on_board("A-1", "testing"), on_board("A-1", "testing")],
            ..Book::default()
        };
        assert_eq!(the_board_shows_each_status(&twice, &facts).len(), 1);
        let missing = Book {
            kept: book.kept.clone(),
            board: vec![on_board("A-2", "open")],
            ..Book::default()
        };
        assert_eq!(the_board_shows_each_status(&missing, &facts).len(), 1);
        // The second drop was told of a version nobody kept, or of nobody.
        let nobody = Book {
            told: vec![told("A-1", (1, 2), None), told("A-1", (1, 4), Some(BEN))],
            kept: book.kept.clone(),
            ..Book::default()
        };
        assert_eq!(
            a_change_that_came_second_names_the_one_before(&nobody).len(),
            2
        );
    }

    #[test]
    fn plan_06_a_move_while_the_workflow_changes_is_judged_by_the_newer_workflow() {
        let moved = |allowed, refused: Option<&str>| MovedUnderWorkflow {
            key: "A-1".to_owned(),
            to: "done".to_owned(),
            allowed,
            refused: refused.map(str::to_owned),
        };
        let missing = ErrorCode::WorkflowNoSuchChange.code();
        let held = Book {
            under_workflow: vec![moved(false, Some(missing)), moved(true, None)],
            ..Book::default()
        };
        assert!(moves_are_judged_by_the_newer_workflow(&held).is_empty());
        // Kept by the older workflow, or refused although the newer one allows it.
        let older = Book {
            under_workflow: vec![moved(false, None), moved(true, Some(missing))],
            ..Book::default()
        };
        assert_eq!(moves_are_judged_by_the_newer_workflow(&older).len(), 2);
        // A move refused for another reason is not judged by the workflow.
        let stale = Book {
            under_workflow: vec![moved(false, Some(ErrorCode::VersionChanged.code()))],
            ..Book::default()
        };
        assert_eq!(moves_are_judged_by_the_newer_workflow(&stale).len(), 1);
    }

    #[test]
    fn plan_09_a_calendar_drag_and_a_page_edit_of_one_due_date_ask_keep_or_use_mine() {
        // Ben's drag on the calendar came first; Ada's date on the page was told of it with his
        // name, and *Use mine* sent it again on his version.
        let book = Book {
            kept: vec![kept("A-1", 2, None), kept("A-1", 3, None)],
            told: vec![told("A-1", (1, 2), Some(BEN))],
            ..Book::default()
        };
        assert!(a_change_that_came_second_names_the_one_before(&book).is_empty());
        // Told of Ada's own change, which cannot ask *Keep Ben's change*.
        let wrong = Book {
            told: vec![told("A-1", (1, 2), Some(ADA))],
            ..book
        };
        assert_eq!(
            a_change_that_came_second_names_the_one_before(&wrong).len(),
            1
        );
        // Told of the version it was sent on.
        let same = Book {
            kept: vec![kept("A-1", 2, None)],
            told: vec![told("A-1", (2, 2), Some(BEN))],
            ..Book::default()
        };
        assert_eq!(
            a_change_that_came_second_names_the_one_before(&same).len(),
            1
        );
    }

    fn saved(version: i64, boxes: &[&str]) -> DashboardKept {
        DashboardKept {
            dashboard: "D".to_owned(),
            version,
            name: "Website this week".to_owned(),
            boxes: boxes.iter().map(|each| (*each).to_owned()).collect(),
        }
    }

    fn stored(version: i64, boxes: &[&str]) -> ViewFacts {
        ViewFacts {
            dashboards: vec![DashboardFacts {
                id: "D".to_owned(),
                version,
                name: "Website this week".to_owned(),
                boxes: boxes.iter().map(|each| (*each).to_owned()).collect(),
                event_versions: from_two(version),
            }],
            ..ViewFacts::default()
        }
    }

    #[test]
    fn cfg_03_two_tabs_changing_one_dashboard_lose_nothing() {
        let added = |title: &str| BoxAdded {
            dashboard: "D".to_owned(),
            title: title.to_owned(),
        };
        // The first tab added *Open bugs*; the second, told, added *Due soon* on top of it.
        let book = Book {
            dashboards: vec![
                saved(2, &["Open bugs"]),
                saved(3, &["Open bugs", "Due soon"]),
            ],
            boxes_added: vec![added("Open bugs"), added("Due soon")],
            ..Book::default()
        };
        let both = stored(3, &["Open bugs", "Due soon"]);
        assert!(dashboards_lose_nothing(&book, &both).is_empty());
        // The second tab saved over the first: its box is lost, and the dashboard is not what the
        // last kept change made.
        let lost = stored(3, &["Due soon"]);
        assert_eq!(dashboards_lose_nothing(&book, &lost).len(), 2);
        // A change without its event, and a version nobody kept.
        let mut no_event = stored(3, &["Open bugs", "Due soon"]);
        no_event.dashboards[0].event_versions = vec![2];
        assert_eq!(dashboards_lose_nothing(&book, &no_event).len(), 1);
        let further = stored(4, &["Open bugs", "Due soon"]);
        assert_eq!(dashboards_lose_nothing(&book, &further).len(), 1);
    }

    #[test]
    fn iss_08_a_retired_release_stays_on_its_issues_under_load() {
        let change = |key: &str, release: Option<&str>, after, kept: Option<i64>| PlannedFor {
            key: key.to_owned(),
            release: release.map(str::to_owned),
            after_retired: after,
            version: kept,
            refused: kept
                .is_none()
                .then(|| ErrorCode::ReleaseNotOffered.code().to_owned()),
        };
        let book = Book {
            retired: Some(Retired {
                release: "R".to_owned(),
            }),
            planned_for: vec![
                // Planned before the release was retired, and a title changed after.
                change("A-1", Some("R"), false, Some(2)),
                change("A-1", None, true, Some(3)),
                // A choice after it was retired: refused.
                change("A-2", Some("R"), true, None),
            ],
            ..Book::default()
        };
        let planned = |key: &str, release: Option<&str>| PlannedFacts {
            key: key.to_owned(),
            release: release.map(str::to_owned),
        };
        let held = ViewFacts {
            planned_for: vec![planned("A-1", Some("R")), planned("A-2", None)],
            ..ViewFacts::default()
        };
        assert!(a_retired_release_stays_on_its_issues(&book, &held).is_empty());
        // The retired release was taken off the issue that named it.
        let taken = ViewFacts {
            planned_for: vec![planned("A-1", None), planned("A-2", None)],
            ..ViewFacts::default()
        };
        assert_eq!(
            a_retired_release_stays_on_its_issues(&book, &taken).len(),
            1
        );
        // A choice after it was retired is kept, and the change of another field is refused.
        let wrong = Book {
            planned_for: vec![
                change("A-2", Some("R"), true, Some(2)),
                PlannedFor {
                    refused: Some(ErrorCode::ReleaseNotOffered.code().to_owned()),
                    ..change("A-1", None, true, None)
                },
            ],
            ..book
        };
        assert_eq!(
            a_retired_release_stays_on_its_issues(&wrong, &held).len(),
            3
        );
    }

    #[test]
    fn qry_07_an_unshared_search_pauses_its_schedules_while_they_send() {
        let mailed = |person: &str, keeps, while_stopped, after| Mailed {
            person: person.to_owned(),
            search: "S".to_owned(),
            keeps,
            while_stopped,
            after,
        };
        let mail = |person: &str, paused: Option<&str>| MailFacts {
            person: person.to_owned(),
            search: "S".to_owned(),
            paused: paused.map(str::to_owned),
        };
        let no_longer = "no-longer-opens";
        let book = Book {
            mailed: vec![mailed(ADA, true, 1, 2), mailed(BEN, false, 1, 0)],
            ..Book::default()
        };
        let held = ViewFacts {
            mails: vec![mail(ADA, None), mail(BEN, Some(no_longer))],
            ..ViewFacts::default()
        };
        assert!(an_unshared_search_pauses_its_schedules(&book, &held).is_empty());
        // Ben's goes on sending and is not paused; Ada's is paused.
        let sending = Book {
            mailed: vec![mailed(ADA, true, 1, 2), mailed(BEN, false, 2, 1)],
            ..Book::default()
        };
        let wrong = ViewFacts {
            mails: vec![mail(ADA, Some(no_longer)), mail(BEN, None)],
            ..ViewFacts::default()
        };
        assert_eq!(
            an_unshared_search_pauses_its_schedules(&sending, &wrong).len(),
            4
        );
        // An e-mailed search that is gone is found.
        assert_eq!(
            an_unshared_search_pauses_its_schedules(&book, &ViewFacts::default()).len(),
            2
        );
    }
}
