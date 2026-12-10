//! The links between documents and issues (DOC-04, ADR-0051, decision 8), and the chips of a page.
//!
//! - ***Mentioned in*** is worked out from the newest version of a page when it is saved: the
//!   issues it names, each once, at most `MENTIONED_ISSUES_MAX`, become its links of that kind, and
//!   the links of the issues it stops naming go (`mentioned_issues_of`).
//! - **By hand**, *Link a document* and *Link an issue* make the same link: by a person who may
//!   change the document (*Change documents*) or the issue, and who sees both.
//! - **Sight of both ends.** The *Related issues* of a page list only the issues the reader sees
//!   (the one rule of the lines, `relations/lines.rs`), the *Documents* of an issue only the
//!   documents the reader sees (the one rule of documents, `place.rs`); neither counts the others.
//!   A document in the trash shows its links to nobody, and they come back with its restore.
//! - **Chips** of a page are resolved for each reader in one read for the page (PERF-N1).

use std::collections::hash_map::Entry as Slot;
use std::collections::{BTreeMap, HashMap};

use bb_core::ErrorCode;
use bb_core::document::Document;
use bb_core::document::links::{
    DocumentIssueLink, LINKS_BY_HAND_MAX, LinkKind, MENTIONED_ISSUES_MAX, mentioned_issues,
};
use bb_core::document_restriction::DocumentSight;
use bb_core::event::RecordKind;
use bb_core::id::{DocumentId, IssueId, ProjectId};
use bb_core::issue::Issue;
use bb_core::paging::SkipCursor;
use bb_core::readable_id::ReadableId;
use bb_markdown::{Options, TokenKind, render};
use bb_policy::{Authorized, Masked, Permission};
use serde::Serialize;
use serde_json::json;

use super::place::not_found;
use super::types::{DocumentLine, PageView};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, Done, by, entity, internal};
use crate::projects::{ProjectRef, Why};
use crate::relations::IssueLine;
use crate::walk::{Walk, fill_past_hidden};

/// The names of the members of the event of a link by hand: defined once, here.
pub(crate) mod member {
    /// The issue a document is linked to by hand, or unlinked from.
    pub(crate) const LINKED_ISSUE: &str = "linked-issue";
}

/// Ask for the issues a document is linked to (*Related issues*).
pub struct DocumentIssuesQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
}

/// Ask for the documents an issue is linked to (its *Documents*).
pub struct IssueDocumentsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// Where the page starts: the `next_cursor` of the page before.
    pub cursor: Option<String>,
    /// How many documents the page looks at, at most; the usual size when none.
    pub limit: Option<u32>,
}

/// Link a document and an issue by hand (*Link a document*, *Link an issue*), or take that link
/// away.
pub struct LinkDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project of the document, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
}

/// One issue a document is linked to, as the reader sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RelatedIssue {
    /// The issue.
    pub issue: IssueLine,
    /// How they are linked: the page names it, a person linked them, or both.
    pub kinds: Vec<LinkKind>,
}

/// The *Related issues* of a document: only the issues the reader sees, and no count of others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RelatedIssues {
    /// The issues, in the order they were linked.
    pub items: Vec<RelatedIssue>,
}

impl Masked for RelatedIssues {}

/// One document an issue is linked to, as the reader sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LinkedDocument {
    /// The document.
    pub document: DocumentLine,
    /// How they are linked.
    pub kinds: Vec<LinkKind>,
}

/// A page of the *Documents* of an issue: only the documents the reader may see, newest first, and
/// no count of others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IssueDocuments {
    /// The documents, newest first.
    pub items: Vec<LinkedDocument>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
}

impl Masked for IssueDocuments {}

/// The kinds of the links of each issue or document, in the order the first link of each came.
fn kinds_by<K: Copy + Eq>(
    links: &[DocumentIssueLink],
    key: impl Fn(&DocumentIssueLink) -> K,
) -> Vec<(K, Vec<LinkKind>)> {
    let mut grouped: Vec<(K, Vec<LinkKind>)> = Vec::new();
    for link in links {
        match grouped.iter_mut().find(|(known, _)| *known == key(link)) {
            Some((_, kinds)) => {
                if !kinds.contains(&link.kind) {
                    kinds.push(link.kind);
                }
            }
            None => grouped.push((key(link), vec![link.kind])),
        }
    }
    for (_, kinds) in &mut grouped {
        kinds.sort_by_key(|kind| kind.code());
    }
    grouped
}

/// The readable IDs a Markdown text names, each once, in the order they first come, at most as many
/// as a page is linked to: the rest are not looked up.
fn keys_named(text: &str) -> Vec<(String, ReadableId)> {
    let mut keys: Vec<(String, ReadableId)> = Vec::new();
    for token in render(text, &Options::default())
        .tokens
        .iter()
        .filter(|token| token.kind == TokenKind::IssueId)
    {
        let written = &text[token.start..token.end];
        if keys.iter().any(|(known, _)| known == written) {
            continue;
        }
        if keys.len() == MENTIONED_ISSUES_MAX {
            break;
        }
        if let Ok(key) = written.parse::<ReadableId>() {
            keys.push((written.to_owned(), key));
        }
    }
    keys
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What a link by hand names when the person may make or take it: the document (not in the
    /// trash) and the issue, both seen, and the right to change one of them.
    async fn link_ends(
        &self,
        actor: &Actor,
        input: &LinkDocument,
    ) -> Result<(Document, Issue), AppError> {
        let reached = match self.documents_of(actor, &input.project, None).await {
            // A record of a project the person does not see is not there for them, as an issue they
            // do not see; in a project they see, the missing permission is named.
            Err(AppError::Refused(ErrorCode::Forbidden)) => {
                return Err(if self.sees_project_named(actor, &input.project).await? {
                    ErrorCode::Forbidden.into()
                } else {
                    not_found()
                });
            }
            found => found?,
        };
        // As for every change of documents, after the project is seen: one that is not seen is
        // not there for the agent either.
        self.refuse_agent_change(actor)?;
        let document = self
            .document_named(&reached.seen.sight, &input.document)
            .await?;
        let (issue, on_issue) = self.visible_issue(actor, &input.issue).await?;
        let may = reached.seen.held.allows(Permission::ChangeDocuments)
            || on_issue.allows(on_issue.permission_to_change_issue(issue.reported_by));
        if !may {
            return Err(ErrorCode::Forbidden.into());
        }
        Ok((document, issue))
    }

    /// The lines of these documents, in their order: none for one whose project is gone. The
    /// projects are read once for all of them, however many projects they are in (PERF-N1).
    pub(crate) async fn document_lines(
        &self,
        documents: &[Document],
    ) -> Result<Vec<Option<DocumentLine>>, AppError> {
        if documents.is_empty() {
            return Ok(Vec::new());
        }
        let projects: BTreeMap<ProjectId, ProjectRef> = self
            .store()
            .project_tree()
            .await
            .map_err(|error| internal::<S>(&error))?
            .iter()
            .filter(|project| {
                documents
                    .iter()
                    .any(|document| document.project == project.id)
            })
            .map(|project| (project.id, ProjectRef::from(project)))
            .collect();
        Ok(documents
            .iter()
            .map(|document| {
                projects.get(&document.project).map(|project| DocumentLine {
                    project: project.clone(),
                    id: document.address.clone(),
                    kind: document.kind,
                    name: document.name.clone(),
                })
            })
            .collect())
    }

    /// The issues a text names, each once in the order it first names them, by what was written.
    /// One read for the whole text, however many it names (PERF-N1).
    async fn issues_named_in(&self, text: &str) -> Result<Vec<(String, Issue)>, AppError> {
        let keys = keys_named(text);
        let found = self
            .store()
            .issues_with_keys(keys.iter().map(|(_, key)| key.clone()).collect())
            .await
            .map_err(|error| internal::<S>(&error))?;
        Ok(keys
            .into_iter()
            .filter_map(|(written, key)| {
                found
                    .iter()
                    .find(|(named, _)| *named == key)
                    .map(|(_, issue)| (written, issue.clone()))
            })
            .collect())
    }

    /// The issues a page with this text is linked to by naming them (*Mentioned in*): whoever
    /// wrote it, the link tells only people who see both ends.
    pub(crate) async fn mentioned_issues_of(&self, text: &str) -> Result<Vec<IssueId>, AppError> {
        let named: Vec<IssueId> = self
            .issues_named_in(text)
            .await?
            .iter()
            .map(|(_, issue)| issue.id)
            .collect();
        Ok(mentioned_issues(&named))
    }

    /// The text of a page as `actor` reads it: the HTML rendered by `bb-markdown` with the
    /// organization's image hosts, where an issue ID is a chip by the one rule of chips
    /// (`chips.rs`) and plain text otherwise, with the line (status and title) of each issue that
    /// is a chip. A mention stays text: the page names nobody to a reader through its HTML.
    pub(crate) async fn page_view(&self, actor: &Actor, text: &str) -> Result<PageView, AppError> {
        let image_hosts = self.image_hosts().await?;
        let first = render(text, &Options::default());
        let chips = self.issue_chips(actor, text, &first.tokens).await?;
        let mut plain = chips.plain;
        plain.extend(
            first
                .tokens
                .iter()
                .enumerate()
                .filter(|(_, token)| token.kind == TokenKind::Mention)
                .map(|(index, _)| index),
        );
        plain.sort_unstable();
        let html = render(
            text,
            &Options {
                image_hosts,
                plain_tokens: plain,
                ..Options::default()
            },
        )
        .html;
        Ok(PageView {
            text: text.to_owned(),
            html,
            issues: chips.lines,
        })
    }
}

/// The issues a document is linked to (*Related issues*), each the reader sees, with how they are
/// linked. A document in the trash shows none.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names no
/// document, `access.forbidden` without *See documents*.
pub async fn document_issues<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DocumentIssuesQuery,
) -> Result<Authorized<RelatedIssues>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let reached = ctx.documents_of(&actor, &input.project, None).await?;
    let held = reached.seen.held;
    let super::place::Entry::Document(document) =
        ctx.entry_at(&reached.seen.sight, &input.document).await?
    else {
        return Err(not_found());
    };
    if document.deleted_at.is_some() {
        return Ok(held.authorize(RelatedIssues { items: Vec::new() }));
    }
    let links = ctx
        .store()
        .links_of_document(document.id)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let grouped = kinds_by(&links, |link| link.issue);
    let ids: Vec<IssueId> = grouped.iter().map(|(issue, _)| *issue).collect();
    let issues = ctx.issues_named(&ids).await?;
    let mut maker = ctx.line_maker().await?;
    let mut items = Vec::with_capacity(grouped.len());
    for (id, kinds) in grouped {
        let Some(issue) = issues.iter().find(|issue| issue.id == id) else {
            continue;
        };
        if let Some(line) = ctx.line_of(&actor, &mut maker, issue).await? {
            items.push(RelatedIssue { issue: line, kinds });
        }
    }
    Ok(held.authorize(RelatedIssues { items }))
}

/// The documents of an issue as a reader walks them with [`fill_past_hidden`]: newest first, each
/// only when the reader sees it, with each project judged once for the request.
struct IssueDocumentsWalk<'a, 'c, S: AuthStore> {
    ctx: &'a Ctx<'c, S>,
    actor: &'a Actor,
    issue: IssueId,
    /// What the reader sees of the documents of each project met so far.
    sights: HashMap<ProjectId, Option<DocumentSight>>,
}

impl<S: AuthStore> Walk for IssueDocumentsWalk<'_, '_, S> {
    /// A document by its ID, and the document when it is still there: one deleted for good
    /// between the two reads is no row of the page, and does not end the walk early.
    type Row = (DocumentId, Option<Document>);
    type Key = DocumentId;

    async fn fetch(
        &mut self,
        after: Option<&DocumentId>,
        skip: u64,
        limit: u64,
    ) -> Result<Vec<(DocumentId, Option<Document>)>, AppError> {
        let failed = |error| internal::<S>(&error);
        let ids = self
            .ctx
            .store()
            .documents_of_issue(self.issue, after.copied(), skip, limit)
            .await
            .map_err(failed)?;
        let mut found = self
            .ctx
            .store()
            .documents_by_ids(ids.clone())
            .await
            .map_err(failed)?;
        Ok(ids
            .into_iter()
            .map(|id| {
                let at = found.iter().position(|document| document.id == id);
                (id, at.map(|at| found.swap_remove(at)))
            })
            .collect())
    }

    async fn keeps(
        &mut self,
        (_, document): &(DocumentId, Option<Document>),
    ) -> Result<bool, AppError> {
        let Some(document) = document else {
            return Ok(false);
        };
        let sight = match self.sights.entry(document.project) {
            Slot::Occupied(known) => known.into_mut(),
            Slot::Vacant(free) => free.insert(
                self.ctx
                    .sight_of_actor(self.actor, document.project)
                    .await?,
            ),
        };
        Ok(sight
            .as_ref()
            .is_some_and(|sight| sight.sees_document(document)))
    }

    fn costly_rows(&self) -> bool {
        true
    }

    fn key_of((id, _): &(DocumentId, Option<Document>)) -> Result<DocumentId, AppError> {
        Ok(*id)
    }
}

/// The documents an issue is linked to (its *Documents*), each the reader may see and that is not
/// in the trash, with how they are linked, newest first, a page at a time. The walk goes past the
/// documents the reader does not see until the page is full, the documents run out or it has
/// looked at as many as a request may; it says nothing of those it left out, and its cursor never
/// names one (see [`SkipCursor`]).
///
/// # Errors
/// `resource.not-found` for an issue that does not exist, is in the trash or that the person may
/// not see, `request.invalid` for a cursor that is none.
pub async fn issue_documents<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: IssueDocumentsQuery,
) -> Result<Authorized<IssueDocuments>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (issue, held) = ctx.visible_issue(&actor, &input.issue).await?;
    let start = SkipCursor::read(input.cursor.as_deref())
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let len = usize::try_from(bb_core::paging::page_size(input.limit)).unwrap_or(1);
    let mut walk = IssueDocumentsWalk {
        ctx,
        actor: &actor,
        issue: issue.id,
        sights: HashMap::new(),
    };
    let filled = fill_past_hidden(&mut walk, &start, len).await?;
    let shown: Vec<Document> = filled
        .rows
        .into_iter()
        .filter_map(|(_, document)| document)
        .collect();
    let links = ctx
        .store()
        .links_between(issue.id, shown.iter().map(|document| document.id).collect())
        .await
        .map_err(|error| internal::<S>(&error))?;
    let shown_lines = ctx.document_lines(&shown).await?;
    let items = shown
        .iter()
        .zip(shown_lines)
        .filter_map(|(document, line)| {
            let mut kinds: Vec<LinkKind> = links
                .iter()
                .filter(|link| link.document == document.id)
                .map(|link| link.kind)
                .collect();
            kinds.sort_by_key(|kind| kind.code());
            kinds.dedup();
            Some(LinkedDocument {
                document: line?,
                kinds,
            })
        })
        .collect();
    Ok(held.authorize(IssueDocuments {
        items,
        next_cursor: filled.next.as_ref().map(SkipCursor::write),
    }))
}

/// Links a document and an issue by hand (*Link a document* on an issue, *Link an issue* on a
/// document). A link by hand that is there already changes nothing and writes no event.
///
/// # Errors
/// `resource.not-found` for a document or an issue the person does not see (or that is in the
/// trash), `access.forbidden` without the right to change the document or the issue,
/// `limit.reached` past the most links by hand of a document.
pub async fn link_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: LinkDocument,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (document, issue) = ctx.link_ends(&actor, &input).await?;
    let link = DocumentIssueLink {
        document: document.id,
        issue: issue.id,
        kind: LinkKind::ByHand,
        made_by: Some(actor.person.id),
        made_at: ctx.now(),
    };
    let (project, maker) = (document.project, ctx.event_maker(by(actor.person.id)));
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_changes(&[], move |transaction| {
            Box::pin(async move {
                // Judged after the lock of the project's documents, on what is stored: two links
                // at once neither pass the limit together nor make the same link twice.
                S::lock_documents(transaction, project).await?;
                let links = S::links_of_document_in(transaction, link.document).await?;
                let by_hand = || links.iter().filter(|known| known.kind == LinkKind::ByHand);
                if by_hand().any(|known| known.issue == link.issue) {
                    return Ok(());
                }
                if by_hand().count() >= LINKS_BY_HAND_MAX {
                    return Err(stopped.stop::<S>(ErrorCode::LimitReached));
                }
                let event = maker
                    .create(
                        entity(RecordKind::Document, link.document),
                        vec![crate::auth::set_to(
                            member::LINKED_ISSUE,
                            json!(link.issue.to_string()),
                        )],
                    )
                    .map_err(|_| S::aborted())?;
                S::insert_document_link(transaction, &link).await?;
                S::append_follow_up_event(transaction, &event).await
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error))?;
    Ok(Done)
}

/// Takes a link by hand between a document and an issue away. A link of *Mentioned in* stays: it
/// goes when the page stops naming the issue. No link by hand changes nothing.
///
/// # Errors
/// As for [`link_document`], without the limit.
pub async fn unlink_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: LinkDocument,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (document, issue) = ctx.link_ends(&actor, &input).await?;
    let linked = ctx
        .store()
        .links_of_document(document.id)
        .await
        .map_err(|error| internal::<S>(&error))?
        .iter()
        .any(|link| link.issue == issue.id && link.kind == LinkKind::ByHand);
    if !linked {
        return Ok(Done);
    }
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Document, document.id),
        vec![bb_core::event::FieldChange {
            field: member::LINKED_ISSUE.to_owned(),
            before: Some(json!(issue.id.to_string())),
            after: None,
        }],
    )?;
    let (document, issue) = (document.id, issue.id);
    let why = Why::default();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::delete_document_link(transaction, document, issue, LinkKind::ByHand)
                    .await
                    .map(|_| ())
            })
        })
        .await
        .map_err(|error| why.answer::<S>(&error, ErrorCode::NotFound))?;
    Ok(Done)
}
