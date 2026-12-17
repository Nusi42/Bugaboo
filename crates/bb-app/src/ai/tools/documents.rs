//! The tools of documents (DOC-09, ADR-0013, amendment 2026-12-04): `search_documents` and
//! `get_document` read, `create_page` makes a new page after its preview.
//!
//! Each runs the read or the change of `documents` that exists, as the actor. The call reads for AI
//! (`Ctx::read_for_ai`), so the one rule of sight of documents leaves out a restricted folder kept
//! from AI and every document of a project kept from AI, whoever calls: the assistant with the
//! person's session as much as an AI app or an agent. What a document holds is text people wrote:
//! it reaches the model only inside a fence, and a text longer than [`DOCUMENT_TEXT_CHARS_MAX`] is
//! cut. No tool changes, moves, locks or deletes a document that exists, except that *Undo my run*
//! takes a page its own run made back into the trash.

use bb_core::ErrorCode;
use bb_core::ai::{DOCUMENT_HITS_MAX, DOCUMENT_TEXT_CHARS_MAX};
use bb_core::app_paths;
use bb_core::document::EntryKind;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::call::Saved;
use super::inputs::{CreatePageInput, GetDocumentInput, SearchDocumentsInput};
use super::preview::proposer;
use super::read::masked;
use super::registry::{Boxed, Run};
use crate::ai::context::{AuthorKind, Part};
use crate::auth::{AppError, AuthStore, Ctx};
use crate::documents::{
    CreateDocument, DocumentSearchQuery, create_document, member, search_documents,
};

/// The name of the part of a document `get_document` read: the assistant names the documents it
/// read by these parts.
const DOCUMENT_PART: &str = "document";
/// The name of the part of a hit of `search_documents`.
const HIT_PART: &str = "document_hit";
/// The name of the part with the text of a document.
const TEXT_PART: &str = "text";

/// The text the model is given: at most [`DOCUMENT_TEXT_CHARS_MAX`] characters, and whether it was
/// cut.
fn within_size(text: &str) -> (String, bool) {
    match text.char_indices().nth(DOCUMENT_TEXT_CHARS_MAX) {
        Some((end, _)) => (text[..end].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The full address of the page of a document, which the reader may open.
    fn document_address(&self, short_name: &str, address: &str) -> String {
        self.app_address(&app_paths::document(short_name, address))
    }

    /// `search_documents`: *Search documents* for the person, at most [`DOCUMENT_HITS_MAX`] pages
    /// and files with the words around the first word found.
    async fn tool_search_documents(
        &self,
        run: &Run<'_>,
        input: SearchDocumentsInput,
    ) -> Result<Vec<Part>, AppError> {
        let page = search_documents(
            self,
            DocumentSearchQuery {
                session_token: run.token.to_owned(),
                words: input.words,
                project: input.project,
                only_names: false,
                cursor: None,
                limit: DOCUMENT_HITS_MAX,
            },
        )
        .await?;
        let value = masked(&page)?;
        let mut parts = Vec::new();
        for hit in value
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            // A folder holds no text to answer from; its documents are hits of their own.
            if hit.get("kind").and_then(Value::as_str) == Some(EntryKind::Folder.code()) {
                continue;
            }
            let short_name = hit["project"]["short_name"].as_str().unwrap_or_default();
            let id = hit["id"].as_str().unwrap_or_default();
            let path: Vec<Value> = hit["path"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|step| step["name"].clone())
                .collect();
            parts.push(Part {
                name: HIT_PART,
                value: json!({
                    "id": id,
                    "kind": hit["kind"],
                    "name": hit["name"],
                    "project": { "short_name": short_name },
                    "folders": path,
                    "found_in_document": hit["found_in"],
                    "piece": hit["piece"],
                    "page_address": self.document_address(short_name, id),
                }),
                author: AuthorKind::Member,
                project: hit["project"]["id"]
                    .as_str()
                    .and_then(|text| text.parse().ok()),
            });
        }
        Ok(parts)
    }

    /// `get_document`: the newest version of a page or a file, or one by its number, with its
    /// text cut at the named size.
    async fn tool_get_document(
        &self,
        run: &Run<'_>,
        input: &GetDocumentInput,
    ) -> Result<Vec<Part>, AppError> {
        let read = self
            .document_read(run.actor, (&input.project, &input.document), input.version)
            .await?;
        let short_name = read.project.short_name.to_string();
        let address = read.document.address.to_string();
        let (text, cut) = read
            .text
            .as_deref()
            .map(within_size)
            .map_or((None, false), |(text, cut)| (Some(text), cut));
        let mut value = json!({
            "id": address,
            "kind": read.document.kind.code(),
            "name": read.document.name,
            "project": { "short_name": short_name },
            "version": read.version.number,
            "saved_at": read.version.saved_at,
            "note": read.version.note,
            "page_address": self.document_address(&short_name, &address),
            "text_cut": cut,
        });
        if let Some(file) = &read.file {
            value["file"] = json!({
                "name": read.version.file_name,
                "media_type": file.media_type.as_str(),
                "size": file.size,
                "text_read": text.is_some(),
            });
        }
        let project = Some(read.project.id);
        let author = self
            .author_kind(read.version.author, read.project.id)
            .await?;
        let mut parts = vec![Part {
            name: DOCUMENT_PART,
            value,
            author,
            project,
        }];
        parts.extend(text.map(|text| Part {
            name: TEXT_PART,
            value: Value::String(text),
            author,
            project,
        }));
        Ok(parts)
    }

    /// For an agent, the project of the issue it names, after its running attempt there was
    /// found: the page belongs to that run (ADR-0029, decision 7), and to no other project. None
    /// for a person, who makes a page in any project they may change documents in.
    ///
    /// # Errors
    /// `request.invalid` for an agent that names no issue; `access.forbidden` for an issue that was
    /// not handed to it or that it has no running attempt on.
    async fn project_of_agent_run(
        &self,
        run: &Run<'_>,
        issue: Option<&str>,
    ) -> Result<Option<bb_core::id::ProjectId>, AppError> {
        if run.actor.agent_at_work().is_none() {
            return Ok(None);
        }
        let address = issue.ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
        let issue = self.agent_issue_in_reach(run, address).await?;
        self.ensure_agent_runs_on(run.actor, issue.id).await?;
        Ok(Some(issue.project))
    }

    /// The change `create_page` asks for, as the person's own request of a new page.
    async fn create_page_request(
        &self,
        run: &Run<'_>,
        input: CreatePageInput,
    ) -> Result<CreateDocument, AppError> {
        let ready_made = match input.ready_made.as_deref() {
            Some(name) => Some(self.ready_made_named(name).await?),
            None => None,
        };
        Ok(CreateDocument {
            session_token: run.token.to_owned(),
            project: input.project,
            kind: EntryKind::Page,
            name: input.title,
            folder: input.folder,
            text: input.text,
            note: None,
            ready_made,
        })
    }

    /// The preview of `create_page`: the use case's own plan, shown as the project, the folder, the
    /// title and the text of the page, without making anything.
    async fn preview_page(&self, run: &Run<'_>) -> Result<(Vec<Part>, CreateDocument), AppError> {
        let input: CreatePageInput = run.input()?;
        // An agent makes a page only in the project of its run, judged before anything of the
        // page is planned.
        if let Some(of_run) = self
            .project_of_agent_run(run, input.issue.as_deref())
            .await?
        {
            let asked = self.find_project(&input.project).await?;
            if asked.is_none_or(|found| found.project.id != of_run) {
                return Err(AppError::Refused(ErrorCode::Forbidden));
            }
        }
        let own_text = input.text.is_some();
        let request = self.create_page_request(run, input).await?;
        let planned = self.preview_create_document(run.actor, &request).await?;
        let by = proposer(run.caller);
        let project = Some(planned.project.id);
        let mut parts = vec![Part {
            name: "new_page",
            value: json!({ "short_name": planned.project.short_name.to_string() }),
            author: AuthorKind::Member,
            project,
        }];
        // The folder by its name, which people wrote and is fenced as theirs; then the title and
        // the text the AI proposes.
        let folder = planned
            .folder
            .as_ref()
            .map(|folder| (member::FOLDER, json!(folder.name), AuthorKind::Member));
        // The name as it will be kept (cleaned), and a text copied from a ready-made page is a
        // member's text, fenced as such.
        let text_by = if own_text { by } else { AuthorKind::Member };
        let asked = [
            (member::NAME, json!(planned.name()), by),
            (member::TEXT, json!(planned.text()), text_by),
        ];
        for (field, after, author) in folder.into_iter().chain(asked) {
            parts.push(Part {
                name: "would_change",
                value: json!({ "field": field }),
                author: by,
                project: None,
            });
            parts.push(Part {
                name: "after",
                value: after,
                author,
                project,
            });
        }
        Ok((parts, request))
    }
}

/// `search_documents`.
pub(super) fn search<'a, S: AuthStore>(
    ctx: &'a Ctx<'_, S>,
    run: Run<'a>,
) -> Boxed<'a, Result<Vec<Part>, AppError>> {
    Box::pin(async move { ctx.tool_search_documents(&run, run.input()?).await })
}

/// `get_document`.
pub(super) fn get<'a, S: AuthStore>(
    ctx: &'a Ctx<'_, S>,
    run: Run<'a>,
) -> Boxed<'a, Result<Vec<Part>, AppError>> {
    Box::pin(async move { ctx.tool_get_document(&run, &run.input()?).await })
}

/// `create_page`, asked about: what would be made, and nothing made.
pub(super) fn preview_create_page<'a, S: AuthStore>(
    ctx: &'a Ctx<'_, S>,
    run: Run<'a>,
) -> Boxed<'a, Result<Vec<Part>, AppError>> {
    Box::pin(async move { Ok(ctx.preview_page(&run).await?.0) })
}

/// `create_page`: the preview made again now, then the page made by the use case of a new page, as
/// the person, through the channel of the caller, which marks it (COMP-09).
pub(super) fn apply_create_page<'a, S: AuthStore>(
    ctx: &'a Ctx<'_, S>,
    run: Run<'a>,
) -> Boxed<'a, Result<Vec<Part>, AppError>> {
    Box::pin(async move {
        let (mut shown, request) = ctx.preview_page(&run).await?;
        let made = masked(&create_document(ctx, request).await?)?;
        let short_name = made["project"]["short_name"].as_str().unwrap_or_default();
        let address = made["id"]
            .as_str()
            .ok_or_else(|| AppError::Internal("a new page without its address".to_owned()))?;
        shown.push(
            Saved::NewPage {
                address: ctx.document_address(short_name, address),
            }
            .part(),
        );
        Ok(shown)
    })
}

/// A document a tool read, as the answer of the assistant names it: a link the reader may open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerDocument {
    /// What it is called.
    pub name: String,
    /// The full address of its page.
    pub address: String,
}

/// The documents `get_document` read, from the parts of an answer.
pub(super) fn documents_read(parts: &[Part]) -> Vec<AnswerDocument> {
    parts
        .iter()
        .filter(|part| part.name == DOCUMENT_PART)
        .filter_map(|part| {
            Some(AnswerDocument {
                name: part.value.get("name")?.as_str()?.to_owned(),
                address: part.value.get("page_address")?.as_str()?.to_owned(),
            })
        })
        .collect()
}
