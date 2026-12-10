//! *Recently opened* of a person (CFG-03, ADR-0050, decision 6): `/api/v1/me/recently-opened`.
//!
//! The list is the person's own: only a session reaches these routes, never an access key. It holds
//! only what the person may still see; what they may not is left out with no word and no count.

use axum::extract::State;
use axum::response::Response;
use bb_app::recently_opened::{NoteOpenedQuery, OpenedList, RecentlyOpenedQuery};
use bb_core::document::EntryKind;
use bb_core::recently_opened::OpenedKind;
use bb_policy::Masked;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{
    AuthHandle, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session, answer_authorized,
    done,
};
use crate::errors::{ApiError, ApiJson};

/// One thing the person opened.
#[derive(Serialize, ToSchema)]
pub(crate) struct OpenedItem {
    /// An issue or a document.
    kind: OpenedKind,
    /// The title of the issue, or the name of the document.
    name: String,
    /// The key of the issue (`WEB-12`), or the address of the document in its project.
    id: String,
    /// The short name of the project the issue or document is in.
    short_name: String,
    /// A page or a file, for a document.
    #[serde(skip_serializing_if = "Option::is_none")]
    document: Option<EntryKind>,
}

/// What the person opened last and may still see, the newest first.
#[derive(Serialize, ToSchema)]
pub(crate) struct OpenedListBody {
    /// The things, the newest first.
    items: Vec<OpenedItem>,
}

impl Masked for OpenedListBody {}

impl From<OpenedList> for OpenedListBody {
    fn from(list: OpenedList) -> Self {
        Self {
            items: list
                .items
                .into_iter()
                .map(|view| OpenedItem {
                    kind: view.kind,
                    name: view.name,
                    id: view.address,
                    short_name: view.short_name,
                    document: view.document,
                })
                .collect(),
        }
    }
}

/// What the person opened.
#[derive(Deserialize, ToSchema)]
pub(crate) struct OpenedBody {
    /// An issue or a document.
    kind: OpenedKind,
    /// The key of the issue, or the address of the document in its project.
    target: String,
    /// The project of a document, by its short name or ID; left out for an issue.
    #[serde(default)]
    project: Option<String>,
}

/// What the person opened last and may still see, the newest first, at most ten.
#[utoipa::path(
    get,
    path = "/api/v1/me/recently-opened",
    operation_id = "listRecentlyOpened",
    tag = "recently-opened",
    responses((status = 200, description = "The things.", body = OpenedListBody), NotSignedInAnswer)
)]
async fn list_recently_opened(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let list = auth
        .api()?
        .recently_opened(info, RecentlyOpenedQuery { session_token })
        .await?;
    answer_authorized(&list.map(OpenedListBody::from))
}

/// Records that the person opened an issue or a document they see. Opening it again moves it to the
/// front; what is not there or not seen is answered as not found and nothing is recorded.
#[utoipa::path(
    put,
    path = "/api/v1/me/recently-opened",
    operation_id = "openRecently",
    tag = "recently-opened",
    request_body = OpenedBody,
    responses(
        (status = 204, description = "It is the newest of the list."),
        InvalidAnswer,
        NotSignedInAnswer,
        NotFoundAnswer
    )
)]
async fn open_recently(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    body: Result<ApiJson<OpenedBody>, ApiError>,
) -> Result<Response, ApiError> {
    let ApiJson(body) = auth.after_who_asks(&info, &session_token, body).await?;
    auth.api()?
        .open_item(
            info,
            NoteOpenedQuery {
                session_token,
                kind: body.kind,
                target: body.target,
                project: body.project,
            },
        )
        .await?;
    Ok(done())
}

/// The routes of *Recently opened*.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new().routes(routes!(list_recently_opened, open_recently))
}
