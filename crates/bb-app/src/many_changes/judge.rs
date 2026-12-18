//! Judging one issue of a selection (ISS-09): the one evaluation that the preview shows and the
//! change acts on.
//!
//! Each issue is judged on its own, by the same functions the single changes use (the permission,
//! the field levels, the rules of the change, the rules of a move), so what the preview says about
//! an issue is what the change then does to it. An issue that cannot be changed is skipped with a
//! reason a person can read; an issue that changed after the preview is named and left alone.

use bb_core::ErrorCode;
use bb_core::event::FieldChange;
use bb_core::id::{IssueId, LabelId};
use bb_core::issue::Issue;
use bb_core::many_changes::SkipReason;
use bb_policy::Evaluation;
use serde_json::json;
use std::sync::Arc;

use super::types::{ManyChange, ManyChangeAction, ManyChangeNote};
use crate::access::Actor;
use crate::auth::AppError;
use crate::auth::{AuthStore, Ctx};
use crate::issues::member;
use crate::relations::{AddRelation, IssueLine, LineMaker};

/// What one issue of the selection is asked.
pub(super) struct Probe<'a> {
    /// What the person asked for the issue by.
    pub(super) address: &'a str,
    /// The version the preview read; none while the preview itself is made.
    pub(super) version: Option<i64>,
}

/// The fields of an issue that a change would change.
pub(super) struct FieldsPlan {
    pub(super) issue: Issue,
    pub(super) held: Arc<Evaluation>,
    pub(super) changes: Vec<FieldChange>,
    /// What the preview says besides the fields.
    pub(super) notes: Vec<ManyChangeNote>,
}

/// What a change to an issue would do, before it is shown or made.
pub(super) enum Planned {
    /// Fields of the issue change, as this person holds them in the project of the issue.
    Fields(Box<FieldsPlan>),
    /// A relation to another issue is added.
    Relation { name: String, other: Box<Issue> },
    /// The issue is put into the trash.
    Trash,
}

/// What the judgment of one issue says.
pub(super) enum Judged {
    /// The change would be made.
    Change(Planned),
    /// The issue is left alone.
    Skip(SkipReason),
}

/// An issue judged: as the person sees it, the version read, and what will happen.
pub(super) struct Judgment {
    pub(super) issue: Option<IssueLine>,
    pub(super) version: Option<i64>,
    pub(super) judged: Judged,
}

impl Judgment {
    fn skipped(issue: Option<IssueLine>, version: Option<i64>, reason: SkipReason) -> Self {
        Self {
            issue,
            version,
            judged: Judged::Skip(reason),
        }
    }
}

/// What the whole selection shares: who asks, with what session, and what is done.
pub(super) struct Selection<'a> {
    pub(super) actor: &'a Actor,
    /// The secret of the session of the request (for the use cases that are run for each issue).
    pub(super) token: &'a str,
    pub(super) action: &'a ManyChangeAction,
    /// The issue at the other end of a relation, found once.
    pub(super) other: Option<IssueId>,
}

/// The reason an issue is left alone for the error a single change gives, or the error itself when
/// it is no reason (the store broke): that stops the whole change.
///
/// # Errors
/// The error, when it is no reason to skip one issue.
pub(crate) fn skip_of(error: AppError) -> Result<SkipReason, AppError> {
    let reason = match &error {
        AppError::Stale(_) => Some(SkipReason::ChangedSince),
        // A refusal about one field is the same reason as without the field.
        AppError::Refused(code) | AppError::RefusedAtField { code, .. } => reason_of(*code),
        AppError::DependencyLoop { .. } => reason_of(ErrorCode::RelationDependencyLoop),
        _ => None,
    };
    reason.ok_or(error)
}

/// The refusals of the single change that have a reason of their own. The `field.*` refusals are one
/// reason too ([`ErrorCode::is_field_rule`]).
const WORDED: [(ErrorCode, SkipReason); 14] = [
    (ErrorCode::VersionChanged, SkipReason::ChangedSince),
    (ErrorCode::NotFound, SkipReason::NotFound),
    (ErrorCode::Forbidden, SkipReason::NotAllowed),
    (ErrorCode::FieldNotHere, SkipReason::FieldMissing),
    (ErrorCode::WorkflowNoSuchChange, SkipReason::Workflow),
    (ErrorCode::WorkflowNotForYou, SkipReason::Workflow),
    (ErrorCode::WorkflowNotNamed, SkipReason::Workflow),
    (ErrorCode::WorkflowOnlyIf, SkipReason::Workflow),
    (ErrorCode::WorkflowCannotFill, SkipReason::Workflow),
    (ErrorCode::TagNotHere, SkipReason::TagNotHere),
    (ErrorCode::LabelNotOffered, SkipReason::LabelNotHere),
    (ErrorCode::RelationExists, SkipReason::RelationExists),
    (ErrorCode::LimitReached, SkipReason::LimitReached),
    (ErrorCode::IssueStartAfterDue, SkipReason::FieldRule),
];

/// Every other refusal says the single change would not take this issue as it is and has no word of
/// its own. The codes are listed, so a new one is a decision made here: a test fails until it is in
/// [`WORDED`] or in this list.
const UNWORDED: [ErrorCode; 140] = [
    ErrorCode::ReleaseNameTaken,
    ErrorCode::ReleaseNotOffered,
    ErrorCode::ReleaseInUse,
    ErrorCode::ReleaseReasonNeeded,
    ErrorCode::ReleasesTooMany,
    ErrorCode::DashboardTooManyBoxes,
    ErrorCode::DocumentNameTaken,
    ErrorCode::DocumentIntoItself,
    ErrorCode::DocumentFolderInTrash,
    ErrorCode::DocumentsTooMany,
    ErrorCode::DocumentFolderFull,
    ErrorCode::DocumentRestrictionTooWide,
    ErrorCode::DocumentRestrictionWouldLift,
    ErrorCode::DocumentKeptFromAiNeedsGroup,
    ErrorCode::GroupRestrictsDocuments,
    ErrorCode::DocumentKeepTooShort,
    ErrorCode::DocumentFileLocked,
    ErrorCode::DocumentVersionNewest,
    ErrorCode::DocumentVersionKept,
    ErrorCode::AgentWorkOpen,
    ErrorCode::AgentWorkNotReady,
    ErrorCode::AgentWorkBudget,
    ErrorCode::AgentHandOverTooDeep,
    ErrorCode::WrongCredentials,
    ErrorCode::ChoiceNumberTaken,
    ErrorCode::WrongSecondStepCode,
    ErrorCode::WrongSetupCode,
    ErrorCode::PasswordNeeded,
    ErrorCode::PasswordTooShort,
    ErrorCode::PasswordBreached,
    ErrorCode::InvitationInvalid,
    ErrorCode::MailRejected,
    ErrorCode::MailUnavailable,
    ErrorCode::MailOff,
    ErrorCode::MailInsecure,
    ErrorCode::AiOff,
    ErrorCode::AiUnavailable,
    ErrorCode::AiAgreementNeeded,
    ErrorCode::AiNotSetUp,
    ErrorCode::AiAddressInvalid,
    ErrorCode::AiAddressNotEncrypted,
    ErrorCode::AiProposalInvalid,
    ErrorCode::HandleChangedLately,
    ErrorCode::SignUpRefused,
    ErrorCode::PasskeyRejected,
    ErrorCode::SecondStepRequired,
    ErrorCode::AccessKeyNotAllowed,
    ErrorCode::NotSignedIn,
    ErrorCode::CannotLift,
    ErrorCode::WouldLockOut,
    ErrorCode::TooMuch,
    ErrorCode::RoleInUse,
    ErrorCode::PersonNotSwitchedOff,
    ErrorCode::PersonNotActive,
    ErrorCode::AssignmentConflict,
    ErrorCode::SettingLocked,
    ErrorCode::BackupRunning,
    ErrorCode::BackupNoRoom,
    ErrorCode::BackupKeysNotExported,
    ErrorCode::BackupExportNotConfirmed,
    ErrorCode::SettingHostsNotBare,
    ErrorCode::SettingUnknownTimeZone,
    ErrorCode::SettingContactNotAnAddress,
    ErrorCode::SettingFolderNotLocal,
    ErrorCode::MoveLiftsNoAccess,
    ErrorCode::MoveIntoItself,
    ErrorCode::ProjectTooDeep,
    ErrorCode::MovePreviewChanged,
    ErrorCode::KeepPastChanged,
    ErrorCode::ParentCircle,
    ErrorCode::ParentTooDeep,
    ErrorCode::IssueTypeRetired,
    ErrorCode::IssueTypeNotOffered,
    ErrorCode::PickOneConflict,
    ErrorCode::WorkflowStatusInUse,
    ErrorCode::WorkflowInvalid,
    ErrorCode::ExportWaiting,
    ErrorCode::ExportReasonNeeded,
    ErrorCode::CorrectionReasonNeeded,
    ErrorCode::CorrectionOwnProfile,
    ErrorCode::EmailChangeNeedsMail,
    ErrorCode::EmailChangeLinkInvalid,
    ErrorCode::EmailTaken,
    ErrorCode::TimerRunning,
    ErrorCode::TimerNotRunning,
    ErrorCode::TimerStartInFuture,
    ErrorCode::TimerStartBeforeLastEntry,
    ErrorCode::TimerTooLong,
    ErrorCode::TimerTooFast,
    ErrorCode::TooManyTimeEntries,
    ErrorCode::TimeEntryTooShort,
    ErrorCode::TimeEntryTooLong,
    ErrorCode::TimeNoteTooLong,
    ErrorCode::FileTooBig,
    ErrorCode::FileTypeBlocked,
    ErrorCode::FileWrongPart,
    ErrorCode::FileIncomplete,
    ErrorCode::FileNoRoom,
    ErrorCode::FileWaitingForCheck,
    ErrorCode::FileHeldBack,
    ErrorCode::VirusCheckNoAnswer,
    ErrorCode::VirusCheckAddressInvalid,
    ErrorCode::VirusCheckFilesWaiting,
    ErrorCode::NameTaken,
    ErrorCode::InvalidRequest,
    ErrorCode::UnknownField,
    ErrorCode::BadCursor,
    ErrorCode::LimitOutOfRange,
    ErrorCode::WrongOrigin,
    ErrorCode::WrongToken,
    ErrorCode::MethodNotAllowed,
    ErrorCode::TimedOut,
    ErrorCode::TooLarge,
    ErrorCode::EditLockLost,
    ErrorCode::EditTakenOver,
    ErrorCode::EditInProgress,
    ErrorCode::SearchInvalid,
    ErrorCode::SearchTooSlow,
    ErrorCode::TooManyRequests,
    ErrorCode::WorkDayLeftOpen,
    ErrorCode::WorkDayRunning,
    ErrorCode::WorkDayNotRunning,
    ErrorCode::BreakRunning,
    ErrorCode::NoBreakRunning,
    ErrorCode::NotAWorkDay,
    ErrorCode::WorkDayInTheFuture,
    ErrorCode::ReasonNeeded,
    ErrorCode::TotalsOnly,
    ErrorCode::Internal,
    ErrorCode::KeepYearsTooShort,
    ErrorCode::RelationDependencyLoop,
    ErrorCode::RelationKindDateEffectMost,
    ErrorCode::RelationKindNoDirection,
    ErrorCode::ThemeValueRefused,
    ErrorCode::ThemeHardToRead,
    ErrorCode::ThemesForEveryoneMost,
    ErrorCode::PersonalThemesMost,
    ErrorCode::AwayTimeInvalid,
    ErrorCode::WorkHoursInvalid,
    ErrorCode::ShareInvalid,
];

/// The code of a busy database ([`AppError::is_busy`]): a fact of the moment and not of the issue.
/// It is no reason to leave an issue alone; the step fails and the queue tries it again.
const BUSY: ErrorCode = ErrorCode::Unavailable;

/// The reason an issue is left alone for a refusal of the single change; none for a busy database.
fn reason_of(code: ErrorCode) -> Option<SkipReason> {
    // The database being busy and an agent that reached its limit are no reason to leave an issue
    // alone: they stop the whole change.
    if code == BUSY || code == ErrorCode::AgentLimitReached {
        return None;
    }
    if let Some((_, reason)) = WORDED.iter().find(|(worded, _)| *worded == code) {
        return Some(*reason);
    }
    if code.is_field_rule() {
        return Some(SkipReason::FieldRule);
    }
    debug_assert!(UNWORDED.contains(&code), "{code:?} has no decision here");
    Some(SkipReason::NotValid)
}

/// A judged change turned into a reason to skip the issue, when the single change would have
/// refused it.
///
/// # Errors
/// The error, when it is no reason to skip one issue.
fn or_skip(result: Result<Judged, AppError>) -> Result<Judged, AppError> {
    match result {
        Err(error) => Ok(Judged::Skip(skip_of(error)?)),
        judged => judged,
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Judges one issue of the selection. `maker` makes the line of the issue.
    pub(super) async fn judge_item(
        &self,
        selection: &Selection<'_>,
        probe: &Probe<'_>,
        maker: &mut LineMaker,
    ) -> Result<Judgment, AppError> {
        let actor = selection.actor;
        let (issue, held) = match self.visible_issue(actor, probe.address).await {
            Ok(found) => found,
            Err(AppError::Refused(ErrorCode::NotFound)) => {
                return Ok(Judgment::skipped(None, None, SkipReason::NotFound));
            }
            Err(other) => return Err(other),
        };
        let line = self.line_of(actor, maker, &issue).await?;
        let version = Some(issue.version);
        if probe.version.is_some_and(|read| read != issue.version) {
            return Ok(Judgment::skipped(line, version, SkipReason::ChangedSince));
        }
        let judged = match selection.action {
            ManyChangeAction::Change { change } => {
                or_skip(self.judge_change(selection, change, &issue).await)?
            }
            ManyChangeAction::Move { project } => {
                or_skip(self.judge_move(actor, project, &issue, held).await)?
            }
            ManyChangeAction::AddLabel { label } => {
                or_skip(self.judge_label(actor, *label, &issue, held).await)?
            }
            ManyChangeAction::AddRelation { .. } => {
                or_skip(self.judge_relation(selection, &issue).await)?
            }
            ManyChangeAction::Delete => or_skip(
                self.issue_to_delete(actor, &issue.id.to_string())
                    .await
                    .map(|_| Judged::Change(Planned::Trash)),
            )?,
        };
        Ok(Judgment {
            issue: line,
            version,
            judged,
        })
    }

    /// Whether the workflow of the issue has the status change that was chosen, with its words;
    /// a change that names no words is any change to the status.
    async fn has_chosen_change(
        &self,
        change: &ManyChange,
        issue: &Issue,
    ) -> Result<bool, AppError> {
        let (Some(status), Some(button)) = (&change.status, &change.status_button) else {
            return Ok(true);
        };
        if *status == issue.status {
            return Ok(true);
        }
        let chain = self.chain_of(issue.project).await?;
        let workflow = self
            .workflow_in_force(&chain, Some(issue.issue_type))
            .await?;
        Ok(workflow
            .change(&issue.status, status)
            .is_some_and(|each| each.button == *button))
    }

    async fn judge_change(
        &self,
        selection: &Selection<'_>,
        change: &ManyChange,
        issue: &Issue,
    ) -> Result<Judged, AppError> {
        if !self.has_chosen_change(change, issue).await? {
            return Ok(Judged::Skip(SkipReason::Workflow));
        }
        let asked = change.of_issue(selection.token, issue.id.to_string(), issue.version);
        let (held, plan) = self.plan_issue_change(selection.actor, &asked).await?;
        let changes = plan.field_changes();
        Ok(if changes.is_empty() {
            Judged::Skip(SkipReason::NothingToChange)
        } else {
            Judged::Change(Planned::Fields(Box::new(FieldsPlan {
                issue: plan.current,
                held,
                changes,
                notes: Vec::new(),
            })))
        })
    }

    async fn judge_move(
        &self,
        actor: &Actor,
        project: &str,
        issue: &Issue,
        held: Arc<Evaluation>,
    ) -> Result<Judged, AppError> {
        let plan = self
            .plan_move(actor, &issue.id.to_string(), project)
            .await?;
        if plan.already_there {
            return Ok(Judged::Skip(SkipReason::NothingToChange));
        }
        let mut changes = vec![FieldChange {
            field: member::PROJECT.to_owned(),
            before: Some(json!(plan.issue.project.to_string())),
            after: Some(json!(plan.target_id().to_string())),
        }];
        changes.extend(plan.status_change());
        let notes = plan.type_note().into_iter().collect();
        Ok(Judged::Change(Planned::Fields(Box::new(FieldsPlan {
            changes,
            issue: plan.issue,
            held,
            notes,
        }))))
    }

    async fn judge_label(
        &self,
        actor: &Actor,
        label: LabelId,
        issue: &Issue,
        held: Arc<Evaluation>,
    ) -> Result<Judged, AppError> {
        let plan = self.plan_label(actor, &issue.id.to_string(), label).await?;
        if plan.is_done_already() {
            return Ok(Judged::Skip(SkipReason::NothingToChange));
        }
        Ok(Judged::Change(Planned::Fields(Box::new(FieldsPlan {
            changes: vec![crate::tags::labels_changed(&plan.before, &plan.after)],
            issue: plan.issue,
            held,
            notes: Vec::new(),
        }))))
    }

    async fn judge_relation(
        &self,
        selection: &Selection<'_>,
        issue: &Issue,
    ) -> Result<Judged, AppError> {
        let ManyChangeAction::AddRelation {
            relation_kind,
            direction,
            other,
        } = selection.action
        else {
            return Err(AppError::Refused(ErrorCode::InvalidRequest));
        };
        if selection.other == Some(issue.id) {
            return Ok(Judged::Skip(SkipReason::SameIssue));
        }
        let asked = AddRelation {
            session_token: selection.token.to_owned(),
            issue: issue.id.to_string(),
            other: other.clone(),
            kind: *relation_kind,
            direction: *direction,
        };
        let plan = self.plan_relation(selection.actor, &asked).await?;
        let (name, second) = plan.describe();
        Ok(Judged::Change(Planned::Relation {
            name: name.to_owned(),
            other: Box::new(second.clone()),
        }))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_refusal_is_a_decision_made_in_one_place() {
        for code in ErrorCode::ALL {
            let places = usize::from(WORDED.iter().any(|(worded, _)| worded == code))
                + usize::from(code.is_field_rule())
                + usize::from(*code == BUSY)
                + usize::from(*code == ErrorCode::AgentLimitReached)
                + usize::from(UNWORDED.contains(code));
            assert_eq!(places, 1, "{code:?} is decided in {places} places");
        }
    }

    use super::*;

    #[test]
    fn iss_09_a_refusal_about_a_field_skips_the_issue_like_one_without_the_field() {
        let at_field = AppError::RefusedAtField {
            code: ErrorCode::FieldNotHere,
            field: "0190f4c2-7a3e-7c1d-9b52-3d6e8f1a2b4c".to_owned(),
        };
        assert_eq!(skip_of(at_field), Ok(SkipReason::FieldMissing));
        assert_eq!(
            skip_of(AppError::Refused(ErrorCode::FieldNotHere)),
            Ok(SkipReason::FieldMissing)
        );
        let too_long = AppError::RefusedAtField {
            code: ErrorCode::FieldTooLong,
            field: "x".to_owned(),
        };
        assert_eq!(skip_of(too_long), Ok(SkipReason::FieldRule));
        assert_eq!(
            skip_of(AppError::Refused(ErrorCode::InvalidRequest)),
            Ok(SkipReason::NotValid)
        );
    }
}
