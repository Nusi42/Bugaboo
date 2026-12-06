//! The route of *Search documents* (DOC-05, ADR-0016, amendment 2026-12-04): `GET
//! /api/v1/search/documents`, the folders and documents whose names, newest pages or file texts hold
//! the words, in one project or in every project the reader sees, and Quick search by names
//! (`names=true`). It counts against the allowance of searches like a search of issues (SEC-17), its
//! cursors are sealed for the person and the search, and a page has no total.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{FromRef, State};
use axum::response::Response;
use bb_app::documents::{DocumentHitPage, DocumentHitView, DocumentSearchQuery, FolderStep};
use bb_core::document::EntryKind;
use bb_core::document_search::FoundIn;
use bb_core::id::UserId;
use bb_policy::Masked;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::super::access_bodies::cursor_error;
use super::super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session,
    answer,
};
use super::super::projects::ProjectRef;
use super::super::search::counted;
use crate::errors::{ApiError, ApiQuery};
use crate::lean::{FieldSpec, ListParams, Listed, Page};
use crate::limits::Limits;

/// The fields of a hit: all of them by default, a hit is small.
const HIT_FIELDS: [FieldSpec; 8] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("kind"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("project"),
    FieldSpec::by_default("path"),
    FieldSpec::by_default("found_in"),
    FieldSpec::by_default("piece"),
    FieldSpec::by_default("changed_at"),
];

/// What to search for.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct DocumentSearchParams {
    /// The words; a word may end in `*` to find every word that starts with it.
    q: Option<String>,
    /// The ID or the short name of a project; left out for every project whose documents the
    /// person sees.
    project: Option<String>,
    /// `true` to look in the names only (Quick search); left out or `false` for the names, the
    /// pages and the text inside files.
    names: Option<bool>,
}

/// A folder above a hit.
#[derive(Serialize, ToSchema)]
pub(crate) struct FolderStepItem {
    /// Its address.
    id: String,
    /// What it is called.
    name: String,
}

impl From<&FolderStep> for FolderStepItem {
    fn from(step: &FolderStep) -> Self {
        Self {
            id: step.id.to_string(),
            name: step.name.clone(),
        }
    }
}

/// One folder or document that holds the words.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentHitItem {
    /// Its address: only this counts in `/p/<project>/docs/<id>/<name>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// A folder, a page or a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<EntryKind>,
    /// What it is called.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Its project.
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<ProjectRef>,
    /// The folders above it, the top first; empty at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<Vec<FolderStepItem>>,
    /// Where the first word was found: `name`, `page` or `file`.
    #[serde(skip_serializing_if = "Option::is_none")]
    found_in: Option<FoundIn>,
    /// The words around the first word, as the index keeps them (lower case, without marks).
    #[serde(skip_serializing_if = "Option::is_none")]
    piece: Option<String>,
    /// When it was changed last.
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_at: Option<String>,
}

impl Masked for DocumentHitItem {}

impl From<&DocumentHitView> for DocumentHitItem {
    fn from(hit: &DocumentHitView) -> Self {
        Self {
            id: Some(hit.id.to_string()),
            kind: Some(hit.kind),
            name: Some(hit.name.clone()),
            project: Some(ProjectRef::from(&hit.project)),
            path: Some(hit.path.iter().map(FolderStepItem::from).collect()),
            found_in: Some(hit.found_in),
            piece: Some(hit.piece.clone()),
            changed_at: Some(hit.changed_at.to_string()),
        }
    }
}

/// The name of the list a cursor is sealed for: the person and the search.
fn list_of(person: UserId, search: &DocumentSearchParams, names: bool) -> String {
    bb_app::seal::list_name(
        "search-documents",
        person,
        &[
            search.q.as_deref(),
            search.project.as_deref(),
            Some(if names { "names" } else { "everything" }),
        ],
    )
}

/// The folders and documents whose names, newest pages or the text inside their newest files hold
/// every word, in one project or in every project whose documents the person sees: names that hold
/// the words first, then the newest change. Nothing in the trash, nothing the person may not see,
/// and no total. Counts as a search.
#[utoipa::path(
    get,
    path = "/api/v1/search/documents",
    operation_id = "searchDocuments",
    tag = "documents",
    params(DocumentSearchParams, ListParams),
    responses(
        (status = 200, description = "The folders and documents found.", body = Page<DocumentHitItem>),
        InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer
    )
)]
async fn search_documents(
    State(auth): State<AuthHandle>,
    Extension(limits): Extension<Arc<Limits>>,
    Info(info): Info,
    Session(session_token): Session,
    ApiQuery(search): ApiQuery<DocumentSearchParams>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let person = counted(&auth, &limits, &info, &session_token).await?;
    let names = search.names.unwrap_or(false);
    let list = list_of(person, &search, names);
    let (cursor, bad_cursor) = params.start(&list);
    let page = auth
        .api()?
        .search_documents(
            info,
            DocumentSearchQuery {
                session_token,
                words: search.q.unwrap_or_default(),
                project: search.project,
                only_names: names,
                cursor,
                limit: params.limit(),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let listed = page.map(|page: DocumentHitPage| Listed {
        items: page.items.iter().map(DocumentHitItem::from).collect(),
        next: page.next_cursor,
    });
    let fields = params.fields_readable(&HIT_FIELDS, &listed.hidden_properties())?;
    Ok(answer(Page::of_authorized(&list, &listed, &fields)?))
}

/// The route of *Search documents*, with the allowance of searches.
pub(crate) fn routes<S>(limits: &Arc<Limits>) -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(search_documents))
        .layer(Extension(Arc::clone(limits)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_05_the_field_table_names_exactly_the_fields_of_a_hit() {
        let hit = DocumentHitItem {
            id: Some(String::new()),
            kind: Some(EntryKind::Page),
            name: Some(String::new()),
            project: Some(ProjectRef {
                id: String::new(),
                short_name: String::new(),
                name: String::new(),
            }),
            path: Some(Vec::new()),
            found_in: Some(FoundIn::Page),
            piece: Some(String::new()),
            changed_at: Some(String::new()),
        };
        crate::lean::assert_fields_are_the_keys_of(&HIT_FIELDS, &hit);
    }
}
