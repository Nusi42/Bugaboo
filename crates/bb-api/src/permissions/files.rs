//! What the routes of files need (ADR-0032, ADR-0052): uploads, the files of an issue and their
//! signed downloads, the virus check of the organization and the file storage of the server. The rows of the table of permissions for this area, kept beside it so the table does
//! not grow.

use bb_policy::Permission;

use super::{Answer, Declared, Route, route};

/// The routes of files, by operation ID.
pub(super) const ROUTES: &[Route] = &[
    route("startUpload", Declared::ByRecord, Answer::Ordinary),
    route("getUpload", Declared::ByRecord, Answer::NeverStored),
    route("sendUploadPart", Declared::ByRecord, Answer::Ordinary),
    route("cancelUpload", Declared::ByRecord, Answer::Ordinary),
    route("finishUpload", Declared::ByRecord, Answer::Ordinary),
    route(
        "listIssueFiles",
        Declared::Permission(Permission::SeeIssues),
        Answer::NeverStored,
    ),
    route(
        "getFileRules",
        Declared::Permission(Permission::SeeIssues),
        Answer::NeverStored,
    ),
    route("deleteAttachment", Declared::ByRecord, Answer::Ordinary),
    route("restoreAttachment", Declared::ByRecord, Answer::Ordinary),
    route(
        "downloadFile",
        Declared::Permission(Permission::SeeIssues),
        Answer::NeverStored,
    ),
    // The virus check (ATT-05): its page, *Check now* and the switch.
    route(
        "getVirusCheck",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "changeVirusCheck",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "checkVirusScanner",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    // The file storage (ATT-06): its page and *Check now*.
    route(
        "getFileStorage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
    route(
        "checkFileStorage",
        Declared::Permission(Permission::ChangeOrganizationSettings),
        Answer::Ordinary,
    ),
];
