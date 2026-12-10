//! The ready-made pages of the organization (DOC-06, ADR-0051, decision 9): the four it starts with
//! are copied in once from `bb_core::document::ready_made::READY_MADE_PAGES`; people with *Change
//! organization settings* rename, add and remove them, and change their text under the editor and
//! the edit lock of a page (the part `page` of the record `ready_made_page`, ADR-0019). Everybody who
//! is signed in reads them: *New page* offers them. A page made from one is a copy (`write.rs`).

use bb_core::ErrorCode;
use bb_core::document::PAGE_PART;
use bb_core::document::ready_made::{READY_MADE_PAGES, READY_MADE_PAGES_MAX, ReadyMadePage};
use bb_core::edit::EditWhat;
use bb_core::event::{Actor as EventActor, EntityRef, FieldChange, RecordKind};
use bb_core::id::{LockToken, ReadyMadePageId};
use bb_core::message::Message;
use bb_core::technical::TechnicalName;
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Masked, Permission, Place};
use serde::Serialize;
use serde_json::json;

use super::page::page_text;
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, Done, by, entity, internal, set_to};
use crate::editing::{RecordFacts, TextSave, Written};
use crate::event_members::difference;
use crate::input::clean_name;
use crate::projects::Why;

/// The names of the members of a ready-made page in its events: defined once, here.
pub(crate) mod member {
    pub(crate) const NAME: &str = "name";
    pub(crate) const TEXT: &str = "text";
    pub(crate) const POSITION: &str = "position";
    pub(crate) const DELETED: &str = "deleted";
}

/// Make the ready-made pages the organization starts with, once (the server does this itself at
/// every start).
pub struct CreateReadyMadePages;

/// Ask for the ready-made pages, or for one with its text.
pub struct ReadyMadePagesQuery {
    /// The secret of the session of the request.
    pub session_token: String,
}

/// Ask for one ready-made page with its text.
pub struct ReadyMadePageQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The ID of the ready-made page, as it was sent.
    pub id: String,
}

/// Add a ready-made page at the end of the list.
pub struct CreateReadyMadePage {
    /// The secret of the session of the request.
    pub session_token: String,
    /// What it is called.
    pub name: String,
    /// Its Markdown; none for an empty page.
    pub text: Option<String>,
}

/// Rename a ready-made page or give it another place in the list: what is `Some` is changed.
pub struct ChangeReadyMadePage {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The ready-made page.
    pub id: ReadyMadePageId,
    /// The version the person looked at.
    pub version: i64,
    /// A new name.
    pub name: Option<String>,
    /// A new place in the list, from 0.
    pub position: Option<i64>,
}

/// Save the text of a ready-made page under its edit lock.
pub struct SaveReadyMadePage {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The ready-made page.
    pub id: ReadyMadePageId,
    /// The Markdown.
    pub text: String,
    /// The version the person started from.
    pub version: i64,
    /// The token the edit lock was taken with.
    pub lock_token: LockToken,
}

/// Remove a ready-made page.
pub struct DeleteReadyMadePage {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The ready-made page.
    pub id: ReadyMadePageId,
    /// The version the person looked at.
    pub version: i64,
}

/// A ready-made page as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadyMadePageView {
    /// Its ID: *New page* names it.
    pub id: ReadyMadePageId,
    /// The record its events and its edit lock name.
    pub record: EntityRef,
    /// What it is called.
    pub name: String,
    /// Its Markdown.
    pub text: String,
    /// Where it stands in the list.
    pub position: i64,
    /// Whether the person may change, add and remove ready-made pages.
    pub may_change: bool,
    /// Counts up with every change.
    pub version: i64,
}

impl Masked for ReadyMadePageView {}

/// The ready-made pages of the organization, in their order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadyMadePages {
    /// The pages, each with its text.
    pub items: Vec<ReadyMadePageView>,
}

impl Masked for ReadyMadePages {}

impl ReadyMadePageView {
    fn of(page: &ReadyMadePage, may_change: bool) -> Self {
        Self {
            id: page.id,
            record: entity(RecordKind::ReadyMadePage, page.id),
            name: page.name.clone(),
            text: page.text.clone(),
            position: page.position,
            may_change,
            version: page.version,
        }
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The ready-made pages of the organization, in their order.
    async fn ready_made_list(&self) -> Result<Vec<ReadyMadePage>, AppError> {
        self.store()
            .ready_made_pages()
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// The ready-made page with this ID.
    ///
    /// # Errors
    /// `resource.not-found` when there is none.
    pub(crate) async fn ready_made_page(
        &self,
        id: ReadyMadePageId,
    ) -> Result<ReadyMadePage, AppError> {
        self.ready_made_list()
            .await?
            .into_iter()
            .find(|page| page.id == id)
            .ok_or(AppError::Refused(ErrorCode::NotFound))
    }

    /// The ready-made page with this name, as a person picks it in *New page*, without regard to
    /// case: what a tool names it by.
    ///
    /// # Errors
    /// `resource.not-found` when there is none.
    pub(crate) async fn ready_made_named(&self, name: &str) -> Result<ReadyMadePageId, AppError> {
        let wanted = name.trim().to_lowercase();
        self.ready_made_list()
            .await?
            .into_iter()
            .find(|page| page.name.to_lowercase() == wanted)
            .map(|page| page.id)
            .ok_or(AppError::Refused(ErrorCode::NotFound))
    }

    /// What a change of ready-made pages starts from: the person, who holds *Change organization
    /// settings*.
    async fn ready_made_changer(
        &self,
        session_token: &str,
    ) -> Result<(Actor, std::sync::Arc<bb_policy::Evaluation>), AppError> {
        let actor = self.actor(session_token).await?;
        let held = self
            .require(
                &actor,
                Permission::ChangeOrganizationSettings,
                Place::Organization,
            )
            .await?;
        Ok((actor, held))
    }

    /// The facts of a ready-made page for the editing code: it sits in the organization and *Change
    /// organization settings* changes it. Everybody signed in may know it.
    pub(crate) async fn ready_made_facts(
        &self,
        record: &EntityRef,
    ) -> Result<Option<RecordFacts>, AppError> {
        let Ok(id) = ReadyMadePageId::from_bytes(record.id.to_bytes()) else {
            return Ok(None);
        };
        Ok(self
            .ready_made_list()
            .await?
            .into_iter()
            .find(|page| page.id == id)
            .map(|page| RecordFacts {
                place: Place::Organization,
                version: page.version,
                edit: Some(Permission::ChangeOrganizationSettings),
            }))
    }
}

/// Copies the ready-made pages the organization starts with into it, in one change, once: a start
/// that finds them copied does nothing, so a page an administrator removed stays removed.
///
/// # Errors
/// Fails when the store fails.
pub async fn create_ready_made_pages<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    _input: CreateReadyMadePages,
) -> Result<(), AppError> {
    let failed = |error| internal::<S>(&error);
    if ctx.store().ready_made_pages_made().await.map_err(failed)? {
        return Ok(());
    }
    let now = ctx.now();
    let mut pages = Vec::with_capacity(READY_MADE_PAGES.len());
    for (position, starting) in (0_i64..).zip(READY_MADE_PAGES) {
        pages.push(ReadyMadePage {
            id: ReadyMadePageId::generate(&mut ctx.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            name: Message::from(starting.name()).render(),
            text: Message::from(starting.text()).render(),
            position,
            made_by: None,
            made_at: now,
            changed_by: None,
            changed_at: now,
            version: FIRST_VERSION,
        });
    }
    let Some(first) = pages.first().map(|page| page.id) else {
        return Ok(());
    };
    let names = pages
        .iter()
        .map(|page| set_to(member::NAME, json!(page.name)))
        .collect();
    let maker = ctx.event_maker(EventActor::System);
    ctx.store()
        .record_changes(&[], move |transaction| {
            Box::pin(async move {
                // Judged again inside the change, one change after the other: of two servers
                // starting at once, the second finds the mark and writes nothing, not even an
                // event.
                S::lock_policy(transaction).await?;
                if S::ready_made_pages_made_in(transaction).await? {
                    return Ok(());
                }
                let event = maker
                    .create(entity(RecordKind::ReadyMadePage, first), names)
                    .map_err(|_| S::aborted())?;
                for page in &pages {
                    S::insert_ready_made_page(transaction, page).await?;
                }
                S::mark_ready_made_pages_made(transaction, now).await?;
                S::append_follow_up_event(transaction, &event).await
            })
        })
        .await
        .map_err(|error| crate::auth::change_failed::<S>(&error, crate::auth::Stops::NONE))?;
    Ok(())
}

/// The ready-made pages of the organization, in their order, each with its text: *New page* offers
/// them. Everybody signed in reads them, with a session.
///
/// # Errors
/// `auth.access-key-not-allowed` for an access key; none besides a failing store.
pub async fn ready_made_pages<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ReadyMadePagesQuery,
) -> Result<Authorized<ReadyMadePages>, AppError> {
    // Only a session: *New page* offers them on a screen, and a route that any signed-in person
    // reaches is no route for an access key (ADR-0025, decision 8).
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    let may_change = held.allows(Permission::ChangeOrganizationSettings);
    let items = ctx
        .ready_made_list()
        .await?
        .iter()
        .map(|page| ReadyMadePageView::of(page, may_change))
        .collect();
    Ok(held.authorize(ReadyMadePages { items }))
}

/// One ready-made page with its text.
///
/// # Errors
/// `resource.not-found` for a ready-made page that is not there.
pub async fn ready_made_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ReadyMadePageQuery,
) -> Result<Authorized<ReadyMadePageView>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    // Read only after the session: an address that names nothing answers alike for a key.
    let id = input
        .id
        .parse::<ReadyMadePageId>()
        .map_err(|_| AppError::Refused(ErrorCode::NotFound))?;
    let page = ctx.ready_made_page(id).await?;
    let may_change = held.allows(Permission::ChangeOrganizationSettings);
    Ok(held.authorize(ReadyMadePageView::of(&page, may_change)))
}

/// Whether another ready-made page than `own` is called `name` (compared without case).
fn name_taken(pages: &[ReadyMadePage], name: &str, own: Option<ReadyMadePageId>) -> bool {
    pages
        .iter()
        .any(|page| Some(page.id) != own && page.name.to_lowercase() == name.to_lowercase())
}

/// Adds a ready-made page at the end of the list.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `request.invalid` for a name or a
/// text that cannot be one, `name.taken` for a name another ready-made page has, `limit.reached`
/// past the most ready-made pages.
pub async fn create_ready_made_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateReadyMadePage,
) -> Result<Authorized<ReadyMadePageView>, AppError> {
    let (actor, held) = ctx.ready_made_changer(&input.session_token).await?;
    let name = clean_name(&input.name)?;
    let text = page_text(input.text.as_deref().unwrap_or_default())?;
    let pages = ctx.ready_made_list().await?;
    if name_taken(&pages, &name, None) {
        return Err(ErrorCode::NameTaken.into());
    }
    if pages.len() >= READY_MADE_PAGES_MAX {
        return Err(ErrorCode::LimitReached.into());
    }
    let now = ctx.now();
    let planned = ReadyMadePage {
        id: ReadyMadePageId::generate(&mut ctx.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?,
        name,
        text,
        position: 0,
        made_by: Some(actor.person.id),
        made_at: now,
        changed_by: Some(actor.person.id),
        changed_at: now,
        version: FIRST_VERSION,
    };
    let maker = ctx.event_maker(by(actor.person.id));
    let why = Why::default();
    let stopped = why.clone();
    let page = ctx
        .store()
        .record_changes(&[], move |transaction| {
            Box::pin(async move {
                // Changes of the ready-made pages are judged one after the other on what is
                // stored, and the new page goes last in the list as it is then.
                S::lock_policy(transaction).await?;
                let stored = S::ready_made_pages_in(transaction).await?;
                if name_taken(&stored, &planned.name, None) {
                    return Err(stopped.stop::<S>(ErrorCode::NameTaken));
                }
                if stored.len() >= READY_MADE_PAGES_MAX {
                    return Err(stopped.stop::<S>(ErrorCode::LimitReached));
                }
                let page = ReadyMadePage {
                    position: stored.last().map_or(0, |last| last.position + 1),
                    ..planned
                };
                let event = maker
                    .create(
                        entity(RecordKind::ReadyMadePage, page.id),
                        vec![
                            set_to(member::NAME, json!(page.name)),
                            set_to(member::TEXT, json!(page.text)),
                            set_to(member::POSITION, json!(page.position)),
                        ],
                    )
                    .map_err(|_| S::aborted())?;
                S::insert_ready_made_page(transaction, &page).await?;
                S::append_follow_up_event(transaction, &event).await?;
                Ok(page)
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error))?;
    Ok(held.authorize(ReadyMadePageView::of(&page, true)))
}

/// Renames a ready-made page or moves it to another place in the list.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `resource.not-found` for a page that
/// is not there, `request.invalid` when nothing is asked or for a name that cannot be one,
/// `name.taken`, and `edit.version-changed` when somebody changed it since it was looked at.
pub async fn change_ready_made_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeReadyMadePage,
) -> Result<Authorized<ReadyMadePageView>, AppError> {
    let (actor, held) = ctx.ready_made_changer(&input.session_token).await?;
    let current = ctx.ready_made_page(input.id).await?;
    let record = entity(RecordKind::ReadyMadePage, current.id);
    if current.version != input.version {
        return Err(AppError::stale(
            record,
            Place::Organization,
            actor.person.id,
        ));
    }
    let name = match input.name.as_deref() {
        Some(name) => clean_name(name)?,
        None => current.name.clone(),
    };
    let position = input.position.unwrap_or(current.position);
    if (input.name.is_none() && input.position.is_none()) || position < 0 {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let changes: Vec<FieldChange> = [
        difference(member::NAME, json!(current.name), json!(name)),
        difference(member::POSITION, json!(current.position), json!(position)),
    ]
    .into_iter()
    .flatten()
    .chain(std::iter::once(counted_up(current.version)))
    .collect();
    if changes.len() == 1 {
        return Ok(held.authorize(ReadyMadePageView::of(&current, true)));
    }
    let after = ReadyMadePage {
        name,
        position,
        changed_by: Some(actor.person.id),
        changed_at: ctx.now(),
        ..current.clone()
    };
    let record = entity(RecordKind::ReadyMadePage, after.id);
    let event = ctx.event(by(actor.person.id), record.clone(), changes)?;
    let (why, written, version) = (Why::default(), after.clone(), current.version);
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                let pages = S::ready_made_pages_in(transaction).await?;
                if name_taken(&pages, &written.name, Some(written.id)) {
                    return Err(stopped.stop::<S>(ErrorCode::NameTaken));
                }
                if !S::update_ready_made_page(transaction, &written, Version::new(version)).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                // Each place in the list is held by one page: the others make room.
                let mut order: Vec<ReadyMadePageId> = pages
                    .iter()
                    .map(|page| page.id)
                    .filter(|id| *id != written.id)
                    .collect();
                let at = usize::try_from(written.position)
                    .unwrap_or(usize::MAX)
                    .min(order.len());
                order.insert(at, written.id);
                S::place_ready_made_pages(transaction, order).await
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                Place::Organization,
                actor.person.id,
            )
        })?;
    let shown = ReadyMadePage {
        version: next(current.version),
        ..after
    };
    Ok(held.authorize(ReadyMadePageView::of(&shown, true)))
}

/// Saves the text of a ready-made page under its edit lock, as the text of a page is saved. A
/// refused save keeps the text as the person's draft.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `resource.not-found` for a page that
/// is not there, `request.invalid` for a text that cannot be one, `edit.lock-lost`,
/// `edit.taken-over` and `edit.version-changed` as for every long text.
pub async fn save_ready_made_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: SaveReadyMadePage,
) -> Result<Authorized<ReadyMadePageView>, AppError> {
    let (actor, held) = ctx.ready_made_changer(&input.session_token).await?;
    let current = ctx.ready_made_page(input.id).await?;
    let text = page_text(&input.text)?;
    let record = entity(RecordKind::ReadyMadePage, current.id);
    let base = ctx
        .version_for_text(&record, member::TEXT, input.version, current.version)
        .await?;
    let now = ctx.now();
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            FieldChange {
                field: member::TEXT.to_owned(),
                before: Some(json!(current.text)),
                after: Some(json!(text)),
            },
            counted_up(base),
        ],
    )?;
    let save = TextSave {
        what: EditWhat {
            record,
            part: TechnicalName::new(PAGE_PART)
                .map_err(|error| AppError::Internal(error.to_string()))?,
        },
        token: input.lock_token,
        text: text.clone(),
        version: input.version,
    };
    let after = ReadyMadePage {
        text,
        changed_by: Some(actor.person.id),
        changed_at: now,
        ..current
    };
    let written = after.clone();
    let saved = ctx
        .save_text(
            actor.person.id,
            Place::Organization,
            &save,
            &event,
            move |transaction| {
                Box::pin(async move {
                    if !S::update_ready_made_page(transaction, &written, Version::new(base)).await?
                    {
                        return Ok(Written::Stale);
                    }
                    Ok(Written::Saved(ReadyMadePage {
                        version: next(base),
                        ..written
                    }))
                })
            },
        )
        .await?;
    Ok(held.authorize(ReadyMadePageView::of(&saved, true)))
}

/// Removes a ready-made page; a page made from it stays as it is (it is a copy).
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `resource.not-found` for a page that
/// is not there, `edit.version-changed` when somebody changed it since it was looked at.
pub async fn delete_ready_made_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteReadyMadePage,
) -> Result<Done, AppError> {
    let (actor, _) = ctx.ready_made_changer(&input.session_token).await?;
    let current = ctx.ready_made_page(input.id).await?;
    let record = entity(RecordKind::ReadyMadePage, current.id);
    if current.version != input.version {
        return Err(AppError::stale(
            record,
            Place::Organization,
            actor.person.id,
        ));
    }
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            FieldChange {
                field: member::NAME.to_owned(),
                before: Some(json!(current.name)),
                after: None,
            },
            set_to(member::DELETED, json!(true)),
            counted_up(current.version),
        ],
    )?;
    let (id, version) = (current.id, Version::new(current.version));
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                if S::delete_ready_made_page(transaction, id, version).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::VersionChanged))
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                Place::Organization,
                actor.person.id,
            )
        })?;
    Ok(Done)
}
