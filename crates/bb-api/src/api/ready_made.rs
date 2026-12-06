//! The routes of the ready-made pages of the organization below `/api/v1/ready-made-pages`
//! (DOC-06, ADR-0051, decision 9): everybody signed in reads them (*New page* offers them); people
//! with *Change organization settings* add, rename, move and remove them, and save their text under
//! its edit lock like the text of a page. API v1 grows by these routes only (ARCH-API-FREEZE).

use axum::extract::State;
use axum::response::Response;
use bb_app::documents::{
    ChangeReadyMadePage, CreateReadyMadePage, DeleteReadyMadePage, ReadyMadePageQuery,
    ReadyMadePageView, ReadyMadePagesQuery, SaveReadyMadePage,
};
use bb_policy::{Authorized, Masked};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{
    AuthHandle, ConflictAnswer, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer,
    NotSignedInAnswer, Session, answer, answer_authorized, done,
};
use super::{body_id, path_id};
use crate::errors::{ApiError, ApiJson, ApiPath, ApiQuery};
use crate::lean::{FieldSpec, ListParams, Listed, Page};

/// The name of the list of the ready-made pages, so its cursors are their own.
const READY_MADE_LIST: &str = "ready-made-pages";

/// The fields of a ready-made page in the list: all of them by default, *New page* needs the text.
const READY_MADE_FIELDS: [FieldSpec; 7] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("record_id"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("text"),
    FieldSpec::by_default("position"),
    FieldSpec::by_default("may_change"),
    FieldSpec::by_default("version"),
];

/// A ready-made page.
#[derive(Serialize, ToSchema)]
pub(crate) struct ReadyMadePageItem {
    /// Its ID: *New page* names it as `ready_made`.
    id: String,
    /// The ID of the ready-made page as its edit lock and drafts name it, with the kind of record
    /// `ready_made_page`.
    record_id: String,
    /// What it is called.
    name: String,
    /// Its Markdown: what a page made from it starts with.
    text: String,
    /// Where it stands in the list, from 0.
    position: i64,
    /// Whether the reader may change, add and remove ready-made pages (*Change organization
    /// settings*).
    may_change: bool,
    /// Counts up with every change. A change is made on the version that was looked at.
    version: i64,
}

impl Masked for ReadyMadePageItem {}

impl From<&ReadyMadePageView> for ReadyMadePageItem {
    fn from(view: &ReadyMadePageView) -> Self {
        Self {
            id: view.id.to_string(),
            record_id: view.record.id.to_string(),
            name: view.name.clone(),
            text: view.text.clone(),
            position: view.position,
            may_change: view.may_change,
            version: view.version,
        }
    }
}

/// A ready-made page to add at the end of the list.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewReadyMadePageBody {
    /// What it is called, unique among the ready-made pages.
    name: String,
    /// Its Markdown; left out for an empty page.
    text: Option<String>,
}

/// What to change about a ready-made page: what is left out stays as it is.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChangeReadyMadePageBody {
    /// The version the person looked at.
    version: i64,
    /// A new name.
    name: Option<String>,
    /// A new place in the list, from 0.
    position: Option<i64>,
}

/// The text of a ready-made page to save under its edit lock.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SaveReadyMadePageBody {
    /// The version the person started from.
    version: i64,
    /// The token the edit lock was taken with.
    lock_token: String,
    /// The new text, in Markdown.
    text: String,
}

/// The version of the ready-made page to remove.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct VersionParams {
    /// The version the person looked at.
    version: i64,
}

/// The answer of one ready-made page.
fn page_answer(view: Authorized<ReadyMadePageView>) -> Result<Response, ApiError> {
    answer_authorized(&view.map(|view| ReadyMadePageItem::from(&view)))
}

/// The ready-made pages of the organization, in their order, each with its text, a page at a
/// time. Needs a session.
#[utoipa::path(
    get,
    path = "/api/v1/ready-made-pages",
    operation_id = "listReadyMadePages",
    tag = "documents",
    params(ListParams),
    responses((status = 200, description = "The ready-made pages.", body = Page<ReadyMadePageItem>), InvalidAnswer, NotSignedInAnswer)
)]
async fn list_ready_made_pages(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(READY_MADE_LIST);
    let pages = auth
        .api()?
        .ready_made_pages(info, ReadyMadePagesQuery { session_token })
        .await?;
    bad_cursor?;
    let limit = usize::try_from(params.limit()).unwrap_or(usize::MAX);
    let list = pages.map(|pages| {
        Listed::cut(
            pages.items.iter().map(ReadyMadePageItem::from).collect(),
            cursor.as_deref(),
            limit,
        )
    });
    let fields = params.fields_readable(&READY_MADE_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(
        READY_MADE_LIST,
        &list,
        &fields,
    )?))
}

/// Adds a ready-made page at the end of the list. Needs *Change organization settings*.
#[utoipa::path(
    post,
    path = "/api/v1/ready-made-pages",
    operation_id = "createReadyMadePage",
    tag = "documents",
    request_body = NewReadyMadePageBody,
    responses(
        (status = 200, description = "The ready-made page.", body = ReadyMadePageItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        ConflictAnswer
    )
)]
async fn create_ready_made_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiJson(body): ApiJson<NewReadyMadePageBody>,
) -> Result<Response, ApiError> {
    let made = auth
        .api()?
        .create_ready_made_page(
            info,
            CreateReadyMadePage {
                session_token,
                name: body.name,
                text: body.text,
            },
        )
        .await?;
    page_answer(made)
}

/// One ready-made page with its text. Needs a session.
#[utoipa::path(
    get,
    path = "/api/v1/ready-made-pages/{page}",
    operation_id = "getReadyMadePage",
    tag = "documents",
    params(("page" = String, Path, description = "The ID of the ready-made page.")),
    responses((status = 200, description = "The ready-made page.", body = ReadyMadePageItem), NotSignedInAnswer, NotFoundAnswer)
)]
async fn get_ready_made_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(page): ApiPath<String>,
) -> Result<Response, ApiError> {
    let found = auth
        .api()?
        .ready_made_page(
            info,
            ReadyMadePageQuery {
                session_token,
                id: page,
            },
        )
        .await?;
    page_answer(found)
}

/// Renames a ready-made page or moves it in the list. Needs *Change organization settings*.
#[utoipa::path(
    patch,
    path = "/api/v1/ready-made-pages/{page}",
    operation_id = "changeReadyMadePage",
    tag = "documents",
    params(("page" = String, Path, description = "The ID of the ready-made page.")),
    request_body = ChangeReadyMadePageBody,
    responses(
        (status = 200, description = "The ready-made page as it is now.", body = ReadyMadePageItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn change_ready_made_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(page): ApiPath<String>,
    ApiJson(body): ApiJson<ChangeReadyMadePageBody>,
) -> Result<Response, ApiError> {
    let changed = auth
        .api()?
        .change_ready_made_page(
            info,
            ChangeReadyMadePage {
                session_token,
                id: path_id(&page)?,
                version: body.version,
                name: body.name,
                position: body.position,
            },
        )
        .await?;
    page_answer(changed)
}

/// Saves the text of a ready-made page under its edit lock, as the text of a page is saved. Needs
/// *Change organization settings*.
#[utoipa::path(
    put,
    path = "/api/v1/ready-made-pages/{page}/text",
    operation_id = "saveReadyMadePage",
    tag = "documents",
    params(("page" = String, Path, description = "The ID of the ready-made page.")),
    request_body = SaveReadyMadePageBody,
    responses(
        (status = 200, description = "The ready-made page as it is now.", body = ReadyMadePageItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn save_ready_made_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(page): ApiPath<String>,
    ApiJson(body): ApiJson<SaveReadyMadePageBody>,
) -> Result<Response, ApiError> {
    let saved = auth
        .api()?
        .save_ready_made_page(
            info,
            SaveReadyMadePage {
                session_token,
                id: path_id(&page)?,
                text: body.text,
                version: body.version,
                lock_token: body_id(&body.lock_token)?,
            },
        )
        .await?;
    page_answer(saved)
}

/// Removes a ready-made page; the pages made from it stay as they are. Needs *Change organization
/// settings*.
#[utoipa::path(
    delete,
    path = "/api/v1/ready-made-pages/{page}",
    operation_id = "deleteReadyMadePage",
    tag = "documents",
    params(("page" = String, Path, description = "The ID of the ready-made page."), VersionParams),
    responses((status = 204, description = "It is removed."), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer, ConflictAnswer)
)]
async fn delete_ready_made_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(page): ApiPath<String>,
    ApiQuery(params): ApiQuery<VersionParams>,
) -> Result<Response, ApiError> {
    auth.api()?
        .delete_ready_made_page(
            info,
            DeleteReadyMadePage {
                session_token,
                id: path_id(&page)?,
                version: params.version,
            },
        )
        .await?;
    Ok(done())
}

/// The routes of the ready-made pages.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_ready_made_pages, create_ready_made_page))
        .routes(routes!(
            get_ready_made_page,
            change_ready_made_page,
            delete_ready_made_page
        ))
        .routes(routes!(save_ready_made_page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_06_the_field_table_of_the_ready_made_pages_names_the_fields_of_their_items() {
        let item = ReadyMadePageItem {
            id: String::new(),
            record_id: String::new(),
            name: String::new(),
            text: String::new(),
            position: 0,
            may_change: false,
            version: 1,
        };
        crate::lean::assert_fields_are_the_keys_of(&READY_MADE_FIELDS, &item);
    }
}
