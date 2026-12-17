//! The structured answer to a stale version (`edit.version-changed`, ADR-0019 amendment M3): who
//! changed the record, when, which fields, and the values the reader may see now.
//!
//! One place makes it for every route. A use case that finds that the version a person sent is not
//! the version the record has now answers [`AppError::Stale`] (it names the record, where it sits
//! and who asks, and nothing else); `AuthApi` turns that into a [`Conflict`] before it reaches
//! the HTTP layer, and `bb-api` writes the `Conflict` into the problem answer. So a route carries
//! the structured answer without code of its own, and the browser writes the sentence ("Ben
//! changed Priority to Critical 2 minutes ago.") from it, with the reader's field mask and *Who sees
//! people*: an error message has no placeholder (architecture §7, *Errors*).
//!
//! Who changed it comes from the last domain event about the record (ADR-0007), and is shown as the
//! kind *Last changed by* says for the reader (a name, a role, or *Someone*). A value is left out
//! when the reader's role hides the field.

use std::collections::BTreeMap;

use bb_core::ErrorCode;
use bb_core::access::FieldLevel;
use bb_core::event::{DomainEvent, EntityKind, EntityRef, RecordKind};
use bb_core::fields::{Field, FieldKey};
use bb_core::id::{
    AgentId, AgentWorkId, AwayTimeId, DashboardId, FieldId, GroupId, IssueId, IssueTypeId,
    LabelGroupId, LabelId, LayoutId, ProjectId, RelationKindId, RoleId, SavedSearchId,
    StandingRuleId, TagId, ThemeId, TimeEntryId, UserId, WorkDayId, WorkflowId,
};
use bb_core::own_fields::FieldType;
use bb_core::people_kinds::PeopleKind;
use bb_policy::{Evaluation, PeopleContext, PersonRef, Place};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;

use super::records::Shown;
use crate::auth::{AppError, AuthStore, Ctx, fixed_entity, internal};
use bb_core::settings::{BACKUPS_ENCRYPTED, FILES_VIRUS_CHECK, SIGN_UP_POLICY};

use crate::fields::member as fields_member;
use crate::issues::member as issue_member;
use crate::member;

/// A record that a change found at another version than the one the person looked at. It holds
/// only what is needed to find out what happened; `AuthApi` turns it into a [`Conflict`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    /// The record.
    pub record: EntityRef,
    /// Where it sits: its people and fields are shown as the reader may see them there.
    pub place: Place,
    /// The person who asked.
    pub viewer: UserId,
}

/// What changed a record since a person looked at it, as that person may know it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conflict {
    /// The version the record has now: what *Use mine* sends again.
    pub version: Option<i64>,
    /// Who changed it last, as the reader may see them.
    pub changed_by: Option<PersonRef>,
    /// When.
    pub changed_at: Option<Timestamp>,
    /// The fields that change, by name, without the ones the reader may not see.
    pub fields: Vec<String>,
    /// The values those fields have now.
    pub current: BTreeMap<String, Value>,
}

impl AppError {
    /// A stale version of `record`, found by a change of `viewer` at `place`.
    #[must_use]
    pub fn stale(record: EntityRef, place: Place, viewer: UserId) -> Self {
        Self::Stale(Box::new(Stale {
            record,
            place,
            viewer,
        }))
    }

    /// The same error, with the record it is about when it is a plain version conflict: the
    /// place for a change that only learns of the conflict inside its transaction.
    #[must_use]
    pub fn about(self, record: &EntityRef, place: Place, viewer: UserId) -> Self {
        match self {
            Self::Refused(ErrorCode::VersionChanged) => Self::stale(record.clone(), place, viewer),
            other => other,
        }
    }
}

/// The record with this ID, looked up by `look`, or `None` when the ID is no ID of that kind.
async fn found<I, T, E, Looking: Future<Output = Result<Option<T>, E>>>(
    id: Option<I>,
    look: impl FnOnce(I) -> Looking,
) -> Result<Option<T>, E> {
    match id {
        Some(id) => look(id).await,
        None => Ok(None),
    }
}

/// How the change of a field of a record that `bb-app` keeps itself is shown: only what is no
/// personal data and no hidden project. Every other field stays out.
fn shown_by_us(kind: &EntityKind, field: &str) -> Shown {
    let plain: &[&str] = if *kind == EntityKind::from(RecordKind::Project) {
        &[member::project::NAME, member::project::SHORT_NAME]
    } else if *kind == EntityKind::from(RecordKind::Group) {
        &[member::group::NAME]
    } else if *kind == EntityKind::from(RecordKind::Role) {
        &[
            member::role::NAME,
            member::role::PERMISSIONS,
            member::role::TWO_STEP,
        ]
    } else if *kind == EntityKind::from(RecordKind::Issue) {
        // What a change of an issue holds and is no list of people: who is assigned stays out
        // until the conflict can show a list of people (M3-F32).
        &[
            issue_member::ISSUE_TYPE,
            issue_member::TITLE,
            issue_member::DESCRIPTION,
            issue_member::STATUS,
            issue_member::PRIORITY,
            issue_member::START_DATE,
            issue_member::DUE_DATE,
        ]
    } else if *kind == EntityKind::from(RecordKind::IssueType) {
        &[
            issue_member::issue_type::NAME,
            issue_member::issue_type::ICON,
            issue_member::issue_type::RETIRED,
        ]
    } else if *kind == EntityKind::from(RecordKind::Comment) {
        &[member::comment::TEXT]
    } else if *kind == EntityKind::from(RecordKind::Field) {
        &[fields_member::NAME, fields_member::RETIRED]
    } else if *kind == EntityKind::from(RecordKind::RelationKind) {
        &[
            member::relation_kind::FORWARD,
            member::relation_kind::BACKWARD,
            member::relation_kind::DATE_EFFECT,
            member::relation_kind::RETIRED,
        ]
    } else if *kind == EntityKind::from(RecordKind::LabelGroup) {
        &[
            member::label_group::NAME,
            member::label_group::PICK_ONE,
            member::label_group::RETIRED,
        ]
    } else if *kind == EntityKind::from(RecordKind::Label) {
        &[
            member::label::NAME,
            member::label::COLOR,
            member::label::RETIRED,
        ]
    } else if *kind == EntityKind::from(RecordKind::Release) {
        &[
            crate::releases::member::NAME,
            crate::releases::member::RELEASE_DATE,
            crate::releases::member::STATE,
            crate::releases::member::RELEASED_ON,
        ]
    } else if *kind == EntityKind::from(RecordKind::DocumentFolder)
        || *kind == EntityKind::from(RecordKind::Document)
    {
        // The text of a page is what a person wrote: *Compare and save* reads it from the page.
        &[
            crate::documents::member::NAME,
            crate::documents::member::FOLDER,
        ]
    } else if *kind == EntityKind::from(RecordKind::ReadyMadePage) {
        // The text is what a person wrote: *Compare and save* reads it from the page.
        &[
            crate::documents::ready_made_member::NAME,
            crate::documents::ready_made_member::POSITION,
        ]
    } else if *kind == EntityKind::from(RecordKind::Theme) {
        &[member::theme::NAME, member::theme::VALUES]
    } else if *kind == EntityKind::from(RecordKind::Setting) {
        &[
            member::sign_up_policy::ENABLED,
            member::sign_up_policy::DOMAINS,
        ]
    } else {
        &[]
    };
    if plain.contains(&field) {
        Shown::Plain
    } else {
        Shown::Hidden
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The kind of an own field that a change of an issue or a project names, when the reader may
    /// see the field on that record (on its issue type, for an issue); `None` when the key is no
    /// own field of the record or the reader may not see it (CF-06).
    async fn own_field_shown(
        &self,
        viewer: &Evaluation,
        record: &EntityRef,
        key: FieldKey,
    ) -> Result<Option<FieldType>, AppError> {
        let Some(field) = key.own() else {
            return Ok(None);
        };
        if record.kind != EntityKind::from(RecordKind::Issue)
            && record.kind != EntityKind::from(RecordKind::Project)
        {
            return Ok(None);
        }
        let issue_type = self.issue_type_of(record).await?;
        if viewer.field_level_for(issue_type, key) < FieldLevel::CanSee {
            return Ok(None);
        }
        Ok(self
            .field_catalogue()
            .await?
            .iter()
            .find(|definition| definition.field.id == field)
            .map(|definition| definition.field.kind))
    }

    /// The issue type of the record when it is an issue that is still there: the mask of a reader
    /// is the mask of this type (ADR-0027).
    async fn issue_type_of(&self, record: &EntityRef) -> Result<Option<IssueTypeId>, AppError> {
        if record.kind != EntityKind::from(RecordKind::Issue) {
            return Ok(None);
        }
        let Ok(id) = IssueId::from_bytes(record.id.to_bytes()) else {
            return Ok(None);
        };
        Ok(self
            .store()
            .issue(id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .map(|found| found.issue_type))
    }

    /// The version the record has now, if it is still there and the person may know about it: one
    /// table, by kind of record, for every route that takes a version (the kinds `bb-app` keeps
    /// itself) and the kinds the program adds (`EditableRecords`).
    /// The version of a dashboard, told only to its maker: it is changed by its maker alone, like
    /// a saved search (`own_dashboard`), and one in the trash is not there.
    async fn dashboard_version(
        &self,
        stale: &Stale,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        Ok(found(DashboardId::from_bytes(bytes).ok(), |id| {
            self.store().dashboard(id)
        })
        .await
        .map_err(|error| internal::<S>(&error))?
        .filter(|dashboard| dashboard.maker == stale.viewer && dashboard.deleted_at.is_none())
        .map(|dashboard| dashboard.version))
    }

    /// The version of a setting that has one: the sign-up policy, the virus check, the encryption of
    /// backups and the marks Never sent to AI.
    async fn setting_version(&self, record: &EntityRef) -> Result<Option<i64>, AppError> {
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        let is = |key| Ok::<_, AppError>(*record == fixed_entity(RecordKind::Setting, key)?);
        if is(SIGN_UP_POLICY)? {
            return Ok(Some(store.sign_up_policy_version().await.map_err(failed)?));
        }
        if is(FILES_VIRUS_CHECK.definition().key())? {
            return Ok(Some(store.virus_check_version().await.map_err(failed)?));
        }
        if is(BACKUPS_ENCRYPTED.definition().key())? {
            return Ok(Some(
                store.backup_encryption_version().await.map_err(failed)?,
            ));
        }
        self.never_sent_version(record).await
    }

    async fn version_now(&self, stale: &Stale) -> Result<Option<i64>, AppError> {
        let record = &stale.record;
        let bytes = record.id.to_bytes();
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        let Some(kind) = RecordKind::from_code(record.kind.as_str()) else {
            return self.version_by_kind(stale).await;
        };
        let version = match kind {
            RecordKind::Project => found(ProjectId::from_bytes(bytes).ok(), |id| store.project(id))
                .await
                .map_err(failed)?
                .map(|project| project.version),
            RecordKind::Group => found(GroupId::from_bytes(bytes).ok(), |id| store.group(id))
                .await
                .map_err(failed)?
                .map(|group| group.version),
            RecordKind::Setting => self.setting_version(record).await?,
            RecordKind::IssueType => found(IssueTypeId::from_bytes(bytes).ok(), |id| {
                store.issue_type(id)
            })
            .await
            .map_err(failed)?
            .map(|found| found.version),
            RecordKind::Issue => found(IssueId::from_bytes(bytes).ok(), |id| store.issue(id))
                .await
                .map_err(failed)?
                .filter(|issue| issue.deleted_at.is_none())
                .map(|issue| issue.version),
            RecordKind::Role => found(RoleId::from_bytes(bytes).ok(), |id| store.role(id))
                .await
                .map_err(failed)?
                .map(|found| found.role.version),
            RecordKind::Field
            | RecordKind::RelationKind
            | RecordKind::Layout
            | RecordKind::Workflow
            | RecordKind::LabelGroup
            | RecordKind::Label
            | RecordKind::Tag => self.version_in_list(kind, bytes).await?,
            RecordKind::Comment => self
                .comment_facts(stale.viewer, record)
                .await?
                .map(|facts| facts.version),
            // A saved search is private to its maker: nobody else is told its version. The
            // filter mirrors `own_search` (only the maker changes it, never in the trash),
            // which made this stale record; `Stale` holds no actor to call it with.
            RecordKind::SavedSearch => found(SavedSearchId::from_bytes(bytes).ok(), |id| {
                store.saved_search(id)
            })
            .await
            .map_err(failed)?
            .filter(|search| search.maker == stale.viewer && search.deleted_at.is_none())
            .map(|search| search.version),
            RecordKind::Dashboard => self.dashboard_version(stale, bytes).await?,
            // A theme is told to whoever may know it (`known_to`): a personal theme to its maker,
            // a saved theme for everyone to everybody, and one for everyone never saved to its
            // maker and to who holds *Change organization settings*, who may save or delete it.
            RecordKind::Theme => {
                let held = self.evaluate(stale.viewer, Place::Organization).await?;
                found(ThemeId::from_bytes(bytes).ok(), |id| store.own_theme(id))
                    .await
                    .map_err(failed)?
                    .filter(|theme| crate::themes::known_to(theme, stale.viewer, &held))
                    .map(|theme| theme.version)
            }
            // A release is told to whoever sees its project (ADR-0049, decision 5); one in the
            // trash is not there.
            RecordKind::Release | RecordKind::DocumentFolder | RecordKind::Document => {
                self.version_in_a_project(stale, kind).await?
            }
            RecordKind::Timer | RecordKind::TimeEntry => {
                self.own_time_version(stale, kind, bytes).await?
            }
            RecordKind::AwayTime | RecordKind::WorkTimes => {
                self.work_times_version(kind, bytes).await?
            }
            // An agent is its person's own: nobody else is told its version. One of the
            // organization was changed by an administrator, who is the only one told it is stale.
            RecordKind::Agent => found(AgentId::from_bytes(bytes).ok(), |id| store.agent(id))
                .await
                .map_err(failed)?
                .filter(|agent| agent.person.is_none() || agent.person == Some(stale.viewer))
                .map(|agent| agent.version),
            RecordKind::AgentWork | RecordKind::StandingRule => {
                self.agent_record_version(stale, kind, bytes).await?
            }
            // Only a person who may change the day was told it is stale (`working_hours`).
            RecordKind::WorkDay => found(WorkDayId::from_bytes(bytes).ok(), |id| {
                store.work_day_by_id(id)
            })
            .await
            .map_err(failed)?
            .map(|stored| stored.day.version),
            _ => return self.version_by_kind(stale).await,
        };
        Ok(version)
    }

    /// The version of a timer or of a time entry. A timer and a time entry are their person's own:
    /// nobody else is told their version.
    async fn own_time_version(
        &self,
        stale: &Stale,
        kind: RecordKind,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        Ok(if kind == RecordKind::Timer {
            found(UserId::from_bytes(bytes).ok(), |id| store.timer(id))
                .await
                .map_err(failed)?
                .filter(|timer| timer.person == stale.viewer)
                .map(|timer| timer.version)
        } else {
            found(TimeEntryId::from_bytes(bytes).ok(), |id| {
                store.time_entry(id)
            })
            .await
            .map_err(failed)?
            .filter(|entry| entry.person == stale.viewer)
            .map(|entry| entry.version)
        })
    }

    /// The version of an away time, or of the usual work days of a person: only a person who may
    /// change them was told they are stale (`work_times`).
    async fn work_times_version(
        &self,
        kind: RecordKind,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        Ok(if kind == RecordKind::AwayTime {
            found(AwayTimeId::from_bytes(bytes).ok(), |id| store.away_time(id))
                .await
                .map_err(failed)?
                .map(|time| time.version)
        } else {
            found(UserId::from_bytes(bytes).ok(), |id| store.usual_days(id))
                .await
                .map_err(failed)?
                .map(|stored| stored.version)
        })
    }

    /// The version of work on an issue, told to the people who answer for it, or of a standing
    /// rule, told to its person.
    async fn agent_record_version(
        &self,
        stale: &Stale,
        kind: RecordKind,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        Ok(if kind == RecordKind::AgentWork {
            let id = AgentWorkId::from_bytes(bytes).ok();
            match found(id, |id| store.issue_work(id)).await.map_err(failed)? {
                Some(work)
                    if store
                        .people_of_work(work.id)
                        .await
                        .map_err(failed)?
                        .contains(&stale.viewer) =>
                {
                    Some(work.version)
                }
                _ => None,
            }
        } else {
            found(StandingRuleId::from_bytes(bytes).ok(), |id| {
                store.standing_rule(id)
            })
            .await
            .map_err(failed)?
            .filter(|rule| rule.person == stale.viewer)
            .map(|rule| rule.version)
        })
    }

    /// The version of a release, told to whoever sees its project; one in the trash is not there.
    async fn release_version(
        &self,
        stale: &Stale,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        let release = found(bb_core::id::ReleaseId::from_bytes(bytes).ok(), |id| {
            self.store().release(id)
        })
        .await
        .map_err(|error| internal::<S>(&error))?
        .filter(|release| release.deleted_at.is_none());
        Ok(match release {
            Some(release) => self
                .evaluate(stale.viewer, Place::Project(release.project))
                .await?
                .sees_project()
                .then_some(release.version),
            None => None,
        })
    }

    /// The version of a record that is told to whoever sees it in its project: a release to whoever
    /// sees the project, a folder or a document to whoever sees the documents of the project
    /// (ADR-0051, decision 7). One in the trash is not there.
    async fn version_in_a_project(
        &self,
        stale: &Stale,
        kind: RecordKind,
    ) -> Result<Option<i64>, AppError> {
        if kind == RecordKind::Release {
            self.release_version(stale, stale.record.id.to_bytes())
                .await
        } else {
            self.document_version_now(stale.viewer, &stale.record).await
        }
    }

    /// The version of a field, a kind of relation, a layout, a group of labels, a label or a tag.
    async fn version_in_list(
        &self,
        kind: RecordKind,
        bytes: [u8; 16],
    ) -> Result<Option<i64>, AppError> {
        let store = self.store();
        let failed = |error| internal::<S>(&error);
        Ok(match kind {
            RecordKind::Field => {
                let id = FieldId::from_bytes(bytes).ok();
                let definitions = self.field_catalogue().await?;
                definitions
                    .iter()
                    .find(|definition| Some(definition.field.id) == id)
                    .map(|definition| definition.field.version)
            }
            RecordKind::RelationKind => {
                let id = RelationKindId::from_bytes(bytes).ok();
                store
                    .relation_kinds()
                    .await
                    .map_err(failed)?
                    .iter()
                    .find(|kind| Some(kind.id) == id)
                    .map(|kind| kind.version)
            }
            RecordKind::Layout => found(LayoutId::from_bytes(bytes).ok(), |id| {
                store.stored_layout(id)
            })
            .await
            .map_err(failed)?
            .map(|stored| stored.layout.version),
            RecordKind::Workflow => found(WorkflowId::from_bytes(bytes).ok(), |id| {
                store.stored_workflow(id)
            })
            .await
            .map_err(failed)?
            .map(|stored| stored.workflow.version),
            RecordKind::LabelGroup => {
                let id = LabelGroupId::from_bytes(bytes).ok();
                store
                    .label_groups()
                    .await
                    .map_err(failed)?
                    .iter()
                    .find(|group| Some(group.id) == id)
                    .map(|group| group.version)
            }
            RecordKind::Label => {
                let id = LabelId::from_bytes(bytes).ok();
                store
                    .labels()
                    .await
                    .map_err(failed)?
                    .iter()
                    .find(|label| Some(label.id) == id)
                    .map(|label| label.version)
            }
            RecordKind::Tag => {
                let id = TagId::from_bytes(bytes).ok();
                store
                    .tags()
                    .await
                    .map_err(failed)?
                    .iter()
                    .find(|tag| Some(tag.id) == id)
                    .map(|tag| tag.version)
            }
            _ => None,
        })
    }

    /// The version of a kind of record the program adds to the services (`EditableRecords`).
    async fn version_by_kind(&self, stale: &Stale) -> Result<Option<i64>, AppError> {
        // A ready-made page is read by everybody signed in.
        if stale.record.kind == EntityKind::from(RecordKind::ReadyMadePage) {
            return Ok(self
                .ready_made_facts(&stale.record)
                .await?
                .map(|facts| facts.version));
        }
        Ok(self
            .services
            .records
            .look_up(stale.viewer, &stale.record)
            .await?
            .map(|facts| facts.version))
    }

    /// Makes the conflict out of a stale record. If anything fails on the way, the person still gets
    /// the plain `edit.version-changed`: a conflict is never turned into another error.
    pub(crate) async fn conflict_of(&self, stale: &Stale) -> AppError {
        match self.try_conflict(stale).await {
            Ok(conflict) => AppError::Conflict(Box::new(conflict)),
            Err(error) => {
                tracing::warn!(cause = %error, "the conflict answer could not be made; the plain refusal is sent");
                AppError::Refused(ErrorCode::VersionChanged)
            }
        }
    }

    async fn try_conflict(&self, stale: &Stale) -> Result<Conflict, AppError> {
        let viewer = self.evaluate(stale.viewer, stale.place).await?;
        let context = match stale.place {
            Place::Organization => PeopleContext::Management,
            Place::Project(_) => PeopleContext::Ordinary,
        };
        // The newest event that counted the version up: events about a lock, a member of a group
        // or a level change the log of the record but not what the reader looked at.
        let last = self
            .store()
            .latest_version_event_about(&stale.record)
            .await
            .map_err(|error| internal::<S>(&error))?;
        let changed_by = match last.as_ref().and_then(|event| event.actor.account()) {
            Some(person) => Some(
                self.person_ref(&viewer, PeopleKind::LastChangedBy, context, person)
                    .await?,
            ),
            None => last.as_ref().map(|_| PersonRef::Someone),
        };
        let (fields, current) = match &last {
            Some(event) => {
                self.shown_changes(&viewer, context, &stale.record, event)
                    .await?
            }
            None => Default::default(),
        };
        Ok(Conflict {
            version: self.version_now(stale).await?,
            changed_by,
            changed_at: last.map(|event| event.time),
            fields,
            current,
        })
    }

    /// The names of the fields an event changed and the values they have after it, as the reader
    /// may see them: what the kind of the record shows, left out where the role of the reader
    /// hides a field of the catalogue, and a person as a `PersonRef`.
    async fn shown_changes(
        &self,
        viewer: &Evaluation,
        context: PeopleContext,
        record: &EntityRef,
        event: &DomainEvent,
    ) -> Result<(Vec<String>, BTreeMap<String, Value>), AppError> {
        let mask = viewer.field_mask_for(self.issue_type_of(record).await?);
        let mut fields = Vec::new();
        let mut current = BTreeMap::new();
        for change in event
            .changes
            .iter()
            .filter(|change| change.field != bb_core::version::FIELD)
        {
            // The value of an own field goes through the reader's mask; a person, group or issue in
            // it is not shown by its ID, only that the field changed.
            if let Some(key) = FieldKey::from_code(&change.field).filter(|key| key.own().is_some())
            {
                if let Some(kind) = self.own_field_shown(viewer, record, key).await? {
                    fields.push(change.field.clone());
                    if let (Some(value), false) = (
                        &change.after,
                        matches!(
                            kind,
                            FieldType::Person
                                | FieldType::People
                                | FieldType::Group
                                | FieldType::Issue
                        ),
                    ) {
                        current.insert(change.field.clone(), value.clone());
                    }
                }
                continue;
            }
            let shown = match shown_by_us(&record.kind, &change.field) {
                Shown::Hidden => self.services.records.shows(record, &change.field),
                known => known,
            };
            let mask_hides =
                Field::from_code(&change.field).is_some_and(|field| !mask.can_see(field));
            if shown == Shown::Hidden || mask_hides {
                continue;
            }
            fields.push(change.field.clone());
            let value = match (&change.after, shown) {
                (Some(value), Shown::Plain) => Some(value.clone()),
                (Some(Value::String(id)), Shown::Person(kind)) => match id.parse::<UserId>() {
                    Ok(person) => {
                        let seen = self.person_ref(viewer, kind, context, person).await?;
                        Some(
                            serde_json::to_value(seen)
                                .map_err(|error| AppError::Internal(error.to_string()))?,
                        )
                    }
                    Err(_) => None,
                },
                (Some(Value::Null), Shown::Person(_)) => Some(Value::Null),
                _ => None,
            };
            if let Some(value) = value {
                current.insert(change.field.clone(), value);
            }
        }
        Ok((fields, current))
    }
}
