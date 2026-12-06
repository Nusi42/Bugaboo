//! What the notification use cases take and give back (NTF-01, SEC-06).
//!
//! A notification is shaped for the person who reads it, at the moment they read it: the fields
//! they may not see are not in it, the people are shown as the kinds of people information say,
//! and an issue they may not see any more is not named: the notification is left out whole.

use bb_core::edit::NoticeKind;
use bb_core::history::FileEvent;
use bb_core::id::{CommentId, EntityId, NotificationId};
use bb_core::notification::{NotificationFilter, NotificationKind};
use bb_policy::{Masked, PersonRef};
use jiff::Timestamp;
use serde::Serialize;

use crate::access::ProjectLabel;
use crate::comments::CommentView;
use crate::history::FieldChangeView;
use crate::relations::IssueLine;

/// The notifications of the person who asks.
pub struct NotificationsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// Which ones.
    pub filter: NotificationFilter,
    /// Where the page starts: the `next_cursor` of the page before.
    pub cursor: Option<String>,
    /// How many a page holds at most.
    pub limit: u32,
}

/// What a notification says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationWhat {
    /// A comment, as the person sees it now.
    Comment {
        /// The comment.
        comment: CommentView,
    },
    /// Fields of the issue that changed, only those the person may see.
    Changes {
        /// The fields.
        fields: Vec<FieldChangeView>,
    },
    /// Somebody asked the person to finish editing a text, or took the editing over.
    EditNotice {
        /// Which of the two.
        notice: NoticeKind,
        /// The part of the record that was being edited (`description`, `text`).
        part: String,
    },
    /// A change to many issues, or other work the person asked for, has ended.
    RunEnded {
        /// The record of the run; the run can be read by its ID.
        run: EntityId,
        /// Whether it ended well: `false` for a run that failed.
        done: bool,
    },
    /// Giving the issues of a project their new IDs gave up; the person who asked for the new mode
    /// is told to try again in the project settings.
    IssueIdsFailed {
        /// The project, as the person may name it.
        project: ProjectLabel,
    },
    /// A file was added to the issue (not to a comment: that is part of the comment).
    File {
        /// What happened to the file.
        event: FileEvent,
        /// The name of the file, read from the file itself; none once the file is gone for good.
        name: Option<String>,
    },
    /// Somebody else changed one of the person's work days (ADR-0035, decision 7).
    WorkDayChanged {
        /// The date of the day.
        date: jiff::civil::Date,
        /// Why, in the words of whoever changed it.
        reason: Option<String>,
    },
    /// Somebody else entered, changed or removed an away time of the person, or changed their usual
    /// work days or work hours (ADR-0033, amendment M8). An away time is named only by its days;
    /// its note is never part of it.
    WorkTimesChanged {
        /// What was done.
        event: bb_core::wording::WorkTimesEvent,
        /// The first day of the away time; none for a change of the usual work days.
        first: Option<jiff::civil::Date>,
        /// The last day of the away time.
        last: Option<jiff::civil::Date>,
    },
    /// An administrator created a file of the person's data (ADR-0044, decision 4) or corrected
    /// their details (decision 9); the kind says which.
    ByAdministrator {
        /// Why, in the words of the administrator.
        reason: Option<String>,
    },
    /// The person's lock for editing of a file ended after its days, somebody unlocked it, or
    /// somebody asks them to finish (DOC-07). The record of the notification is the file.
    FileLock {
        /// Which of the three.
        note: bb_core::document::FileLockNote,
        /// The file, as it is now: only when the person may see it.
        document: crate::documents::DocumentLine,
    },
    /// A document the person follows changed, or a page mentions them (ISS-07, ISS-05): only when
    /// they may see the document now.
    Document {
        /// The document, as it is now.
        document: crate::documents::DocumentLine,
        /// What happened.
        news: bb_core::document::links::DocumentNews,
    },
    /// Something about the issue that the person has no words for here (a mention of a comment
    /// that is gone, an assignment): the kind says what it is.
    Plain,
}

/// One notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NotificationItem {
    /// The ID of the notification: *Mark as read* names it.
    pub id: NotificationId,
    /// What it is about.
    pub kind: NotificationKind,
    /// When it happened.
    pub at: Timestamp,
    /// Whether the person has read it.
    pub read: bool,
    /// The issue it is about, when the person may see it; a notification about an issue they may
    /// not see is not in the list at all.
    pub issue: Option<IssueLine>,
    /// The comment *Open* goes to, when it is about one.
    pub comment: Option<CommentId>,
    /// Who did it, as the kind *Authors* says for this person; nobody for Bugaboo itself.
    pub by: Option<PersonRef>,
    /// What it says.
    pub what: NotificationWhat,
}

/// A page of the notifications of the person, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NotificationPage {
    /// The notifications.
    pub items: Vec<NotificationItem>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
}

impl Masked for NotificationPage {}

/// How many notifications the person has not read (the number on the menu entry).
pub struct UnreadQuery {
    /// The secret of the session of the request.
    pub session_token: String,
}

/// How many unread notifications the person has, at most `AT_ONCE_MAX`. Only the ones they
/// may still see are counted: no total ever counts what a person cannot see (ARCH-NO-COUNTERS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Unread {
    /// The number.
    pub unread: usize,
}

impl Masked for Unread {}

/// Which notifications are marked as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// These.
    These(Vec<NotificationId>),
    /// Every unread one up to and including this one, the newest the person has seen: ones that
    /// came after it stay unread.
    UpTo(NotificationId),
}

/// Marks notifications of the person as read (*Mark as read*).
pub struct ReadNotifications {
    /// The secret of the session of the request.
    pub session_token: String,
    /// Which.
    pub which: Which,
}
