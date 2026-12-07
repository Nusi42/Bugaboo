//! The routes of the links between documents and issues and of following a document (DOC-04,
//! ISS-07, ADR-0051, decisions 8 and 12): a document's *Related issues*, an issue's *Documents*,
//! *Link a document* and *Link an issue* (one link, so one pair of routes on the document), and
//! *Follow* of a page or a file. API v1 grows by these routes only (ARCH-API-FREEZE).

use axum::extract::State;
use axum::response::Response;
use bb_app::documents::{
    DocumentIssuesQuery, FollowDocument, IssueDocumentsQuery, LinkDocument, LinkedDocument,
    RelatedIssue,
};
use bb_core::document::EntryKind;
use bb_core::document::links::LinkKind;
use bb_policy::Masked;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::access_bodies::cursor_error;
use super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session,
    answer, done,
};
use super::projects::ProjectRef;
use super::relations::IssueRef;
use crate::errors::{ApiError, ApiPath, ApiQuery};
use crate::lean::{FieldSpec, ListParams, Listed, Page};

/// The name of the list of a document's *Related issues*, so its cursors are its own.
const RELATED_ISSUES_LIST: &str = "document-issues";

/// The name of the list of an issue's *Documents*, so its cursors are its own.
const ISSUE_DOCUMENTS_LIST: &str = "issue-documents";

/// The fields of a related issue: both by default.
const RELATED_ISSUE_FIELDS: [FieldSpec; 2] = [
    FieldSpec::by_default("issue"),
    FieldSpec::by_default("kinds"),
];

/// The fields of a document of an issue: all of them by default, an item is small.
const ISSUE_DOCUMENT_FIELDS: [FieldSpec; 5] = [
    FieldSpec::by_default("project"),
    FieldSpec::by_default("id"),
    FieldSpec::by_default("kind"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("kinds"),
];

/// One issue a document is linked to.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentIssueItem {
    /// The issue, as the reader sees it.
    issue: IssueRef,
    /// How they are linked: `mentioned-in` (the page names it), `by-hand`, or both.
    kinds: Vec<LinkKind>,
}

impl Masked for DocumentIssueItem {}

impl From<&RelatedIssue> for DocumentIssueItem {
    fn from(item: &RelatedIssue) -> Self {
        Self {
            issue: IssueRef::from(&item.issue),
            kinds: item.kinds.clone(),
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

impl Masked for IssueDocumentItem {}

impl From<&LinkedDocument> for IssueDocumentItem {
    fn from(item: &LinkedDocument) -> Self {
        Self {
            project: ProjectRef::from(&item.document.project),
            id: item.document.id.to_string(),
            kind: item.document.kind,
            name: item.document.name.clone(),
            kinds: item.kinds.clone(),
        }
    }
}

/// The issues the document is linked to (*Related issues*): the issues its newest version names
/// and the ones linked by hand, each only when the reader sees it. A document in the trash shows
/// none. The list is read whole (it is capped) and cut into pages. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/{document}/issues",
    operation_id = "listDocumentIssues",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ListParams
    ),
    responses((status = 200, description = "The issues.", body = Page<DocumentIssueItem>), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn list_document_issues(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(RELATED_ISSUES_LIST);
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
    bad_cursor?;
    let limit = usize::try_from(params.limit()).unwrap_or(usize::MAX);
    let list = found.map(|found| {
        Listed::cut(
            found.items.iter().map(DocumentIssueItem::from).collect(),
            cursor.as_deref(),
            limit,
        )
    });
    let fields = params.fields_readable(&RELATED_ISSUE_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(
        RELATED_ISSUES_LIST,
        &list,
        &fields,
    )?))
}

/// The documents the issue is linked to (its *Documents*): the pages that name it and the
/// documents linked by hand, each only when the reader may see it and it is not in the trash,
/// newest first, a page at a time. Needs sight of the issue.
#[utoipa::path(
    get,
    path = "/api/v1/issues/{issue}/documents",
    operation_id = "listIssueDocuments",
    tag = "documents",
    params(("issue" = String, Path, description = "The readable ID (WEB-142) or the internal ID of the issue."), ListParams),
    responses((status = 200, description = "The documents.", body = Page<IssueDocumentItem>), InvalidAnswer, NotSignedInAnswer, NotFoundAnswer)
)]
async fn list_issue_documents(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(issue): ApiPath<String>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(ISSUE_DOCUMENTS_LIST);
    let found = auth
        .api()?
        .issue_documents(
            info,
            IssueDocumentsQuery {
                session_token,
                issue,
                cursor,
                limit: Some(params.limit()),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let list = found.map(|found| Listed {
        items: found.items.iter().map(IssueDocumentItem::from).collect(),
        next: found.next_cursor,
    });
    let fields = params.fields_readable(&ISSUE_DOCUMENT_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(
        ISSUE_DOCUMENTS_LIST,
        &list,
        &fields,
    )?))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_04_the_field_table_of_an_issues_documents_names_the_fields_of_its_items() {
        let item = IssueDocumentItem {
            project: ProjectRef {
                id: String::new(),
                short_name: String::new(),
                name: String::new(),
            },
            id: String::new(),
            kind: EntryKind::Page,
            name: String::new(),
            kinds: Vec::new(),
        };
        crate::lean::assert_fields_are_the_keys_of(&ISSUE_DOCUMENT_FIELDS, &item);
    }
}
