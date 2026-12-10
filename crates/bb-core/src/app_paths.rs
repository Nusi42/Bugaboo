//! The addresses of the pages of the browser app that the server links to (invitations, e-mails),
//! written once. The app's own list of addresses (`web/app/src/shared/paths.ts`) takes these from
//! the file that `cargo xtask gen api` writes (`app-paths.generated.ts`), so the link in an e-mail
//! and the page it opens cannot differ (ODR).

/// The name of the changing part of [`ISSUE`].
pub const ISSUE_PARAM: &str = "issue";

/// The name of the changing part of [`SAVED_SEARCH`].
pub const SEARCH_PARAM: &str = "search";

/// The name of the changing part of [`DOCUMENT`] that names the document.
pub const DOCUMENT_PARAM: &str = "document";

/// The name of the changing part of [`PROJECT_SETTINGS`].
pub const PROJECT_PARAM: &str = "project";

/// The settings page of a project; the short name of the project takes the place of `$project`.
pub const PROJECT_SETTINGS: &str = "/p/$project/settings";

/// The words of [`PROJECT_DOCUMENTS`], once, for the addresses that start with them.
macro_rules! project_documents {
    () => {
        "/p/$project/docs"
    };
}

/// The documents section of a project, with nothing open (UX §4.8): the short name of the project
/// takes the place of `$project`.
pub const PROJECT_DOCUMENTS: &str = project_documents!();

/// The page of a folder or a document of a project (ADR-0051, decision 2): the short name of the
/// project takes the place of `$project` and the address of the folder or document, the only part
/// that counts, the place of `$document`.
pub const DOCUMENT: &str = concat!(project_documents!(), "/$document");

/// The page of an issue; the readable ID of the issue takes the place of `$issue`.
pub const ISSUE: &str = "/issues/$issue";

/// The page that takes an invitation link (the secret follows the `#`, so it never reaches a log).
pub const INVITATION: &str = "/invitation";

/// The page that takes the link to a new e-mail address (the secret follows the `#`).
pub const E_MAIL_CHANGE: &str = "/e-mail-change";

/// The page of the sessions of the person who is signed in, with *Sign out everywhere*.
pub const SESSIONS: &str = "/me/sessions";

/// The page of the notifications of the person who is signed in.
pub const NOTIFICATIONS: &str = "/notifications";

/// *My settings › Notification settings*, where a person's e-mailed searches are listed (QRY-07).
pub const NOTIFICATION_SETTINGS: &str = "/me/notifications";

/// The page of a saved search; its ID takes the place of `$search`.
pub const SAVED_SEARCH: &str = "/s/$search";

/// The page to sign in.
pub const SIGN_IN: &str = "/sign-in";

/// The page where a person is asked to allow an AI app (the authorization endpoint of the sign-in of
/// apps, ADR-0042); the address an app sends the person to.
pub const CONNECT: &str = "/connect";

/// The address of an issue page from the readable ID of the issue.
#[must_use]
pub fn issue(key: &str) -> String {
    ISSUE.replace(&format!("${ISSUE_PARAM}"), key)
}

/// The address of a saved search from its ID.
#[must_use]
pub fn saved_search(id: &str) -> String {
    SAVED_SEARCH.replace(&format!("${SEARCH_PARAM}"), id)
}

/// The address of the page of a folder or a document from the short name of its project and its
/// address.
#[must_use]
pub fn document(short_name: &str, address: &str) -> String {
    DOCUMENT
        .replace(&format!("${PROJECT_PARAM}"), short_name)
        .replace(&format!("${DOCUMENT_PARAM}"), address)
}

/// The address of the settings page of a project from its short name.
#[must_use]
pub fn project_settings(short_name: &str) -> String {
    PROJECT_SETTINGS.replace(&format!("${PROJECT_PARAM}"), short_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_an_issue_has_its_readable_id_in_it() {
        assert_eq!(issue("WEB-142"), "/issues/WEB-142");
    }

    #[test]
    fn doc_01_the_address_of_a_document_has_its_project_and_its_address_in_it() {
        assert_eq!(document("WEB", "K7Q2X"), "/p/WEB/docs/K7Q2X");
    }

    #[test]
    fn the_address_of_project_settings_has_the_short_name_in_it() {
        assert_eq!(project_settings("WEB"), "/p/WEB/settings");
    }
}
