//! The text of an e-mail (NTF-02, ADR-0033 §3): what the notifications of one person about one
//! issue say, worded from the message catalog, and nothing else.
//!
//! The notifications were shaped for the recipient a moment before (`read.rs`), so the names,
//! fields and comments in them are what the person may see now. An e-mail is plain text: nothing is
//! escaped because nothing is markup, and nothing loads from outside. *Short e-mails* say only that
//! there is news and where: no title, no comment, no value of a field.

use bb_core::app_paths;
use bb_core::document::links::DocumentNews;
use bb_core::fields::Field;
use bb_core::message::{self, Message};
use bb_core::notification::{MAIL_ENTRIES_MAX, MAIL_TEXT_MAX, NotificationKind};
use bb_core::text::{MAIL_SUBJECT_MAX, plain_line, plain_text};
use bb_core::wording::{
    Change, FileChange, Notice, Region, Renewal, Side, WorkDayNotice, WorkTimesNotice,
    end_sentence, notification_sentences,
};
use bb_policy::PersonRef;

use super::types::{NotificationItem, NotificationWhat};
use crate::access::ProjectLabel;
use crate::history::{ChangeValue, FieldChangeView};

/// One e-mail: the subject on one line, and the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Composed {
    pub(crate) subject: String,
    pub(crate) text: String,
}

/// What starts each line of a person's text in an e-mail, so a line they wrote cannot pass for the
/// text of Bugaboo: a link or a footer of their making is a quoted line.
const QUOTE: &str = "> ";

/// What ends the line before a comment that is quoted below it.
const LEAD_IN: &str = ":";

/// How a line of an e-mail ends.
#[derive(Clone, Copy)]
enum End {
    /// With a full stop, unless the sentence ends in a mark already (the screen says it without).
    Sentence,
    /// With a colon: a comment is quoted below it.
    LeadIn,
}

/// A sentence of the screen as one clean line of an e-mail. The one place that cleans the text of
/// people that stands in a sentence: a line break, a format character or a direction mark in a
/// name or a value is taken out here, however the sentence was put together, and the line is
/// ended the way `end` says.
fn line_of(sentence: &str, end: End) -> String {
    let clean = plain_line(sentence, MAIL_TEXT_MAX);
    match end {
        End::Sentence => end_sentence(&clean),
        End::LeadIn => format!("{clean}{LEAD_IN}"),
    }
}

/// A sentence of the screen as a line of an e-mail.
pub(super) fn sentence_of(message: &Message) -> String {
    line_of(&message.render(), End::Sentence)
}

/// A sentence of the screen as a line of an e-mail that leads to the text quoted below it.
pub(super) fn lead_in_of(message: &Message) -> String {
    line_of(&message.render(), End::LeadIn)
}

/// A line of an e-mail that ends in a link: one clean line, no mark after the link.
pub(super) fn link_line_of(message: &Message) -> String {
    plain_line(&message.render(), MAIL_TEXT_MAX)
}

/// The subject of an e-mail: one clean line.
pub(super) fn subject_of(message: &Message) -> String {
    plain_line(&message.render(), MAIL_SUBJECT_MAX)
}

/// A text of a person that stands on lines of its own, every line quoted.
pub(super) fn quoted(text: &str) -> String {
    plain_text(text, MAIL_TEXT_MAX)
        .lines()
        .map(|line| format!("{QUOTE}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn who(person: Option<&PersonRef>) -> String {
    match person {
        None => Message::from(message::PERSON_BUGABOO).render(),
        Some(PersonRef::Name { name, .. }) => name.clone(),
        Some(PersonRef::Role { role }) => message::person_role(role).render(),
        Some(PersonRef::Someone) => Message::from(message::PERSON_SOMEONE).render(),
        Some(PersonRef::Former { code }) => message::person_former(code).render(),
    }
}

/// A person in the middle of a sentence, where a role reads *someone (Lead)*.
fn who_inside(person: &PersonRef) -> String {
    match person {
        PersonRef::Name { name, .. } => name.clone(),
        PersonRef::Role { role } => message::person_role_inside(role).render(),
        PersonRef::Someone => Message::from(message::PERSON_SOMEONE_INSIDE).render(),
        PersonRef::Former { code } => message::person_former_inside(code).render(),
    }
}

/// One side of a change, as the wording of the app takes it; `None` when the side holds no value.
/// What a person wrote is passed on as it is: `line_of` cleans the whole line, once.
fn side_of(value: Option<&ChangeValue>, region: &Region) -> Option<Side> {
    Some(match value? {
        ChangeValue::Text { text } => Side::Text { text: text.clone() },
        ChangeValue::Names { names } => Side::Names {
            names: names.clone(),
        },
        ChangeValue::People { people } => Side::People {
            people: people.iter().map(who_inside).collect(),
        },
        ChangeValue::Typed { kind, value } => Side::Typed {
            kind: *kind,
            value: value.clone(),
            worded: region.worded_for_mail(*kind, value),
        },
        ChangeValue::Issue { issue } => Side::Plain {
            text: issue.key.clone(),
        },
        ChangeValue::Project { project } => Side::Plain {
            text: project.name.clone(),
        },
        // ×1.25 in the reader's numbers: the one message the screens write a factor with.
        ChangeValue::TimeFactor { percent } => Side::Plain {
            text: message::issues_time_factor_value(
                region
                    .worded_for_mail(
                        bb_core::own_fields::FieldType::Decimal,
                        &serde_json::Value::from(f64::from(*percent) / 100.0),
                    )
                    .unwrap_or_default(),
            )
            .render(),
        },
    })
}

/// What a field is called: the name of an own field, or the name from the catalogue.
fn field_name(change: &FieldChangeView) -> String {
    match (&change.name, Field::from_code(&change.field)) {
        (Some(name), _) => name.clone(),
        (None, Some(field)) => Message::from(field.name()).render(),
        (None, None) => change.field.clone(),
    }
}

/// One change of a field as the wording of the app takes it.
fn change_of(by: Option<&PersonRef>, change: &FieldChangeView, region: &Region) -> Change {
    Change {
        who: who(by),
        field: change.field.clone(),
        field_name: field_name(change),
        before: side_of(change.before.as_ref(), region),
        after: side_of(change.after.as_ref(), region),
    }
}

/// The lines about one notification: the sentences the screen says (`notifications.*`, the
/// history), so the e-mail and the screen cannot say different things.
fn lines_of(item: &NotificationItem, short: bool, region: &Region) -> Vec<String> {
    // A short e-mail leaves out all issue text: what is about an issue says only that there is
    // news. The end of a run and a failed renewal are about no issue and say what they say.
    if short && item.issue.is_some() {
        return vec![news()];
    }
    if let NotificationWhat::Document { document, news } = &item.what {
        return vec![document_sentence(&document.name, *news, short)];
    }
    // A short e-mail names no project either.
    if short && matches!(item.what, NotificationWhat::IssueIdsFailed { .. }) {
        return vec![sentence_of(&Message::from(
            message::NOTIFICATIONS_ISSUE_IDS_FAILED_SHORT,
        ))];
    }
    lines_about(item.by.as_ref(), &item.what, item.kind, region)
}

/// What happened to a document, as a line of an e-mail: a short e-mail leaves out its name
/// (ADR-0033, amendment 2026-12-04).
fn document_sentence(name: &str, news: DocumentNews, short: bool) -> String {
    let said = match (news, short) {
        (DocumentNews::Mentioned, true) => {
            Message::from(message::NOTIFICATIONS_DOCUMENT_MENTIONED_SHORT)
        }
        (_, true) => Message::from(message::NOTIFICATIONS_DOCUMENT_NEWS),
        (DocumentNews::NewVersion, false) => {
            message::notifications_document_new_version(name.to_owned())
        }
        (DocumentNews::Renamed, false) => message::notifications_document_renamed(name.to_owned()),
        (DocumentNews::Moved, false) => message::notifications_document_moved(name.to_owned()),
        (DocumentNews::Mentioned, false) => {
            message::notifications_document_mentioned(name.to_owned())
        }
    };
    sentence_of(&said)
}

/// *There is news on this issue*, the sentence for what has no words of its own.
fn news() -> String {
    sentence_of(&Message::from(message::NOTIFICATIONS_NEWS))
}

fn lines_about(
    by: Option<&PersonRef>,
    what: &NotificationWhat,
    kind: NotificationKind,
    region: &Region,
) -> Vec<String> {
    let mut notice = Notice {
        kind,
        who: who(by),
        comment: false,
        changes: Vec::new(),
        notice: None,
        run_done: None,
        renewal: None,
        file: None,
        work_day: None,
        work_times: None,
        file_lock: None,
        administrators_reason: None,
    };
    match what {
        NotificationWhat::Comment { .. } => notice.comment = true,
        NotificationWhat::Changes { fields } => {
            notice.changes = fields
                .iter()
                .map(|change| change_of(by, change, region))
                .collect();
        }
        NotificationWhat::EditNotice { notice: edit, .. } => notice.notice = Some(*edit),
        NotificationWhat::RunEnded { done, .. } => notice.run_done = Some(*done),
        NotificationWhat::IssueIdsFailed { project } => {
            notice.renewal = Some(Renewal {
                project: match project {
                    ProjectLabel::Visible { name, .. } => Some(name.clone()),
                    ProjectLabel::Hidden => None,
                },
            });
        }
        NotificationWhat::File { event, name } => {
            notice.file = Some(FileChange {
                event: Some(*event),
                name: name.clone(),
            });
        }
        NotificationWhat::WorkDayChanged { date, reason } => {
            notice.work_day = Some(WorkDayNotice {
                date: region.date(*date),
                reason: reason.clone(),
            });
        }
        NotificationWhat::WorkTimesChanged { event, first, last } => {
            notice.work_times = Some(WorkTimesNotice {
                event: *event,
                days: first.zip(*last).map_or_else(String::new, |(first, last)| {
                    if first == last {
                        region.date(first)
                    } else {
                        format!("{} – {}", region.date(first), region.date(last))
                    }
                }),
            });
        }
        NotificationWhat::ByAdministrator { reason } => {
            notice.administrators_reason.clone_from(reason);
        }
        NotificationWhat::FileLock { note, .. } => notice.file_lock = Some(*note),
        // A document has a sentence of its own (`document_sentence`).
        NotificationWhat::Plain | NotificationWhat::Document { .. } => {}
    }
    let sentences = notification_sentences(&notice)
        .into_iter()
        .map(|said| said.render());
    match what {
        // A comment is quoted below the sentence that says who wrote it.
        NotificationWhat::Comment { comment } => {
            let lead = sentences.map(|sentence| line_of(&sentence, End::LeadIn));
            lead.chain(std::iter::once(quoted(&comment.text))).collect()
        }
        _ => sentences
            .map(|sentence| line_of(&sentence, End::Sentence))
            .collect(),
    }
}

/// The subject of an e-mail about no issue: the end of a run and a renewal that gave up say what
/// they say, anything else names its kind.
fn subject_without_issue(first: &NotificationItem) -> Message {
    match (&first.what, first.kind) {
        (NotificationWhat::IssueIdsFailed { .. }, _) => {
            Message::from(message::MAIL_SUBJECT_IDS_FAILED)
        }
        (_, NotificationKind::RunEnded) => Message::from(message::MAIL_SUBJECT_RUN),
        (_, kind) => message::mail_subject_notice(Message::from(kind.label()).render()),
    }
}

/// The e-mail for the notifications of one person about one issue (or about no issue), oldest
/// first. `more` says that more waited than the e-mail holds. `region` is how the reader writes
/// days and numbers. `public_url` is the public address of the server, for the link.
/// `None` when there is nothing to say.
#[must_use]
pub(crate) fn compose(
    items: &[NotificationItem],
    more: bool,
    short: bool,
    region: &Region,
    public_url: &str,
) -> Option<Composed> {
    let first = items.first()?;
    let (subject, open) = match &first.issue {
        Some(issue) => (
            subject_of(&match (&issue.title, short) {
                (Some(title), false) => message::mail_subject(message::MailSubject {
                    issue: &issue.key.clone(),
                    title: &title,
                }),
                _ => message::mail_subject_short(issue.key.clone()),
            }),
            message::mail_open(format!("{public_url}{}", app_paths::issue(&issue.key))),
        ),
        // What is not about one issue ends in the notifications, so that is where the link goes.
        None => (
            subject_of(&subject_without_issue(first)),
            message::mail_open_notifications(format!("{public_url}{}", app_paths::NOTIFICATIONS)),
        ),
    };
    // The link of Bugaboo comes first, before any text of a person.
    let mut text = String::new();
    text.push_str(&open.render());
    text.push_str("\n\n");
    for item in items.iter().take(MAIL_ENTRIES_MAX) {
        for line in lines_of(item, short, region) {
            text.push_str(&line);
            text.push('\n');
        }
        // A renewal that gave up says to try again in the project settings: the link is there.
        if let (false, NotificationWhat::IssueIdsFailed { project }) = (short, &item.what)
            && let ProjectLabel::Visible { short_name, .. } = project
        {
            text.push_str(
                &message::mail_open_project_settings(format!(
                    "{public_url}{}",
                    app_paths::project_settings(short_name)
                ))
                .render(),
            );
            text.push('\n');
        }
        text.push('\n');
    }
    if more {
        text.push_str(&Message::from(message::MAIL_LINE_MORE).render());
        text.push_str("\n\n");
    }
    text.push_str(
        &message::mail_footer(message::MailFooter {
            page: &Message::from(message::NAV_NOTIFICATION_SETTINGS).render(),
            settings: &Message::from(message::NAV_MY_SETTINGS).render(),
        })
        .render(),
    );
    text.push('\n');
    Some(Composed { subject, text })
}

#[cfg(test)]
#[path = "compose_tests.rs"]
mod tests;
