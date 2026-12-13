//! What the database holds after a run, read through the store: the only place that reads it.

use std::error::Error;

use bb_app::member::comment;
use bb_core::edit::{DraftTarget, EditWhat};
use bb_core::event::{DomainEvent, EntityKind, EntityRef, RecordKind};
use bb_core::fields::Field;
use bb_core::id::{EntityId, IssueId, UserId};
use bb_core::person::Standing;
use bb_core::settings::Layers;
use bb_core::technical::TechnicalName;
use bb_core::working_time::{Rules, warnings};
use bb_store::Database;

use crate::book::{Book, DraftEnd, last_drafts};

/// The most events of one kind that are read: far more than a run makes.
pub(crate) const MOST_EVENTS: u64 = 1_000_000;

/// The error of reading: anything that went wrong, with its words.
pub type Failure = Box<dyn Error + Send + Sync>;

/// What the database holds about one issue.
#[derive(Debug)]
pub struct IssueFacts {
    /// The readable ID of the issue.
    pub key: String,
    /// The version after each event about the issue that counted one, in the order they were committed.
    pub event_versions: Vec<i64>,
    /// How many events wrote a comment on the issue.
    pub comment_events: usize,
    /// The version the issue row has.
    pub version: i64,
    /// The description the issue row has.
    pub description: String,
    /// The title the issue row has.
    pub title: String,
    /// The key of the status the issue row has.
    pub status: String,
    /// How many files the issue holds that are not in the trash.
    pub attachments: usize,
    /// The person and the start of each time entry on the issue that a timer saved.
    pub timer_entries: Vec<(String, i64)>,
    /// The start date the issue row has.
    pub start_date: Option<String>,
    /// The due date the issue row has.
    pub due_date: Option<String>,
    /// The start date and the due date each accepted plan warning of the issue was accepted on.
    pub accepted_on: Vec<(Option<String>, Option<String>)>,
}

/// An away time the database holds for a person the book names.
#[derive(Debug)]
pub struct AwayFacts {
    /// The ID of the person.
    pub person: String,
    /// The first day.
    pub first: String,
    /// The last day.
    pub last: String,
}

/// What the database holds about one work day the people changed.
#[derive(Debug)]
pub struct DayFacts {
    /// The ID of the person whose day it is.
    pub person: String,
    /// The date of the day.
    pub date: String,
    /// The version the day has.
    pub version: i64,
    /// How many events are about the day.
    pub events: usize,
    /// Whether the warnings the day holds are the ones the rules of the preset *Germany* find in
    /// its times and the day before it.
    pub warnings_as_the_rules_find_them: bool,
}

/// A notification of a person the run judges by what they may see.
#[derive(Debug)]
pub struct NotificationFacts {
    /// The ID of the person it is for.
    pub recipient: String,
    /// The ID of the issue it is about, as the row has it: an issue that is none of the run's is
    /// kept too, so the judge can find it.
    pub issue: Option<String>,
    /// The fields of the changes it keeps.
    pub fields: Vec<String>,
}

/// A person who left while the others worked, as the database holds them.
#[derive(Debug)]
pub struct LeftFacts {
    /// The ID of the person.
    pub person: String,
    /// Their standing: none while they are active.
    pub standing: Option<Standing>,
    /// Whether they have the code of the tombstone.
    pub labelled: bool,
    /// How many sessions they have.
    pub sessions: usize,
}

/// A lock row.
#[derive(Debug)]
pub struct LockRow {
    /// The ID of the record the lock is on.
    pub record: String,
    /// When the lease of the lock ends, in seconds since 1970.
    pub expires_at: i64,
}

/// The draft of a person for the description of an issue, if the database has one.
#[derive(Debug)]
pub struct StoredDraft {
    /// The ID of the person.
    pub holder: String,
    /// The readable ID of the issue.
    pub key: String,
    /// Its text.
    pub text: Option<String>,
}

/// Everything the rules look at.
#[derive(Debug, Default)]
pub struct Facts {
    /// The issues of the run.
    pub issues: Vec<IssueFacts>,
    /// Every lock row.
    pub locks: Vec<LockRow>,
    /// The drafts that the book names.
    pub drafts: Vec<StoredDraft>,
    /// The notifications of the Guests of the book.
    pub notifications: Vec<NotificationFacts>,
    /// The work days the book names.
    pub days: Vec<DayFacts>,
    /// What agents did on the issues of the book.
    pub agents: crate::agents::AgentFacts,
    /// The away times of the people the book names.
    pub away_times: Vec<AwayFacts>,
    /// The people who left while the others worked.
    pub left: Vec<LeftFacts>,
    /// What the views of the run hold: releases, dashboards and e-mailed searches.
    pub views: crate::views::ViewFacts,
    /// What the pages and files of the run hold: versions, locks and drafts.
    pub documents: crate::documents::DocumentsFacts,
}

pub(crate) fn describe(what: &str, error: impl std::fmt::Display) -> Failure {
    format!("{what}: {error}").into()
}

/// Whether a comment event names this issue.
fn is_comment_on(event: &DomainEvent, issue: &str) -> bool {
    !event.counted_version()
        && event.changes.iter().any(|change| {
            change.field == comment::ISSUE
                && change.after.as_ref().and_then(|after| after.as_str()) == Some(issue)
        })
}

pub(crate) fn description_of(id: &str) -> Result<EditWhat, Failure> {
    Ok(EditWhat {
        record: EntityRef {
            kind: RecordKind::Issue.into(),
            id: id.parse::<EntityId>().map_err(|e| describe(id, e))?,
        },
        part: TechnicalName::new(Field::Description.code()).map_err(|e| describe("a part", e))?,
    })
}

/// Every lock row the database holds, an expired one too.
///
/// # Errors
/// Fails when the database cannot be read.
pub async fn lock_rows(database: &Database) -> Result<Vec<LockRow>, Failure> {
    Ok(database
        .edit_lock_rows()
        .await?
        .into_iter()
        .map(|lock| LockRow {
            record: lock.record.id.to_string(),
            expires_at: lock.expires_at.as_second(),
        })
        .collect())
}

/// The work days the book names, with their versions, their events and whether their warnings are
/// what the rules find.
async fn work_days(database: &Database, book: &Book) -> Result<Vec<DayFacts>, Failure> {
    let rules = Rules::of(&Layers::default());
    let mut people: Vec<&String> = book.days.iter().map(|day| &day.person).collect();
    people.sort();
    people.dedup();
    let mut found = Vec::new();
    for holder in people {
        let person: UserId = holder.parse().map_err(|e| describe(holder, e))?;
        let days = database.stored_work_days(person).await?;
        for (at, stored) in days.iter().enumerate() {
            let date = stored.day.date.to_string();
            if !book
                .days
                .iter()
                .any(|day| &day.person == holder && day.date == date)
            {
                continue;
            }
            let before = at.checked_sub(1).and_then(|before| days.get(before));
            let events = database
                .events_about(
                    &EntityRef {
                        kind: RecordKind::WorkDay.into(),
                        id: stored.day.id.into(),
                    },
                    MOST_EVENTS,
                )
                .await?;
            found.push(DayFacts {
                person: holder.clone(),
                date,
                version: stored.day.version,
                events: events.len(),
                warnings_as_the_rules_find_them: stored.day.warnings
                    == warnings(&stored.times, before.map(|day| &day.times), rules.as_ref()),
            });
        }
    }
    Ok(found)
}

/// The away times of the people the book names.
async fn away_times(database: &Database, book: &Book) -> Result<Vec<AwayFacts>, Failure> {
    let mut people: Vec<&String> = book.away.iter().map(|away| &away.person).collect();
    people.sort();
    people.dedup();
    let mut found = Vec::new();
    for holder in people {
        let person: UserId = holder.parse().map_err(|e| describe(holder, e))?;
        let times = database.stored_away_times(person).await?;
        found.extend(times.into_iter().map(|time| AwayFacts {
            person: holder.clone(),
            first: time.first.to_string(),
            last: time.last.to_string(),
        }));
    }
    Ok(found)
}

/// The people the book says left, as the database holds them.
pub(crate) async fn who_left(database: &Database, book: &Book) -> Result<Vec<LeftFacts>, Failure> {
    let mut found = Vec::new();
    for left in &book.left {
        let person: UserId = left.person.parse().map_err(|e| describe(&left.person, e))?;
        let (standing, sessions) = database.stored_standing(person).await?;
        found.push(LeftFacts {
            person: left.person.clone(),
            labelled: standing.as_ref().is_some_and(|each| each.label.is_some()),
            standing: standing.map(|each| each.standing),
            sessions,
        });
    }
    Ok(found)
}

/// Reads what the rules look at: the issues of the book, every lock row and the drafts the book
/// names.
///
/// # Errors
/// Fails when the database cannot be read or the book names an ID that is none.
pub async fn gather(database: &Database, book: &Book) -> Result<Facts, Failure> {
    let comments = database
        .events_of_kind(&EntityKind::from(RecordKind::Comment), MOST_EVENTS)
        .await?;
    let mut facts = Facts::default();
    for work in &book.issues {
        let what = description_of(&work.id)?;
        let events = database.events_about(&what.record, MOST_EVENTS).await?;
        let id: IssueId = work.id.parse().map_err(|e| describe(&work.id, e))?;
        let row = database
            .stored_issue(id)
            .await?
            .ok_or_else(|| describe(&work.key, "the issue row is missing"))?;
        facts.issues.push(IssueFacts {
            key: work.key.clone(),
            event_versions: events
                .iter()
                .filter_map(DomainEvent::version_after)
                .collect(),
            comment_events: comments
                .iter()
                .filter(|event| is_comment_on(event, &work.id))
                .count(),
            version: row.version,
            start_date: row.start_date.map(|day| day.to_string()),
            due_date: row.due_date.map(|day| day.to_string()),
            accepted_on: database
                .stored_accepted_warnings(id)
                .await?
                .into_iter()
                .map(|accepted| {
                    (
                        accepted.start_date.map(|day| day.to_string()),
                        accepted.due_date.map(|day| day.to_string()),
                    )
                })
                .collect(),
            description: row.description,
            title: row.title,
            status: row.status.to_string(),
            attachments: database.stored_attachments(id).await?.len(),
            timer_entries: database
                .stored_time_entries(id)
                .await?
                .into_iter()
                .filter_map(|entry| {
                    entry
                        .started_at
                        .map(|start| (entry.person.to_string(), start.as_microsecond()))
                })
                .collect(),
        });
    }
    for guest in &book.guests {
        let person: UserId = guest.parse().map_err(|e| describe(guest, e))?;
        for row in database.stored_notifications(person).await? {
            facts.notifications.push(NotificationFacts {
                recipient: guest.clone(),
                issue: row.issue.map(|issue| issue.to_string()),
                fields: row.changes.into_iter().map(|change| change.field).collect(),
            });
        }
    }
    facts.days = work_days(database, book).await?;
    facts.away_times = away_times(database, book).await?;
    facts.agents = crate::agents::gather(database, book).await?;
    facts.locks = lock_rows(database).await?;
    facts.left = who_left(database, book).await?;
    facts.views = crate::views::gather(database, book).await?;
    facts.documents = crate::documents::gather(database, book).await?;
    for drafted in last_drafts(book) {
        if drafted.ending == DraftEnd::Saved {
            continue;
        }
        let work = book
            .issues
            .iter()
            .find(|work| work.key == drafted.key)
            .ok_or_else(|| describe(&drafted.key, "a draft on an issue the book does not name"))?;
        let holder: UserId = drafted
            .holder
            .parse()
            .map_err(|e| describe(&drafted.holder, e))?;
        let draft = database
            .stored_draft(holder, DraftTarget::Editing(description_of(&work.id)?))
            .await?;
        facts.drafts.push(StoredDraft {
            holder: drafted.holder.clone(),
            key: drafted.key.clone(),
            text: draft.map(|draft| draft.text),
        });
    }
    Ok(facts)
}
