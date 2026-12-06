//! The routes of the links between documents and issues and of following a document (DOC-04,
//! ISS-07, ADR-0051, decisions 8 and 12): a document's *Related issues*, an issue's *Documents*,
//! *Link a document* and *Link an issue* (one link, so one pair of routes on the document), and
//! *Follow* of a page or a file. API v1 grows by these routes only (ARCH-API-FREEZE).

use axum::extract::State;
use axum::response::Response;
use bb_app::documents::{
    DocumentIssuesQuery, FollowDocument, IssueDocuments, IssueDocumentsQuery, LinkDocument,
    RelatedIssues,
};
use bb_core::document::EntryKind;
use bb_core::document::links::LinkKind;
use bb_policy::Masked;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session,
    answer_authorized, done,
};
use super::projects::ProjectRef;
use super::relations::IssueRef;
use crate::errors::{ApiError, ApiPath, ApiQuery};

/// Where a page of an issue's *Documents* starts, and how many it holds at most.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct PageParams {
    /// The `next_cursor` of the page before; left out for the first page.
    cursor: Option<String>,
    /// How many documents the page holds at most; the usual size when left out.
    limit: Option<u32>,
}

/// One issue a document is linked to.
#[derive(Serialize, ToSchema)]
pub(crate) struct RelatedIssueItem {
    /// The issue, as the reader sees it.
    issue: IssueRef,
    /// How they are linked: `mentioned-in` (the page names it), `by-hand`, or both.
    kinds: Vec<LinkKind>,
}

/// The issues a document is linked to that the reader sees, with no count of the others.
#[derive(Serialize, ToSchema)]
pub(crate) struct RelatedIssuesBody {
    /// The issues, in the order they were linked.
    items: Vec<RelatedIssueItem>,
}

impl Masked for RelatedIssuesBody {}

impl From<&RelatedIssues> for RelatedIssuesBody {
    fn from(found: &RelatedIssues) -> Self {
        Self {
            items: found
                .items
                .iter()
                .map(|item| RelatedIssueItem {
                    issue: IssueRef::from(&item.issue),
                    kinds: item.kinds.clone(),
                })
                .collect(),
        }
    }
}

/// One document an issue is linked to.
#[derive(Serialize, ToSchema)]
pub(crate) struct IssueDocumentItem {
    /// The project of the document.
    project: ProjectRef,
    /// The address of the document: `/p/<project>/docs/<id>/<name>`.
    id: String,
    /// A page or a file.
    kind: EntryKind,
    /// What it is called.
    name: String,
    /// How they are linked: `mentioned-in` (the page names the issue), `by-hand`, or both.
    kinds: Vec<LinkKind>,
}

/// A page of the documents an issue is linked to that the reader may see, newest first, with no
/// count of the others.
#[derive(Serialize, ToSchema)]
pub(crate) struct IssueDocumentsBody {
    /// The documents, newest first.
    items: Vec<IssueDocumentItem>,
    /// The cursor of the next page; left out on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
}

impl Masked for IssueDocumentsBody {}

impl From<&IssueDocuments> for IssueDocumentsBody {
    fn from(found: &IssueDocuments) -> Self {
        Self {
            items: found
                .items
                .iter()
                .map(|item| IssueDocumentItem {
                    project: ProjectRef::from(&item.document.project),
                    id: item.document.id.to_string(),
                    kind: item.document.kind,
                    name: item.document.name.clone(),
                    kinds: item.kinds.clone(),
                })
                .collect(),
            next_cursor: found.next_cursor.clone(),
        }
    }
}

/// The issues the document is linked to (*Related issues*): the issues its newest version names
/// and the ones linked by hand, each only when the reader sees it. A document in the trash shows
/// none. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/{document}/issues",
    operation_id = "listDocumentIssues",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document.")
    ),
    responses((status = 200, description = "The issues.", body = RelatedIssuesBody), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn list_document_issues(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    let found = auth
        .api()?
        .document_issues(
            info,
            DocumentIssuesQuery {
                session_token,
                project,
                document,
            },
        )
        .await?;
    answer_authorized(&found.map(|found| RelatedIssuesBody::from(&found)))
}

/// The documents the issue is linked to (its *Documents*): the pages that name it and the
/// documents linked by hand, each only when the reader may see it and it is not in the trash,
/// newest first, a page at a time. Needs sight of the issue.
#[utoipa::path(
    get,
    path = "/api/v1/issues/{issue}/documents",
    operation_id = "listIssueDocuments",
    tag = "documents",
    params(("issue" = String, Path, description = "The readable ID (WEB-142) or the internal ID of the issue."), PageParams),
    responses((status = 200, description = "The documents.", body = IssueDocumentsBody), InvalidAnswer, NotSignedInAnswer, NotFoundAnswer)
)]
async fn list_issue_documents(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(issue): ApiPath<String>,
    ApiQuery(page): ApiQuery<PageParams>,
) -> Result<Response, ApiError> {
    let found = auth
        .api()?
        .issue_documents(
            info,
            IssueDocumentsQuery {
                session_token,
                issue,
                cursor: page.cursor,
                limit: page.limit,
            },
        )
        .await?;
    answer_authorized(&found.map(|found| IssueDocumentsBody::from(&found)))
}

/// Links the document and the issue by hand (*Link a document*, *Link an issue*). Needs sight of
/// both and *Change documents* on the document or the right to change the issue. A link that is
/// there already changes nothing.
#[utoipa::path(
    put,
    path = "/api/v1/projects/{project}/documents/{document}/issues/{issue}",
    operation_id = "linkDocumentIssue",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ("issue" = String, Path, description = "The readable ID (WEB-142) or the internal ID of the issue.")
    ),
    responses((status = 204, description = "They are linked."), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn link_document_issue(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document, issue)): ApiPath<(String, String, String)>,
) -> Result<Response, ApiError> {
    auth.api()?
        .link_document(
            info,
            LinkDocument {
                session_token,
                project,
                document,
                issue,
            },
        )
        .await?;
    Ok(done())
}

/// Takes the link by hand between the document and the issue away. A page that names the issue
/// stays linked to it (*Mentioned in*). Needs what linking needs.
#[utoipa::path(
    delete,
    path = "/api/v1/projects/{project}/documents/{document}/issues/{issue}",
    operation_id = "unlinkDocumentIssue",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ("issue" = String, Path, description = "The readable ID (WEB-142) or the internal ID of the issue.")
    ),
    responses((status = 204, description = "They are not linked by hand."), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn unlink_document_issue(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document, issue)): ApiPath<(String, String, String)>,
) -> Result<Response, ApiError> {
    auth.api()?
        .unlink_document(
            info,
            LinkDocument {
                session_token,
                project,
                document,
                issue,
            },
        )
        .await?;
    Ok(done())
}

/// Makes the person a follower of the document. Following it already changes nothing.
#[utoipa::path(
    put,
    path = "/api/v1/projects/{project}/documents/{document}/follow",
    operation_id = "followDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document.")
    ),
    responses((status = 204, description = "The person follows the document."), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn follow_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    auth.api()?
        .follow_document(
            info,
            FollowDocument {
                session_token,
                project,
                document,
            },
        )
        .await?;
    Ok(done())
}

/// Takes the person out of the followers of the document. Not following changes nothing.
#[utoipa::path(
    delete,
    path = "/api/v1/projects/{project}/documents/{document}/follow",
    operation_id = "unfollowDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document.")
    ),
    responses((status = 204, description = "The person does not follow the document."), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn unfollow_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    auth.api()?
        .unfollow_document(
            info,
            FollowDocument {
                session_token,
                project,
                document,
            },
        )
        .await?;
    Ok(done())
}

/// The routes of links and follows of documents.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_document_issues))
        .routes(routes!(list_issue_documents))
        .routes(routes!(link_document_issue, unlink_document_issue))
        .routes(routes!(follow_document, unfollow_document))
}
