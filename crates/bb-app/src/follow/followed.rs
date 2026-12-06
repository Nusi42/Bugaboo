//! Following a record, one flow for issues and documents (ISS-07; ADR-0033, amendment
//! 2026-12-04): whether a person follows it, and starting and stopping, each an event of the
//! record of its followers that names the person with the member of followers. Only the rows
//! differ: a follower of an issue says why, a follower of a document does not.

use bb_core::document::links::DocumentFollower;
use bb_core::event::{Actor as EventActor, DomainEvent, EntityRef, FieldChange, RecordKind};
use bb_core::follow::{FollowReason, Follower};
use bb_core::id::{DocumentId, IssueId, UserId};
use jiff::Timestamp;
use serde_json::json;

use crate::auth::{AppError, AuthStore, Ctx, Stops, change_failed, entity, internal};
use crate::member::follower as member;

/// What a person follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Followed {
    /// An issue.
    Issue(IssueId),
    /// A page or a file of the documents.
    Document(DocumentId),
}

impl Followed {
    /// The record of the events of its followers.
    fn record(self) -> EntityRef {
        match self {
            Self::Issue(issue) => entity(RecordKind::Follower, issue),
            Self::Document(document) => entity(RecordKind::DocumentFollower, document),
        }
    }
}

/// The change of the member of followers: the person comes or goes.
fn change(person: UserId, starts: bool) -> FieldChange {
    let named = Some(json!(person.to_string()));
    FieldChange {
        field: member::PERSON.to_owned(),
        before: if starts { None } else { named.clone() },
        after: if starts { named } else { None },
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Whether `person` follows it.
    pub(crate) async fn is_following(
        &self,
        followed: Followed,
        person: UserId,
    ) -> Result<bool, AppError> {
        let failed = |error| internal::<S>(&error);
        Ok(match followed {
            Followed::Issue(issue) => self
                .store()
                .followers_of(issue)
                .await
                .map_err(failed)?
                .iter()
                .any(|found| found.person == person),
            Followed::Document(document) => self
                .store()
                .document_followers(document)
                .await
                .map_err(failed)?
                .iter()
                .any(|found| found.person == person),
        })
    }

    /// The change of `person` starting (`starts`) or stopping to follow, by `actor`: the person,
    /// or Bugaboo when they may not see the record any more. None when it would change nothing:
    /// following what is followed already, or stopping what is not followed.
    pub(crate) async fn following_change(
        &self,
        followed: Followed,
        person: UserId,
        starts: bool,
        actor: EventActor,
    ) -> Result<Option<FollowingChange>, AppError> {
        if self.is_following(followed, person).await? == starts {
            return Ok(None);
        }
        let event = self.event(actor, followed.record(), vec![change(person, starts)])?;
        let since = starts.then(|| self.now());
        Ok(Some(FollowingChange {
            event,
            followed,
            person,
            since,
        }))
    }
}

/// A change of following: its event, and that `person` starts (`since` a moment, by their
/// choice) or stops following.
pub(crate) struct FollowingChange {
    event: DomainEvent,
    followed: Followed,
    person: UserId,
    since: Option<Timestamp>,
}

impl FollowingChange {
    /// Writes the change with its event through the port.
    pub(crate) async fn record_change<S: AuthStore>(self, store: &S) -> Result<(), AppError> {
        let Self {
            event,
            followed,
            person,
            since,
        } = self;
        store
            .record_change(&event, move |transaction| {
                Box::pin(write_following::<S>(transaction, followed, person, since))
            })
            .await
            .map_err(|error| change_failed::<S>(&error, Stops::NONE))
    }
}

/// Writes the row of a follower, or takes it away.
async fn write_following<S: AuthStore>(
    transaction: &mut S::Transaction,
    followed: Followed,
    person: UserId,
    since: Option<Timestamp>,
) -> Result<(), S::Error> {
    match (followed, since) {
        (Followed::Issue(issue), Some(since)) => {
            S::add_followers(
                transaction,
                &[Follower {
                    issue,
                    person,
                    reason: FollowReason::Chose,
                    since,
                }],
            )
            .await
        }
        (Followed::Document(document), Some(since)) => {
            S::add_document_followers(
                transaction,
                &[DocumentFollower {
                    document,
                    person,
                    since,
                }],
            )
            .await
        }
        (Followed::Issue(issue), None) => S::remove_follower(transaction, issue, person)
            .await
            .map(|_| ()),
        (Followed::Document(document), None) => {
            S::remove_document_follower(transaction, document, person)
                .await
                .map(|_| ())
        }
    }
}
