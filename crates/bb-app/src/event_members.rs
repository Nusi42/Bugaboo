//! The members of the events that the large dataset writes without the use cases (architecture §11, *Large
//! dataset*). The dataset does not go through the use cases, so it cannot ask them for an event;
//! the use cases build their events with these same functions, so an event of the dataset says what
//! the event of a person says (ADR-0007), and the history and the notifications read both alike.

use bb_core::access::{Assignment, Group};
use bb_core::event::FieldChange;
use bb_core::fields::FieldKey;
use bb_core::files::{Attachment, StoredFile};
use bb_core::id::FieldId;
use bb_core::id::{IssueId, ProjectId, ReleaseId, UserId};
use bb_core::issue::Issue;
use bb_core::own_fields::FieldType;
use bb_core::own_fields_value::FieldValue;
use bb_core::project::Project;
use bb_core::project_release::Release;
use bb_core::relation::Relation;
use bb_core::time::entry::TimeEntry;
use bb_core::version::{FIELD as VERSION, FIRST_VERSION, counted_up};
use bb_core::work_times::record::AwayTime;
use bb_core::work_times::{Share, UsualDays};
use bb_core::workflow::StatusKey;
use bb_core::working_time::Times;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::auth::set_to;
use crate::files::member as file_member;
use crate::issues::member as issue_member;
use crate::member::comment as comment_member;
use crate::member::time_entry as time_member;
use crate::member::work_day as work_day_member;
use crate::member::work_times as work_times_member;
use crate::tags::NameRef;
use crate::tags::labels_changed;
use bb_core::tags::Label;

/// The change of a member of a record from one value to another; none when it stayed.
#[must_use]
pub(crate) fn difference(name: &str, was: Value, now: Value) -> Option<FieldChange> {
    (was != now).then(|| FieldChange {
        field: name.to_owned(),
        before: Some(was),
        after: Some(now),
    })
}

/// A new time entry: its issue, date, length, note, *Billable*, start and then the values of its
/// own fields (`own`). The use case *Add time* and the large dataset build the event with this.
#[must_use]
pub fn time_entry_booked(entry: &TimeEntry, own: Vec<FieldChange>) -> Vec<FieldChange> {
    let mut changes = vec![
        set_to(time_member::ISSUE, json!(entry.issue.to_string())),
        set_to(time_member::DATE, json!(entry.date.to_string())),
        set_to(time_member::MINUTES, json!(entry.minutes)),
    ];
    if !entry.note.is_empty() {
        changes.push(set_to(time_member::NOTE, json!(entry.note)));
    }
    if entry.billable {
        changes.push(set_to(time_member::BILLABLE, json!(true)));
    }
    if let Some(started) = entry.started_at {
        changes.push(set_to(time_member::STARTED_AT, json!(started.to_string())));
    }
    changes.extend(own);
    changes
}

/// A work day made or changed: whose it is, its date, its times before (none for a new day) and
/// after, and its version counting up. The use cases of working hours and the large dataset build
/// the event with this.
#[must_use]
pub fn work_day_recorded(
    person: UserId,
    date: Date,
    before: Option<&Times>,
    after: &Times,
    version_before: Option<i64>,
) -> Vec<FieldChange> {
    let json_of = |times: &Times| json!({ "periods": times.periods, "breaks": times.breaks });
    vec![
        set_to(work_day_member::PERSON, json!(person.to_string())),
        set_to(work_day_member::DATE, json!(date.to_string())),
        FieldChange {
            field: work_day_member::TIMES.to_owned(),
            before: before.map(json_of),
            after: Some(json_of(after)),
        },
        version_before.map_or_else(|| set_to(VERSION, json!(FIRST_VERSION)), counted_up),
    ]
}

/// An away time as an event holds it: its days and half days, never its note.
fn away_json(time: &AwayTime) -> Value {
    json!({
        "first": time.first.to_string(),
        "last": time.last.to_string(),
        "first_afternoon_only": time.first_afternoon_only,
        "last_morning_only": time.last_morning_only,
    })
}

/// An away time entered, changed or removed: whose it is and the away time before (none when it was
/// entered) and after (none when it was removed). The note is no part of it.
#[must_use]
pub fn away_time_recorded(before: Option<&AwayTime>, after: Option<&AwayTime>) -> Vec<FieldChange> {
    let person = after.or(before).map(|time| time.person);
    let mut changes: Vec<FieldChange> = person
        .map(|person| set_to(work_times_member::PERSON, json!(person.to_string())))
        .into_iter()
        .collect();
    changes.push(FieldChange {
        field: work_times_member::AWAY.to_owned(),
        before: before.map(away_json),
        after: after.map(away_json),
    });
    if after.is_some() {
        changes.push(before.map_or_else(
            || set_to(VERSION, json!(FIRST_VERSION)),
            |before| counted_up(before.version),
        ));
    }
    changes
}

/// The usual work days and work hours of a person changed: before (none while the person had none
/// of their own) and after.
#[must_use]
pub fn usual_days_recorded(
    person: UserId,
    before: Option<&UsualDays>,
    after: &UsualDays,
    version_before: i64,
) -> Vec<FieldChange> {
    let json_of = |days: &UsualDays| {
        Value::Array(
            days.days()
                .iter()
                .map(|day| json!({ "works": day.works, "minutes": day.minutes }))
                .collect(),
        )
    };
    vec![
        set_to(work_times_member::PERSON, json!(person.to_string())),
        FieldChange {
            field: work_times_member::USUAL.to_owned(),
            before: before.map(json_of),
            after: Some(json_of(after)),
        },
        if version_before == 0 {
            set_to(VERSION, json!(FIRST_VERSION))
        } else {
            counted_up(version_before)
        },
    ]
}

/// The share of a person in a project changed.
#[must_use]
pub fn share_recorded(
    person: UserId,
    project: ProjectId,
    before: Option<Share>,
    after: Share,
) -> Vec<FieldChange> {
    vec![
        set_to(work_times_member::PERSON, json!(person.to_string())),
        set_to(work_times_member::PROJECT, json!(project.to_string())),
        FieldChange {
            field: work_times_member::SHARE.to_owned(),
            before: before.map(|share| json!(share.percent())),
            after: Some(json!(after.percent())),
        },
    ]
}

/// A new issue: its project, type, title, description, status, priority, who reported it and the
/// people it is assigned to, then the values of its own fields (`own`).
#[must_use]
pub fn issue_created(
    issue: &Issue,
    assigned: &[UserId],
    own: Vec<FieldChange>,
) -> Vec<FieldChange> {
    let mut changes = vec![
        set_to(issue_member::PROJECT, json!(issue.project.to_string())),
        set_to(
            issue_member::ISSUE_TYPE,
            json!(issue.issue_type.to_string()),
        ),
        set_to(issue_member::TITLE, json!(issue.title)),
        set_to(issue_member::DESCRIPTION, json!(issue.description)),
        set_to(issue_member::STATUS, json!(issue.status.as_str())),
        set_to(issue_member::PRIORITY, json!(issue.priority.code())),
        set_to(
            issue_member::REPORTED_BY,
            json!(issue.reported_by.to_string()),
        ),
        set_to(
            issue_member::ASSIGNED_TO,
            json!(assigned.iter().map(ToString::to_string).collect::<Vec<_>>()),
        ),
    ];
    // The dates are members only when the issue was made with them.
    changes.extend(
        issue
            .start_date
            .map(|day| set_to(issue_member::START_DATE, json!(day))),
    );
    changes.extend(
        issue
            .due_date
            .map(|day| set_to(issue_member::DUE_DATE, json!(day))),
    );
    // The estimate is a member only when the issue was made with one.
    changes.extend(
        issue
            .estimated_time
            .map(|estimate| set_to(issue_member::ESTIMATED_TIME, json!(estimate))),
    );
    changes.extend(own);
    changes
}

/// The members of *Found in release* and *Planned for release* of a new issue that was found in
/// `found_in` and is planned for its *Planned for release*, as a new issue of a person writes them;
/// `records` holds every release the issue names. None when it names no release.
#[must_use]
pub fn releases_of_new_issue(
    issue: &Issue,
    found_in: &[ReleaseId],
    records: &[Release],
) -> Vec<FieldChange> {
    crate::issues::IssueReleases::of_new(found_in, records).created(issue)
}

/// The members of a change of an issue that had `version_before`: the ones that changed, then the
/// version counted up. The one place that puts the version after them, for the use cases that
/// change an issue and for the dataset.
#[must_use]
pub(crate) fn issue_counted_up(
    changed: impl IntoIterator<Item = FieldChange>,
    version_before: i64,
) -> Vec<FieldChange> {
    changed
        .into_iter()
        .chain(std::iter::once(counted_up(version_before)))
        .collect()
}

/// The change of the status of an issue; none when it stayed.
#[must_use]
pub(crate) fn status_member(before: &StatusKey, after: &StatusKey) -> Option<FieldChange> {
    (before != after).then(|| issue_member::status_change(before, after))
}

/// A status change of an issue that had `version_before`.
#[must_use]
pub fn status_changed(
    before: &StatusKey,
    after: &StatusKey,
    version_before: i64,
) -> Vec<FieldChange> {
    issue_counted_up(status_member(before, after), version_before)
}

/// A new comment under an issue.
#[must_use]
pub fn comment_written(issue: IssueId, text: &str) -> Vec<FieldChange> {
    vec![
        set_to(comment_member::ISSUE, json!(issue.to_string())),
        set_to(comment_member::TEXT, json!(text)),
    ]
}

/// A tag put on an issue that had `version_before`, with the names of the tags before and after.
#[must_use]
pub fn tag_put_on(before: &[String], after: &[String], version_before: i64) -> Vec<FieldChange> {
    issue_counted_up(
        [crate::tags::names_changed(
            issue_member::TAGS,
            before,
            after,
        )],
        version_before,
    )
}

/// A label put on an issue that had `version_before`, with the labels before and after.
#[must_use]
pub fn label_put_on(before: &[Label], after: &[Label], version_before: i64) -> Vec<FieldChange> {
    let refs = |labels: &[Label]| labels.iter().map(NameRef::from).collect::<Vec<_>>();
    issue_counted_up(
        [labels_changed(&refs(before), &refs(after))],
        version_before,
    )
}

/// An issue put under another one, taken out from under it or moved, when it had
/// `version_before`.
#[must_use]
pub fn parent_changed(
    before: Option<IssueId>,
    after: Option<IssueId>,
    version_before: i64,
) -> Vec<FieldChange> {
    let shown = |id: Option<IssueId>| id.map(|id| json!(id.to_string()));
    issue_counted_up(
        [FieldChange {
            field: issue_member::PARENT.to_owned(),
            before: shown(before),
            after: shown(after),
        }],
        version_before,
    )
}

/// A relation between two issues, as it was added.
#[must_use]
pub fn relation_added(relation: &Relation) -> Vec<FieldChange> {
    crate::relations::relation_changes(relation, true)
}

/// A file put on an issue, or on a comment of it.
#[must_use]
pub fn attachment_added(attachment: &Attachment, file: &StoredFile) -> Vec<FieldChange> {
    let mut changes = vec![
        set_to(file_member::ISSUE, json!(attachment.issue.to_string())),
        set_to(file_member::NAME, json!(attachment.name)),
        set_to(
            file_member::FILE,
            json!(bb_core::hex::encode(file.hash.as_bytes())),
        ),
        set_to(file_member::MEDIA_TYPE, json!(file.media_type.as_str())),
    ];
    if let Some(comment) = attachment.comment {
        changes.push(set_to(file_member::COMMENT, json!(comment.to_string())));
    }
    changes
}

/// Gives a person the handle that others mention them by, as the making of an account does
/// (`reserved` are the handles of groups and roles, which a person does not get).
///
/// # Errors
/// The error of the store, or its "aborted" error when no free handle was found.
pub async fn give_handle<S: crate::auth::AuthStore>(
    transaction: &mut S::Transaction,
    person: &bb_core::person::Person,
    at: jiff::Timestamp,
    reserved: &[String],
) -> Result<(), S::Error> {
    crate::notifications::give_handle::<S>(transaction, person, at, reserved).await
}

/// The change of an own field from `old` to `new` (none is no value), as the event keeps it.
#[must_use]
pub(crate) fn own_change(
    field: FieldId,
    kind: FieldType,
    old: Option<&FieldValue>,
    new: Option<&FieldValue>,
) -> FieldChange {
    FieldChange {
        field: FieldKey::Own(field).code().into_owned(),
        before: old.and_then(|value| value.to_json(kind)),
        after: new.and_then(|value| value.to_json(kind)),
    }
}

/// The value an own field got when its issue was made.
#[must_use]
pub fn own_value_set(field: FieldId, kind: FieldType, value: &FieldValue) -> FieldChange {
    own_change(field, kind, None, Some(value))
}

/// A person who joined: the account was made.
#[must_use]
pub fn person_joined() -> Vec<FieldChange> {
    vec![crate::auth::changed("account")]
}

/// A new project.
#[must_use]
pub fn project_created(project: &Project) -> Vec<FieldChange> {
    vec![
        set_to(
            crate::member::project::SHORT_NAME,
            json!(project.short_name.as_str()),
        ),
        set_to(crate::member::project::NAME, json!(project.name)),
        set_to(
            "parent",
            json!(project.parent.map(|parent| parent.to_string())),
        ),
    ]
}

/// A new group.
#[must_use]
pub fn group_created(group: &Group) -> Vec<FieldChange> {
    vec![set_to(crate::member::group::NAME, json!(group.name))]
}

/// A person put into a group.
#[must_use]
pub fn group_member_added() -> Vec<FieldChange> {
    vec![crate::auth::changed("member")]
}

/// A role given to a person or a group, with where it counts.
#[must_use]
pub fn assignment_given(row: &Assignment) -> Vec<FieldChange> {
    vec![
        set_to("role", json!(row.role.map(|role| role.to_string()))),
        set_to("applies_to", json!(row.applies_to.code())),
    ]
}

/// The value a change of an event sets `field` to, if it has one: the one reading of a member that
/// the readers of events need.
pub(crate) fn value_set<'a>(changes: &'a [FieldChange], field: &str) -> Option<&'a Value> {
    changes
        .iter()
        .find(|change| change.field == field)
        .and_then(|change| change.after.as_ref())
}

/// The text a change of an event sets `field` to, if it has one.
pub(crate) fn text_set<'a>(changes: &'a [FieldChange], field: &str) -> Option<&'a str> {
    value_set(changes, field).and_then(Value::as_str)
}
