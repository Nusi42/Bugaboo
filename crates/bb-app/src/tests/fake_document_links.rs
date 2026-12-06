//! The links, follows and ready-made pages of the in-memory store (DOC-04, DOC-06, ISS-07).

use bb_core::document::Document;
use bb_core::document::links::{DocumentFollower, DocumentIssueLink, LinkKind};
use bb_core::document::ready_made::ReadyMadePage;
use bb_core::id::{DocumentId, IssueId, ReadyMadePageId, UserId};
use bb_core::issue::Issue;
use bb_core::readable_id::ReadableId;
use bb_core::version::{Version, next};
use jiff::Timestamp;

use super::fake::{FakeError, FakeStore, Tx};
use super::fake_issues::at;
use super::fake_projects::owner_of;
use crate::documents::DocumentLinkStore;

impl DocumentLinkStore for FakeStore {
    async fn links_of_document_in(
        tx: &mut Tx,
        document: DocumentId,
    ) -> Result<Vec<DocumentIssueLink>, FakeError> {
        let mut found: Vec<DocumentIssueLink> = tx
            .state
            .document_links
            .iter()
            .filter(|link| link.document == document)
            .cloned()
            .collect();
        found.sort_by_key(|link| (link.made_at, link.issue));
        Ok(found)
    }

    async fn document_followers_in(
        tx: &mut Tx,
        document: DocumentId,
    ) -> Result<Vec<DocumentFollower>, FakeError> {
        let mut found: Vec<DocumentFollower> = tx
            .state
            .document_followers
            .iter()
            .filter(|follower| follower.document == document)
            .cloned()
            .collect();
        found.sort_by_key(|follower| (follower.since, follower.person));
        Ok(found)
    }

    async fn ready_made_pages_in(tx: &mut Tx) -> Result<Vec<ReadyMadePage>, FakeError> {
        let mut found = tx.state.ready_made_pages.clone();
        found.sort_by_key(|page| (page.position, page.id));
        Ok(found)
    }

    async fn ready_made_pages_made_in(tx: &mut Tx) -> Result<bool, FakeError> {
        Ok(tx.state.ready_made_pages_made.is_some())
    }

    async fn documents_of_issue(
        &self,
        issue: IssueId,
        before: Option<DocumentId>,
        skip: u64,
        limit: u64,
    ) -> Result<Vec<DocumentId>, FakeError> {
        Ok(self.read(|state| {
            let mut found: Vec<DocumentId> = state
                .document_links
                .iter()
                .filter(|link| link.issue == issue)
                .map(|link| link.document)
                .filter(|document| before.is_none_or(|before| *document < before))
                .filter(|document| {
                    state
                        .documents
                        .iter()
                        .any(|known| known.id == *document && known.deleted_at.is_none())
                })
                .collect();
            found.sort_by(|one, other| other.cmp(one));
            found.dedup();
            found
                .into_iter()
                .skip(usize::try_from(skip).unwrap_or(usize::MAX))
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .collect()
        }))
    }

    async fn links_between(
        &self,
        issue: IssueId,
        documents: Vec<DocumentId>,
    ) -> Result<Vec<DocumentIssueLink>, FakeError> {
        Ok(self.read(|state| {
            state
                .document_links
                .iter()
                .filter(|link| link.issue == issue && documents.contains(&link.document))
                .cloned()
                .collect()
        }))
    }

    async fn documents_by_ids(&self, ids: Vec<DocumentId>) -> Result<Vec<Document>, FakeError> {
        Ok(self.read(|state| {
            state
                .documents
                .iter()
                .filter(|document| ids.contains(&document.id))
                .cloned()
                .collect()
        }))
    }

    async fn issues_with_keys(
        &self,
        keys: Vec<ReadableId>,
    ) -> Result<Vec<(ReadableId, Issue)>, FakeError> {
        Ok(self.read(|state| {
            keys.into_iter()
                .filter_map(|key| {
                    let project = owner_of(state, &key.short_name)?;
                    let found = at(state, project, &key.code)?;
                    Some((key, found.issue))
                })
                .collect()
        }))
    }

    async fn set_mentioned_issues(
        tx: &mut Tx,
        document: DocumentId,
        issues: Vec<IssueId>,
        at: Timestamp,
    ) -> Result<(), FakeError> {
        tx.state.document_links.retain(|link| {
            link.document != document
                || link.kind != LinkKind::MentionedIn
                || issues.contains(&link.issue)
        });
        for issue in issues {
            Self::insert_document_link(
                tx,
                &DocumentIssueLink {
                    document,
                    issue,
                    kind: LinkKind::MentionedIn,
                    made_by: None,
                    made_at: at,
                },
            )
            .await?;
        }
        Ok(())
    }

    async fn insert_document_link(tx: &mut Tx, link: &DocumentIssueLink) -> Result<(), FakeError> {
        let there = tx.state.document_links.iter().any(|known| {
            known.document == link.document && known.issue == link.issue && known.kind == link.kind
        });
        if !there {
            tx.state.document_links.push(link.clone());
        }
        Ok(())
    }

    async fn delete_document_link(
        tx: &mut Tx,
        document: DocumentId,
        issue: IssueId,
        kind: LinkKind,
    ) -> Result<bool, FakeError> {
        let before = tx.state.document_links.len();
        tx.state.document_links.retain(|link| {
            !(link.document == document && link.issue == issue && link.kind == kind)
        });
        Ok(tx.state.document_links.len() < before)
    }

    async fn add_document_followers(
        tx: &mut Tx,
        followers: &[DocumentFollower],
    ) -> Result<(), FakeError> {
        for follower in followers {
            let there = tx.state.document_followers.iter().any(|known| {
                known.document == follower.document && known.person == follower.person
            });
            if !there {
                tx.state.document_followers.push(follower.clone());
            }
        }
        Ok(())
    }

    async fn remove_document_follower(
        tx: &mut Tx,
        document: DocumentId,
        person: UserId,
    ) -> Result<bool, FakeError> {
        let before = tx.state.document_followers.len();
        tx.state
            .document_followers
            .retain(|known| !(known.document == document && known.person == person));
        Ok(tx.state.document_followers.len() < before)
    }

    async fn insert_ready_made_page(tx: &mut Tx, page: &ReadyMadePage) -> Result<(), FakeError> {
        tx.state.ready_made_pages.push(page.clone());
        Ok(())
    }

    async fn update_ready_made_page(
        tx: &mut Tx,
        page: &ReadyMadePage,
        version: Version,
    ) -> Result<bool, FakeError> {
        let Some(stored) = tx
            .state
            .ready_made_pages
            .iter_mut()
            .find(|known| known.id == page.id && known.version == version.get())
        else {
            return Ok(false);
        };
        *stored = ReadyMadePage {
            version: next(version.get()),
            ..page.clone()
        };
        Ok(true)
    }

    async fn delete_ready_made_page(
        tx: &mut Tx,
        id: ReadyMadePageId,
        version: Version,
    ) -> Result<bool, FakeError> {
        let before = tx.state.ready_made_pages.len();
        tx.state
            .ready_made_pages
            .retain(|page| page.id != id || page.version != version.get());
        Ok(tx.state.ready_made_pages.len() < before)
    }

    async fn place_ready_made_pages(
        tx: &mut Tx,
        order: Vec<ReadyMadePageId>,
    ) -> Result<(), FakeError> {
        for (position, id) in (0_i64..).zip(order) {
            if let Some(page) = tx
                .state
                .ready_made_pages
                .iter_mut()
                .find(|page| page.id == id)
            {
                page.position = position;
            }
        }
        Ok(())
    }

    async fn mark_ready_made_pages_made(tx: &mut Tx, at: Timestamp) -> Result<(), FakeError> {
        tx.state.ready_made_pages_made = Some(at);
        Ok(())
    }
}
