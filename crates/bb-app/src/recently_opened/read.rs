//! Reading *Recently opened*: each thing is shown by the rule of its own sight, so a person never
//! learns of an issue or a document they may not see (ADR-0050, decision 6).

use std::collections::BTreeMap;

use bb_core::document::Document;
use bb_core::id::{DocumentId, IssueId, ProjectId};
use bb_core::issue::Issue;
use bb_core::readable_id::ReadableId;
use bb_core::recently_opened::{Opened, OpenedKind};
use bb_policy::{Authorized, Place};

use super::types::{OpenedList, OpenedView, RecentlyOpenedQuery};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::documents::{Entry, Sights};

/// The issues and documents of the list, read together: two reads however many things there are (at most ten).
struct Found {
    issues: Vec<Issue>,
    documents: Vec<Document>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The rows of the issues and documents the list names.
    async fn found_for(&self, opened: &[Opened]) -> Result<Found, AppError> {
        let failed = |error| internal::<S>(&error);
        let issues: Vec<IssueId> = opened
            .iter()
            .filter(|each| each.kind == OpenedKind::Issue)
            .filter_map(|each| IssueId::from_bytes(each.target.to_bytes()).ok())
            .collect();
        let documents = opened
            .iter()
            .filter(|each| each.kind == OpenedKind::Document)
            .filter_map(|each| DocumentId::from_bytes(each.target.to_bytes()).ok())
            .collect();
        Ok(Found {
            issues: self.store().issues_by_ids(&issues).await.map_err(failed)?,
            documents: self
                .store()
                .documents_by_ids(documents)
                .await
                .map_err(failed)?,
        })
    }

    /// One thing the person opened, as they see it now: none when it is gone, in the trash, or
    /// they may not see it.
    async fn opened_view(
        &self,
        actor: &Actor,
        opened: &Opened,
        found: &Found,
        projects: &BTreeMap<ProjectId, String>,
        sights: &mut Sights,
    ) -> Result<Option<OpenedView>, AppError> {
        match opened.kind {
            OpenedKind::Issue => {
                let Ok(id) = IssueId::from_bytes(opened.target.to_bytes()) else {
                    return Ok(None);
                };
                let Some(row) = found.issues.iter().find(|each| each.id == id) else {
                    return Ok(None);
                };
                let Some((issue, _)) = self.seen_issue_read(actor, row.clone()).await? else {
                    return Ok(None);
                };
                let Some(short_name) = projects.get(&issue.project) else {
                    return Ok(None);
                };
                let Ok(short) = short_name.parse() else {
                    return Ok(None);
                };
                Ok(Some(OpenedView {
                    kind: opened.kind,
                    name: issue.title,
                    address: ReadableId::new(short, issue.code).to_string(),
                    short_name: short_name.clone(),
                    document: None,
                }))
            }
            OpenedKind::Document => {
                let Ok(id) = DocumentId::from_bytes(opened.target.to_bytes()) else {
                    return Ok(None);
                };
                let Some(document) = found.documents.iter().find(|each| each.id == id) else {
                    return Ok(None);
                };
                let entry = Entry::Document(document.clone());
                let Some(short_name) = projects.get(&entry.project()) else {
                    return Ok(None);
                };
                if !self.sees_entry(actor, sights, &entry).await? {
                    return Ok(None);
                }
                Ok(Some(OpenedView {
                    kind: opened.kind,
                    name: document.name.clone(),
                    address: document.address.to_string(),
                    short_name: short_name.clone(),
                    document: Some(document.kind),
                }))
            }
        }
    }
}

/// What the person opened last and may still see, the newest first.
///
/// # Errors
/// `auth.access-key-not-allowed` for an access key: the list is the person's own.
pub async fn recently_opened<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RecentlyOpenedQuery,
) -> Result<Authorized<OpenedList>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let opened = ctx
        .store()
        .opened_by(actor.person.id)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let reaching = ctx.reaching(&actor).await?;
    let projects: BTreeMap<ProjectId, String> = reaching
        .shown
        .everything()
        .into_iter()
        .map(|project| (project.id, project.short_name.as_str().to_owned()))
        .collect();
    let found = ctx.found_for(&opened).await?;
    let mut sights = Sights::default();
    let mut items = Vec::with_capacity(opened.len());
    for each in &opened {
        if let Some(view) = ctx
            .opened_view(&actor, each, &found, &projects, &mut sights)
            .await?
        {
            items.push(view);
        }
    }
    let organization = ctx.evaluation_of(&actor, Place::Organization).await?;
    Ok(organization.authorize(OpenedList { items }))
}
