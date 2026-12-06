//! The notifications of documents (ISS-05, ISS-07; ADR-0033, amendment 2026-12-04): a part of the
//! reader of the outbox, kept apart so the reader stays small.
//!
//! A new version, a rename and a move of a document tell the people who follow it, as a change of
//! an issue tells its followers. A new version of a page tells the people it mentions now and did
//! not mention before, so a page saved again with the same mention tells nobody again. Whoever may
//! not see the document hears nothing (`deliver`), and a row keeps only what happened, never the
//! name or the text of the document.
//!
//! The holder of a file's lock hears that it ended after its days, that somebody unlocked it, or
//! that somebody asks them to finish (DOC-07, ADR-0051, decision 10), while they still see the
//! file. Nobody can switch these off: the lock is theirs.

use bb_core::access::PeopleLevel;
use bb_core::document::Document;
use bb_core::document::links::DocumentNews;
use bb_core::event::{DomainEvent, FieldChange};
use bb_core::id::{DocumentId, UserId};
use bb_core::notification::{NotificationKind, Once};
use bb_core::people_kinds::PeopleKind;
use bb_policy::{PeopleContext, Place};

use super::{Hears, Keeps, Round, Subject};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::comments::TextPlace;
use crate::documents::member;
use crate::notifications::plan::file_lock_note_of;

/// The text of a member of the changes, before and after.
fn texts_of<'a>(
    changes: &'a [FieldChange],
    field: &str,
) -> Option<(Option<&'a str>, Option<&'a str>)> {
    changes
        .iter()
        .find(|change| change.field == field)
        .map(|change| {
            (
                change.before.as_ref().and_then(|value| value.as_str()),
                change.after.as_ref().and_then(|value| value.as_str()),
            )
        })
}

/// What a change of a document tells its followers: a new version, a new name or a new folder;
/// none for what tells nobody (a link, an own field, the trash).
fn news_of(changes: &[FieldChange]) -> Option<DocumentNews> {
    let has = |field: &str| changes.iter().any(|change| change.field == field);
    if has(member::TEXT) || has(member::FILE) {
        Some(DocumentNews::NewVersion)
    } else if has(member::NAME) {
        Some(DocumentNews::Renamed)
    } else if has(member::FOLDER) {
        Some(DocumentNews::Moved)
    } else {
        None
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The people a text of a page reaches through its mentions, for its writer.
    async fn reached_by(
        &self,
        writer: UserId,
        level: PeopleLevel,
        page: &Document,
        text: Option<&str>,
    ) -> Result<Vec<UserId>, AppError> {
        let Some(text) = text else {
            return Ok(Vec::new());
        };
        let place = TextPlace::Page(page);
        let named = self.named_in_text(level, place, text).await?;
        Ok(self
            .people_reached(writer, place, &named)
            .await?
            .into_iter()
            .map(|(person, _)| person)
            .collect())
    }

    /// The people a new version of a page mentions that the version before did not.
    async fn newly_mentioned(
        &self,
        event: &DomainEvent,
        page: &Document,
    ) -> Result<Vec<UserId>, AppError> {
        let (Some(writer), Some((before, after))) =
            (event.actor.person(), texts_of(&event.changes, member::TEXT))
        else {
            return Ok(Vec::new());
        };
        // A page copied from a ready-made page has the mentions of the ready-made page: they tell
        // nobody when it is made, only the mentions new in a later version do.
        if event
            .changes
            .iter()
            .any(|change| change.field == member::READY_MADE)
        {
            return Ok(Vec::new());
        }
        // What the writer may name follows what they see of people of the kind *Mentions* where
        // the page is, as for a comment.
        let level = self
            .evaluate(writer, Place::Project(page.project))
            .await?
            .people_level(PeopleKind::Mentions, PeopleContext::Ordinary);
        let now = self.reached_by(writer, level, page, after).await?;
        let then = self.reached_by(writer, level, page, before).await?;
        Ok(now
            .into_iter()
            .filter(|person| !then.contains(person))
            .collect())
    }

    /// A change of a document: the people a new version of a page mentions anew, and the people
    /// who follow the document.
    pub(super) async fn document_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        let Ok(id) = DocumentId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        if let Some((_, holder)) = file_lock_note_of(&event.changes) {
            return self.file_lock_event(round, event, (id, holder)).await;
        }
        let Some(news) = news_of(&event.changes) else {
            return Ok(());
        };
        let failed = |error| internal::<S>(&error);
        let Some(document) = self
            .store()
            .document_by_id(id)
            .await
            .map_err(failed)?
            .filter(|document| document.deleted_at.is_none())
        else {
            return Ok(());
        };
        let mentioned = self.newly_mentioned(event, &document).await?;
        let mut hears: Vec<Hears> = mentioned
            .iter()
            .map(|person| Hears {
                person: *person,
                kinds: vec![Some(NotificationKind::Mentioned)],
                follows: false,
                once: Once::Event(event.id),
            })
            .collect();
        // A page that is made has no followers yet but its maker, who made it.
        let made = event
            .changes
            .iter()
            .any(|change| change.field == member::PROJECT);
        let followers = if made {
            Vec::new()
        } else {
            self.store().document_followers(id).await.map_err(failed)?
        };
        for found in followers
            .into_iter()
            .filter(|found| found.since <= event.time)
        {
            if !hears.iter().any(|hear| hear.person == found.person) {
                hears.push(Hears {
                    person: found.person,
                    kinds: vec![Some(NotificationKind::FollowedActivity)],
                    follows: true,
                    once: Once::Event(event.id),
                });
            }
        }
        // A mention says it is a mention; the rest says what happened to the document.
        let (mentions, follows): (Vec<Hears>, Vec<Hears>) =
            hears.into_iter().partition(|hear| !hear.follows);
        let subject = |news| Subject {
            event,
            issue: None,
            record: Some(event.entity.id),
            keeps: Keeps::Document(news),
            document: Some(&document),
        };
        self.deliver(round, &subject(DocumentNews::Mentioned), mentions)
            .await?;
        self.deliver(round, &subject(news), follows).await
    }

    /// An event of a file's lock: its holder hears what it tells them, while they see the file.
    async fn file_lock_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
        (id, holder): (DocumentId, UserId),
    ) -> Result<(), AppError> {
        let Some(document) = self
            .store()
            .document_by_id(id)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(());
        };
        let subject = Subject {
            event,
            issue: None,
            record: Some(event.entity.id),
            keeps: Keeps::All,
            document: Some(&document),
        };
        let hears = vec![Hears {
            person: holder,
            kinds: vec![Some(NotificationKind::FileLock)],
            follows: false,
            once: Once::Event(event.id),
        }];
        self.deliver(round, &subject, hears).await
    }
}
