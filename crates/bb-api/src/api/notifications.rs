//! Notifications and the mail server (NTF-01, NTF-02, SEC-06, SEC-16, ADR-0033): the list of what
//! the person is told about below `/api/v1/notifications`, and the password and the test e-mail of
//! the mail server below `/api/v1/mail`.
//!
//! A notification is shaped for the person at the moment they ask: a field they may not see is not
//! in it, the people in it are shown as *Who sees people* says, and a notification about an issue
//! they cannot see any more is not listed at all (ADR-0033 §2). A row is flat (ARCH-LEAN): the
//! changes of one notification are items of their own that share its `id`, so a page may hold a few
//! more items than `limit`.

use axum::extract::State;
use axum::response::Response;
use bb_app::notifications::{
    MailServerQuery, NotificationItem, NotificationWhat, NotificationsQuery, ReadNotifications,
    SendTestEmail, SetMailPassword, UnreadQuery, Which,
};
use bb_core::document::links::DocumentNews;
use bb_core::edit::NoticeKind;
use bb_core::id::NotificationId;
use bb_core::mail::MailServerReadiness;
use bb_core::notification::{NotificationFilter, NotificationKind};
use bb_policy::{Masked, PersonRef};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::access_bodies::cursor_error;
use super::access_keys::ProjectLabelBody;
use super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotSignedInAnswer, Session, TooSoonAnswer,
    answer, answer_authorized, done,
};
use super::body_id;
use super::many_changes::FieldChangeBody;
use super::relations::IssueRef;
use crate::errors::{ApiError, ApiJson, ApiQuery};
use crate::lean::{FieldSpec, ListParams, Listed, Page};
use bb_app::history::FieldChangeView;
use bb_core::history::FileEvent;
use bb_core::wording::WorkTimesEvent;

const NOTIFICATIONS_LIST: &str = "notifications";

/// The fields of an item of the list that can be asked for. An item holds only the ones that
/// belong to what it says.
const NOTIFICATION_FIELDS: [FieldSpec; 25] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("kind"),
    FieldSpec::by_default("at"),
    FieldSpec::by_default("read"),
    FieldSpec::by_default("issue"),
    FieldSpec::by_default("by"),
    FieldSpec::by_default("comment"),
    FieldSpec::by_default("text"),
    FieldSpec::by_default("html"),
    FieldSpec::by_default("notice"),
    FieldSpec::by_default("part"),
    FieldSpec::by_default("run"),
    FieldSpec::by_default("run_done"),
    FieldSpec::by_default("issue_ids_failed"),
    FieldSpec::by_default("file_event"),
    FieldSpec::by_default("file_name"),
    FieldSpec::by_default("change"),
    FieldSpec::by_default("work_day"),
    FieldSpec::by_default("reason"),
    FieldSpec::by_default("work_times_event"),
    FieldSpec::by_default("work_times_first"),
    FieldSpec::by_default("work_times_last"),
    FieldSpec::by_default("document"),
    FieldSpec::by_default("document_news"),
    FieldSpec::by_default("file_lock"),
];

/// One item of the list of notifications.
#[derive(Serialize, ToSchema)]
pub(crate) struct NotificationEntry {
    /// The ID of the notification; the items of one notification share it. *Mark as read* names it.
    id: String,
    /// What the notification is about.
    kind: NotificationKind,
    /// When it happened.
    at: String,
    /// Whether the person has read it.
    read: bool,
    /// The issue it is about, when the person may see it.
    #[serde(skip_serializing_if = "Option::is_none")]
    issue: Option<IssueRef>,
    /// Who did it, as the person may see people of the kind *Authors*; left out for Bugaboo itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<PersonRef>,
    /// A comment: its ID, which *Open* goes to.
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    /// A comment: the text, in Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// A comment: the text as safe HTML, made on the server for this person.
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<String>,
    /// A note about editing: somebody asked the person to finish, or took the editing over.
    #[serde(skip_serializing_if = "Option::is_none")]
    notice: Option<NoticeKind>,
    /// A note about editing: the part of the record that was being edited.
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<String>,
    /// The end of a run: the ID of the run.
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<String>,
    /// The end of a run: whether it ended well.
    #[serde(skip_serializing_if = "Option::is_none")]
    run_done: Option<bool>,
    /// Giving the issues of a project their new IDs gave up: the project, as the person may name
    /// it.
    #[serde(skip_serializing_if = "Option::is_none")]
    issue_ids_failed: Option<ProjectLabelBody>,
    /// A file of the issue: what happened to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    file_event: Option<FileEvent>,
    /// A file of the issue: its name, when the file is still there.
    #[serde(skip_serializing_if = "Option::is_none")]
    file_name: Option<String>,
    /// A change: the field that changed, with what it was and what it is now.
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<FieldChangeBody>,
    /// One of the person's work days that somebody else changed: its date (`2026-10-05`).
    #[serde(skip_serializing_if = "Option::is_none")]
    work_day: Option<String>,
    /// Why, in the words of whoever did it: why a work day was changed, or why an administrator
    /// created a file of the person's data.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// Work times of the person that somebody else changed: what was done. Never a note: only its
    /// person reads that.
    #[serde(skip_serializing_if = "Option::is_none")]
    work_times_event: Option<WorkTimesEvent>,
    /// The first day of the away time that was entered, changed or removed (`2026-10-26`); left out
    /// for a change of the usual work days.
    #[serde(skip_serializing_if = "Option::is_none")]
    work_times_first: Option<String>,
    /// The last day of that away time.
    #[serde(skip_serializing_if = "Option::is_none")]
    work_times_last: Option<String>,
    /// The person's lock for editing of a file: it ended after its days, somebody unlocked it, or
    /// somebody asks them to finish.
    #[serde(skip_serializing_if = "Option::is_none")]
    file_lock: Option<bb_core::document::FileLockNote>,
    /// A document the person follows, that mentions them, or whose lock for editing they held, as
    /// it is now: its project, address, kind and name. Only when the person may see it.
    #[serde(skip_serializing_if = "Option::is_none")]
    document: Option<NotifiedDocumentRef>,
    /// What happened to that document.
    #[serde(skip_serializing_if = "Option::is_none")]
    document_news: Option<DocumentNews>,
}

/// A document a notification is about.
#[derive(Serialize, ToSchema)]
pub(crate) struct NotifiedDocumentRef {
    /// Its project.
    project: super::projects::ProjectRef,
    /// Its address: `/p/<project>/docs/<id>/<name>`.
    id: String,
    /// A page or a file.
    kind: bb_core::document::EntryKind,
    /// What it is called now.
    name: String,
}

impl From<&bb_app::documents::DocumentLine> for NotifiedDocumentRef {
    fn from(document: &bb_app::documents::DocumentLine) -> Self {
        Self {
            project: super::projects::ProjectRef::from(&document.project),
            id: document.id.to_string(),
            kind: document.kind,
            name: document.name.clone(),
        }
    }
}

impl Masked for NotificationEntry {}

/// The start of every item of a notification.
fn start(item: &NotificationItem) -> NotificationEntry {
    NotificationEntry {
        id: item.id.to_string(),
        kind: item.kind,
        at: item.at.to_string(),
        read: item.read,
        issue: item.issue.as_ref().map(IssueRef::from),
        by: item.by.clone(),
        comment: item.comment.map(|comment| comment.to_string()),
        text: None,
        html: None,
        notice: None,
        part: None,
        run: None,
        run_done: None,
        issue_ids_failed: None,
        file_event: None,
        file_name: None,
        change: None,
        work_day: None,
        reason: None,
        work_times_event: None,
        work_times_first: None,
        work_times_last: None,
        document: None,
        document_news: None,
        file_lock: None,
    }
}

/// The item of one changed field.
fn change_entry(item: &NotificationItem, change: &FieldChangeView) -> NotificationEntry {
    let mut entry = start(item);
    entry.change = Some(FieldChangeBody::from(change));
    entry
}

/// The items of one notification: a change has one for each field, the rest have one.
fn entries_of(item: &NotificationItem) -> Vec<NotificationEntry> {
    match &item.what {
        NotificationWhat::Changes { fields } => fields
            .iter()
            .map(|change| change_entry(item, change))
            .collect(),
        NotificationWhat::Comment { comment } => {
            let mut entry = start(item);
            entry.text = Some(comment.text.clone());
            entry.html = Some(comment.html.clone());
            vec![entry]
        }
        NotificationWhat::EditNotice { notice, part } => {
            let mut entry = start(item);
            entry.notice = Some(*notice);
            entry.part = Some(part.clone());
            vec![entry]
        }
        NotificationWhat::RunEnded { run, done } => {
            let mut entry = start(item);
            entry.run = Some(run.to_string());
            entry.run_done = Some(*done);
            vec![entry]
        }
        NotificationWhat::IssueIdsFailed { project } => {
            let mut entry = start(item);
            entry.issue_ids_failed = Some(ProjectLabelBody::from(project));
            vec![entry]
        }
        NotificationWhat::File { event, name } => {
            let mut entry = start(item);
            entry.file_event = Some(*event);
            entry.file_name.clone_from(name);
            vec![entry]
        }
        NotificationWhat::WorkDayChanged { date, reason } => {
            let mut entry = start(item);
            entry.work_day = Some(date.to_string());
            entry.reason.clone_from(reason);
            vec![entry]
        }
        NotificationWhat::WorkTimesChanged { event, first, last } => {
            let mut entry = start(item);
            entry.work_times_event = Some(*event);
            entry.work_times_first = first.map(|date| date.to_string());
            entry.work_times_last = last.map(|date| date.to_string());
            vec![entry]
        }
        NotificationWhat::ByAdministrator { reason } => {
            let mut entry = start(item);
            entry.reason.clone_from(reason);
            vec![entry]
        }
        NotificationWhat::FileLock { note, document } => {
            let mut entry = start(item);
            entry.file_lock = Some(*note);
            entry.document = Some(NotifiedDocumentRef::from(document));
            vec![entry]
        }
        NotificationWhat::Document { document, news } => {
            let mut entry = start(item);
            entry.document = Some(NotifiedDocumentRef::from(document));
            entry.document_news = Some(*news);
            vec![entry]
        }
        NotificationWhat::Plain => vec![start(item)],
    }
}

/// Which notifications to list.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct NotificationTabParams {
    /// All of them (the default), the unread ones, or the ones that mention the person.
    tab: Option<NotificationFilter>,
}

/// How many notifications the person has not read.
#[derive(Serialize, ToSchema)]
pub(crate) struct UnreadBody {
    /// The number, at most 100: only what the person may still see is counted.
    unread: usize,
}

impl Masked for UnreadBody {}

/// The notifications to mark as read.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ReadNotificationsBody {
    /// The IDs of the notifications, at most 100; or leave it out and set `up_to`.
    #[serde(default)]
    ids: Vec<String>,
    /// Mark every unread notification as read up to and including this one, the newest the person
    /// has seen: ones that came after it stay unread.
    #[serde(default)]
    up_to: Option<String>,
}

/// The password of the mail server.
#[derive(Deserialize, ToSchema)]
pub(crate) struct MailPasswordBody {
    /// The password. Leave it out, or leave it empty, to remove it (a mail server that asks for
    /// none). It is stored encrypted and never sent back.
    #[serde(default)]
    password: Option<String>,
}

/// What the mail server has that is no setting.
#[derive(Serialize, ToSchema)]
pub(crate) struct MailServerStatusBody {
    /// A password is stored. The password itself is never sent.
    credential_set: bool,
    /// What the server judges of the mail server as entered: `ready`, `incomplete` (the host or
    /// the sender is missing) or `insecure` (a secret would go without encryption to another
    /// machine).
    readiness: MailServerReadiness,
}

impl Masked for MailServerStatusBody {}

/// The notifications of the person, newest first, a page at a time. A notification about an issue
/// the person cannot see any more is not in the list.
#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    operation_id = "listNotifications",
    tag = "notifications",
    params(ListParams, NotificationTabParams),
    responses((status = 200, description = "The notifications.", body = Page<NotificationEntry>), InvalidAnswer, NotSignedInAnswer)
)]
async fn list_notifications(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiQuery(params): ApiQuery<ListParams>,
    ApiQuery(which): ApiQuery<NotificationTabParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(NOTIFICATIONS_LIST);
    let page = auth
        .api()?
        .notifications(
            info,
            NotificationsQuery {
                session_token,
                filter: which.tab.unwrap_or(NotificationFilter::All),
                cursor,
                limit: params.limit(),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let list = page.map(|page| Listed {
        items: page.items.iter().flat_map(entries_of).collect(),
        next: page.next_cursor,
    });
    let fields = params.fields_readable(&NOTIFICATION_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(
        NOTIFICATIONS_LIST,
        &list,
        &fields,
    )?))
}

/// How many notifications the person has not read: the number on the menu entry.
#[utoipa::path(
    get,
    path = "/api/v1/notifications/unread",
    operation_id = "getUnreadCount",
    tag = "notifications",
    responses((status = 200, description = "The number.", body = UnreadBody), NotSignedInAnswer)
)]
async fn get_unread_notifications(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let count = auth
        .api()?
        .unread_notifications(info, UnreadQuery { session_token })
        .await?;
    answer_authorized(&count.map(|count| UnreadBody {
        unread: count.unread,
    }))
}

/// Marks notifications of the person as read: the ones named, or all of them.
#[utoipa::path(
    post,
    path = "/api/v1/notifications/read",
    operation_id = "markNotificationsRead",
    tag = "notifications",
    request_body = ReadNotificationsBody,
    responses((status = 204, description = "They are marked."), InvalidAnswer, NotSignedInAnswer)
)]
async fn read_notifications(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiJson(body): ApiJson<ReadNotificationsBody>,
) -> Result<Response, ApiError> {
    let which = if let Some(up_to) = &body.up_to {
        Which::UpTo(body_id::<NotificationId>(up_to)?)
    } else {
        Which::These(
            body.ids
                .iter()
                .map(|text| body_id::<NotificationId>(text))
                .collect::<Result<Vec<_>, _>>()?,
        )
    };
    auth.api()?
        .read_notifications(
            info,
            ReadNotifications {
                session_token,
                which,
            },
        )
        .await?;
    Ok(done())
}

/// Enters, changes or removes the password of the mail server. It is stored encrypted like other
/// secrets and never sent back.
#[utoipa::path(
    put,
    path = "/api/v1/mail/password",
    operation_id = "setMailPassword",
    tag = "notifications",
    request_body = MailPasswordBody,
    responses((status = 204, description = "The password is stored."), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer)
)]
async fn set_mail_password(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiJson(body): ApiJson<MailPasswordBody>,
) -> Result<Response, ApiError> {
    auth.api()?
        .set_mail_password(
            info,
            SetMailPassword {
                session_token,
                password: body.password,
            },
        )
        .await?;
    Ok(done())
}

/// What the page of the mail server needs to know that the settings do not hold: whether a
/// password is entered, never what it is.
#[utoipa::path(
    get,
    path = "/api/v1/mail",
    operation_id = "getMailServer",
    tag = "notifications",
    responses((status = 200, description = "Whether it is entered.", body = MailServerStatusBody), NotSignedInAnswer, ForbiddenAnswer)
)]
async fn get_mail_password(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let state = auth
        .api()?
        .mail_server_status(info, MailServerQuery { session_token })
        .await?;
    answer_authorized(&state.map(|state| MailServerStatusBody {
        credential_set: state.credential_set,
        readiness: state.readiness,
    }))
}

/// Sends a test e-mail to the person who asks, through the mail server as it is entered, even
/// while e-mail is still off.
#[utoipa::path(
    post,
    path = "/api/v1/mail/test",
    operation_id = "sendTestEmail",
    tag = "notifications",
    responses(
        (status = 204, description = "The mail server took the e-mail."),
        (status = 409, description = "E-mail is off, or the connection to the mail server is not secure (mail.off, mail.insecure).", body = bb_core::Problem, content_type = "application/problem+json"),
        (status = 502, description = "The mail server did not take the e-mail (mail.rejected).", body = bb_core::Problem, content_type = "application/problem+json"),
        NotSignedInAnswer,
        ForbiddenAnswer,
        TooSoonAnswer
    )
)]
async fn send_test_email(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    auth.api()?
        .send_test_email(info, SendTestEmail { session_token })
        .await?;
    Ok(done())
}

/// The routes of notifications and of the mail server.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_notifications))
        .routes(routes!(get_unread_notifications))
        .routes(routes!(read_notifications))
        .routes(routes!(set_mail_password, get_mail_password))
        .routes(routes!(send_test_email))
}

#[cfg(test)]
mod tests {
    use bb_app::access::ProjectLabel;
    use bb_core::issue::IssueIcon;

    use super::*;
    use crate::api::issues::IssueTypeRef;
    use crate::api::projects::ProjectRef;

    #[test]
    fn perf_02_the_field_table_names_exactly_the_fields_of_an_item() {
        let issue = || IssueRef {
            id: String::new(),
            readable_id: String::new(),
            project: ProjectRef {
                id: String::new(),
                short_name: String::new(),
                name: String::new(),
            },
            issue_type: IssueTypeRef {
                id: String::new(),
                name: String::new(),
                icon: IssueIcon::Bug,
                retired: false,
            },
            title: None,
            status: Some(crate::api::workflows::StatusRef::blank()),
            priority: Some(bb_core::issue::Priority::Normal),
        };
        let item = NotificationEntry {
            id: String::new(),
            kind: NotificationKind::Mentioned,
            at: String::new(),
            read: false,
            issue: Some(issue()),
            by: Some(PersonRef::Someone),
            comment: Some(String::new()),
            text: Some(String::new()),
            html: Some(String::new()),
            notice: Some(NoticeKind::FinishAsked),
            part: Some(String::new()),
            run: Some(String::new()),
            run_done: Some(true),
            issue_ids_failed: Some(ProjectLabelBody::from(&ProjectLabel::Hidden)),
            file_event: Some(FileEvent::Added),
            file_name: Some(String::new()),
            change: Some(FieldChangeBody::blank()),
            work_day: Some(String::new()),
            reason: Some(String::new()),
            work_times_event: Some(WorkTimesEvent::AwayEntered),
            work_times_first: Some(String::new()),
            work_times_last: Some(String::new()),
            document: Some(NotifiedDocumentRef {
                project: issue().project,
                id: String::new(),
                kind: bb_core::document::EntryKind::Page,
                name: String::new(),
            }),
            document_news: Some(DocumentNews::NewVersion),
            file_lock: Some(bb_core::document::FileLockNote::Ended),
        };
        crate::lean::assert_fields_are_the_keys_of(&NOTIFICATION_FIELDS, &item);
    }

    #[test]
    fn ntf_01_the_documents_name_the_cap_the_core_sets() {
        // The text of the API description is written by hand; the number in it is the constant.
        let document = serde_json::to_string(&crate::openapi::document()).unwrap_or_default();
        let said = format!("at most {}", bb_core::notification::AT_ONCE_MAX);
        assert!(document.matches(&said).count() >= 2, "{said}");
    }
}
