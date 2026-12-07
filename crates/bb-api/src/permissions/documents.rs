//! What the routes of the documents of a project need (DOC-03, ADR-0051, decision 5; ADR-0025,
//! amendment 2026-12-04): every read *See documents*, a change *Change documents* (a restored
//! version and a file lock too), a delete and a restore *Delete documents*, *Delete this version*
//! *Manage versions*, and *Restricted* *Decide who has which role* (decision 6), each in the
//! project of the documents. *Unlock* declares *Delete documents*, which ending somebody else's
//! lock needs; the use case lets the holder end their own with *See documents*. The parts of an
//! upload are the
//! routes of every upload (`files.rs`), judged by the record they name.

use bb_policy::Permission;

use super::{Answer, Declared, Route, route};

/// The routes of documents, by operation ID.
pub(super) const ROUTES: &[Route] = &[
    route(
        "listDocuments",
        Declared::Permission(Permission::SeeDocuments),
        Answer::Ordinary,
    ),
    route(
        "getDocument",
        Declared::Permission(Permission::SeeDocuments),
        Answer::NeverStored,
    ),
    route(
        "listDocumentsTrash",
        Declared::Permission(Permission::SeeDocuments),
        Answer::NeverStored,
    ),
    route(
        "listDocumentVersions",
        Declared::Permission(Permission::SeeDocuments),
        Answer::NeverStored,
    ),
    route(
        "createDocument",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "changeDocument",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "savePage",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "startDocumentUpload",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "finishDocumentUpload",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "deleteDocument",
        Declared::Permission(Permission::DeleteDocuments),
        Answer::Ordinary,
    ),
    route(
        "restoreDocument",
        Declared::Permission(Permission::DeleteDocuments),
        Answer::Ordinary,
    ),
    // Search documents shows what every project the person sees holds: what they may read is
    // decided in the statement (the one condition of sight of documents), as for a search of
    // issues; a project named needs *See documents* there.
    route("searchDocuments", Declared::SignedIn, Answer::NeverStored),
    route(
        "restrictDocument",
        Declared::Permission(Permission::DecideRoles),
        Answer::Ordinary,
    ),
    route(
        "downloadDocumentFile",
        Declared::Permission(Permission::SeeDocuments),
        Answer::NeverStored,
    ),
    // The links and follows of documents (DOC-04, ISS-07): the *Related issues* of a document need
    // *See documents*; the *Documents* of an issue need sight of the issue, and each document is
    // judged by the one rule of documents. A link by hand needs *Change documents* on the document
    // or the right to change the issue: the use case judges which (`by-record`).
    route(
        "listDocumentIssues",
        Declared::Permission(Permission::SeeDocuments),
        Answer::Ordinary,
    ),
    route(
        "listIssueDocuments",
        Declared::Permission(Permission::SeeIssues),
        Answer::Ordinary,
    ),
    route("linkDocumentIssue", Declared::ByRecord, Answer::Ordinary),
    route("unlinkDocumentIssue", Declared::ByRecord, Answer::Ordinary),
    route(
        "followDocument",
        Declared::Permission(Permission::SeeDocuments),
        Answer::Ordinary,
    ),
    route(
        "unfollowDocument",
        Declared::Permission(Permission::SeeDocuments),
        Answer::Ordinary,
    ),
    // The ready-made pages (DOC-06): read by everybody signed in, changed with *Change organization
    // settings*.
    route(
        "listReadyMadePages",
        Declared::SignedIn,
        Answer::NeverStored,
    ),
    route("getReadyMadePage", Declared::SignedIn, Answer::NeverStored),
    route(
        "createReadyMadePage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "changeReadyMadePage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "saveReadyMadePage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "deleteReadyMadePage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "compareDocumentVersions",
        Declared::Permission(Permission::SeeDocuments),
        Answer::NeverStored,
    ),
    route(
        "restoreDocumentVersion",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "deleteDocumentVersion",
        Declared::Permission(Permission::ManageVersions),
        Answer::Ordinary,
    ),
    route(
        "lockDocumentFile",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
    route(
        "unlockDocumentFile",
        Declared::Permission(Permission::DeleteDocuments),
        Answer::Ordinary,
    ),
    route(
        "askToFinishDocumentFile",
        Declared::Permission(Permission::ChangeDocuments),
        Answer::Ordinary,
    ),
];
