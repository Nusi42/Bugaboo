//! The route of the trash of a project's documents (DOC-08, ADR-0051, decision 11): what was
//! deleted on its own, newest first, with who put it there and when. A folder or document is taken
//! out again by the route that restores it.

use axum::extract::State;
use axum::response::Response;
use bb_app::documents::{TrashPage, TrashQuery};
use bb_policy::Masked;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::super::access_bodies::cursor_error;
use super::super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session,
    answer_authorized,
};
use super::items::{DocumentTrashedItem, TRASH_LIST, TRASHED_FIELDS};
use crate::errors::{ApiError, ApiPath, ApiQuery};
use crate::lean::{ListParams, Listed, Page};

/// A page of the trash with how long the trash holds what it lists and how long the project keeps its documents.
#[derive(Serialize, ToSchema)]
struct TrashListBody<T> {
    #[serde(flatten)]
    page: Page<T>,
    /// The days the trash holds a deleted folder or document before it leaves this list.
    trash_days: i64,
    /// The years the project keeps its documents, the trash included, only when that is longer than the
    /// trash lists them: its own period where it is longer than the organization's.
    #[serde(skip_serializing_if = "Option::is_none")]
    kept_years: Option<i64>,
}

impl<T> Masked for TrashListBody<T> {}

/// The folders and documents in the trash of the project that the reader sees, the newest first,
/// each with who put it there and when. What went in with a folder is not listed: it comes back
/// with the folder. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/trash",
    operation_id = "listDocumentsTrash",
    tag = "documents",
    params(("project" = String, Path, description = "The ID or the short name of the project."), ListParams),
    responses((status = 200, description = "What is in the trash.", body = TrashListBody<DocumentTrashedItem>), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn list_documents_trash(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(project): ApiPath<String>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(TRASH_LIST);
    let page = auth
        .api()?
        .documents_trash(
            info,
            TrashQuery {
                session_token,
                project,
                cursor,
                limit: params.limit(),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let mut periods = (0, None);
    let list = page.map(|page: TrashPage| {
        periods = (page.trash_days, page.kept_years);
        Listed {
            items: page.items.iter().map(DocumentTrashedItem::from).collect(),
            next: page.next_cursor,
        }
    });
    let fields = params.fields_readable(&TRASHED_FIELDS, &list.hidden_properties())?;
    let items = Page::of_authorized(TRASH_LIST, &list, &fields)?;
    answer_authorized(&list.map(|_| TrashListBody {
        page: items,
        trash_days: periods.0,
        kept_years: periods.1,
    }))
}

/// The route of the trash.
pub(super) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new().routes(routes!(list_documents_trash))
}
