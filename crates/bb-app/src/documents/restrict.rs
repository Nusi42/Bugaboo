//! *Restricted* on a folder or a document (DOC-03, ADR-0051, decision 6): set, changed and taken
//! away by a person who may *Decide who has which role* in the project and who sees it, because it
//! decides access. It narrows only: inside a restricted folder only groups of every restricted
//! folder above may be chosen. Each change is an event of the folder or document on the version
//! the person looked at, and is in the security log; the restriction names groups, never people.

use std::collections::BTreeSet;

use bb_core::ErrorCode;
use bb_core::document_restriction::{RESTRICTION_GROUPS_MAX, Restricted, Restriction};
use bb_core::event::FieldChange;
use bb_core::id::GroupId;
use bb_core::sign_in::SecurityAction;
use bb_core::version::counted_up;
use bb_policy::{Authorized, Permission, Place, groups_allowed_at, may_restrict};
use serde_json::json;

use super::place::{Entry, Reached, Restrictions, Seen, not_found};
use super::types::{
    DocumentView, RestrictDocument, RestrictionGroupView, RestrictionView, RestrictionsView,
};
use super::write::{changed_entry, member, update_entry};
use crate::auth::{AppError, AuthStore, Ctx, by, internal};
use crate::event_members::difference;
use crate::projects::Why;

impl Entry {
    /// What a restriction of it is on.
    pub(crate) const fn restricted(&self) -> Restricted {
        match self {
            Self::Folder(folder) => Restricted::Folder(folder.id),
            Self::Document(document) => Restricted::Document(document.id),
        }
    }
}

/// The groups of a restriction in its event: their IDs, in order.
fn groups_value(groups: &BTreeSet<GroupId>) -> serde_json::Value {
    json!(groups.iter().map(ToString::to_string).collect::<Vec<_>>())
}

/// Whether a folder or document is restricted, by itself or by a folder above it: the one fact that the list of a
/// folder (`restricted`) and the answer of one entry (`own` and `restricted_above`) are made of.
pub(crate) fn restricted_here(
    restrictions: &Restrictions,
    parent: Option<bb_core::id::FolderId>,
    on: Restricted,
) -> bool {
    restricted_above(restrictions, parent)
        || restrictions
            .list
            .iter()
            .any(|restriction| restriction.on == on)
}

/// Whether a folder above (the folder `parent` or one over it) is restricted.
pub(crate) fn restricted_above(
    restrictions: &Restrictions,
    parent: Option<bb_core::id::FolderId>,
) -> bool {
    groups_allowed_at(&restrictions.tree, &restrictions.list, parent).is_some()
}

/// The groups of the project by name, those of `ids`.
fn named(
    groups: Vec<bb_core::access::Group>,
    ids: &BTreeSet<GroupId>,
) -> Vec<RestrictionGroupView> {
    groups
        .into_iter()
        .filter(|group| ids.contains(&group.id))
        .map(|group| RestrictionGroupView {
            id: group.id,
            name: group.name,
        })
        .collect()
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What the reader of a folder or document is told of the `restrictions` of its project: its
    /// own restriction, with its groups by name only for a person who may restrict it (the others
    /// are told only that it is restricted), and whether a folder above it is restricted.
    pub(crate) async fn restriction_of(
        &self,
        restrictions: &Restrictions,
        entry: &Entry,
        may_restrict: bool,
    ) -> Result<RestrictionsView, AppError> {
        let allowed = groups_allowed_at(&restrictions.tree, &restrictions.list, entry.parent());
        let above = restricted_above(restrictions, entry.parent());
        let own = restrictions
            .list
            .iter()
            .find(|restriction| restriction.on == entry.restricted());
        let all = if may_restrict && (own.is_some() || above) {
            self.store()
                .groups()
                .await
                .map_err(|error| internal::<S>(&error))?
        } else {
            Vec::new()
        };
        Ok(RestrictionsView {
            own: own.map(|own| RestrictionView {
                groups: may_restrict.then(|| named(all.clone(), &own.groups)),
                kept_from_ai: own.kept_from_ai,
            }),
            above,
            restricted: restricted_here(restrictions, entry.parent(), entry.restricted()),
            allowed: allowed.filter(|_| may_restrict).map(|ids| named(all, &ids)),
            may_restrict,
        })
    }

    /// The restriction of `entry` to `groups` (and kept from AI or not) a person asks for: none for
    /// no groups; `request.invalid` for too many groups or a document kept from AI (that is a
    /// choice of a folder); `document.kept-from-ai-needs-group` for a folder kept from AI with no group; `resource.not-found` for a group that does not exist.
    async fn restriction_asked(
        &self,
        (groups, kept_from_ai): (&[GroupId], bool),
        entry: &Entry,
    ) -> Result<Option<Restriction>, AppError> {
        let groups: BTreeSet<GroupId> = groups.iter().copied().collect();
        if groups.len() > RESTRICTION_GROUPS_MAX {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let is_folder = matches!(entry, Entry::Folder(_));
        if kept_from_ai && !is_folder {
            return Err(ErrorCode::InvalidRequest.into());
        }
        if kept_from_ai && groups.is_empty() {
            return Err(ErrorCode::DocumentKeptFromAiNeedsGroup.into());
        }
        if groups.is_empty() {
            return Ok(None);
        }
        let known: BTreeSet<GroupId> = self
            .store()
            .groups()
            .await
            .map_err(|error| internal::<S>(&error))?
            .into_iter()
            .map(|group| group.id)
            .collect();
        if !groups.is_subset(&known) {
            return Err(not_found());
        }
        Ok(Some(Restriction {
            on: entry.restricted(),
            project: entry.project(),
            groups,
            kept_from_ai,
        }))
    }
}

/// The members of the event of a change of a restriction from `before` to `after` (none: not
/// restricted) of a folder or document at `version`: its groups and whether it is kept from AI,
/// where they differ, and the version counted up. Only the count when nothing differs.
fn restriction_changes(
    before: Option<&Restriction>,
    after: Option<&Restriction>,
    version: i64,
) -> Vec<FieldChange> {
    let groups = |restriction: Option<&Restriction>| {
        groups_value(
            &restriction
                .map(|each| each.groups.clone())
                .unwrap_or_default(),
        )
    };
    let kept = |restriction: Option<&Restriction>| {
        json!(restriction.is_some_and(|each| each.kept_from_ai))
    };
    [
        difference(member::RESTRICTED_TO, groups(before), groups(after)),
        difference(member::KEPT_FROM_AI, kept(before), kept(after)),
    ]
    .into_iter()
    .flatten()
    .chain(std::iter::once(counted_up(version)))
    .collect()
}

/// Judges a restriction inside its change, after the locks, on what is stored: every group is still
/// there (none was deleted meanwhile), and a folder above that changed its groups meanwhile counts.
///
/// # Errors
/// The store's "aborted" error with `resource.not-found` or `document.restriction-too-wide` said in
/// `stopped`; the error of the store.
async fn judge_restriction<S: AuthStore>(
    transaction: &mut S::Transaction,
    restriction: &Restriction,
    parent: Option<bb_core::id::FolderId>,
    stopped: &Why,
) -> Result<(), S::Error> {
    let chosen: Vec<GroupId> = restriction.groups.iter().copied().collect();
    if !S::groups_there(transaction, chosen).await? {
        return Err(stopped.stop::<S>(ErrorCode::NotFound));
    }
    let restrictions = S::restrictions_of_in(transaction, vec![restriction.project]).await?;
    let tree = S::folder_places_in(transaction, vec![restriction.project]).await?;
    if may_restrict(&tree, &restrictions, parent, &restriction.groups) {
        Ok(())
    } else {
        Err(stopped.stop::<S>(ErrorCode::DocumentRestrictionTooWide))
    }
}

/// Restricts a folder or a document to chosen groups, changes its groups, or takes the restriction
/// away when no group is given. What is inside a restricted folder is restricted with it.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names nothing they
/// see outside the trash, or a group that does not exist; `access.forbidden` without *See
/// documents* and *Decide who has which role*; `request.invalid` for more groups than a restriction
/// holds or a document kept from AI; `document.restriction-too-wide` for a group that a restricted
/// folder above does not have; `edit.version-changed` when it was changed since it was looked at.
pub async fn restrict_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RestrictDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { project, seen }, current) = ctx
        .entry_reached(
            &actor,
            (&input.project, &input.entry),
            Permission::DecideRoles,
        )
        .await?;
    let Seen {
        held, restrictions, ..
    } = seen;
    if current.in_trash() {
        return Err(not_found());
    }
    let record = current.record();
    let place = Place::Project(project.id);
    if current.version() != input.version {
        return Err(AppError::stale(record, place, actor.person.id));
    }
    let wanted = ctx
        .restriction_asked((&input.groups, input.kept_from_ai), &current)
        .await?;
    let before = restrictions
        .list
        .iter()
        .find(|restriction| restriction.on == current.restricted())
        .cloned();
    let changes = restriction_changes(before.as_ref(), wanted.as_ref(), current.version());
    if changes.len() == 1 {
        let view = ctx
            .document_view(&actor, &held, &project, &restrictions, &current)
            .await?;
        return Ok(held.authorize(view));
    }
    let now = ctx.now();
    let after = changed_entry(
        &current,
        current.name().to_owned(),
        current.parent(),
        None,
        &actor,
        now,
    );
    let event = ctx.event(by(actor.person.id), record.clone(), changes)?;
    let (why, written, version, on) = (
        Why::default(),
        after.clone(),
        current.version(),
        current.restricted(),
    );
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let project = written.project();
                // The policy lock first (the order of the locks): a group cannot be deleted while
                // it is checked here, and a group deleted before is no group (`delete_group`).
                S::lock_policy(transaction).await?;
                S::lock_documents(transaction, project).await?;
                if let Some(restriction) = &wanted {
                    judge_restriction::<S>(transaction, restriction, written.parent(), &stopped)
                        .await?;
                }
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                match &wanted {
                    Some(restriction) => S::set_restriction(transaction, restriction).await,
                    None => S::remove_restriction(transaction, on).await,
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    ctx.note(
        SecurityAction::DocumentRestricted,
        Some(actor.person.id),
        Some(record),
    )
    .await;
    let view = ctx
        .fresh_document_view(&actor, &held, &project, &after)
        .await?;
    Ok(held.authorize(view))
}
