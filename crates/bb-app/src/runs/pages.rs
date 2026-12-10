//! The pages an agent made in its run (DOC-09, ADR-0029 decision 7, ADR-0013 amendment
//! 2026-12-04): *Undo my run* takes such a page back by deleting it into the trash, through the
//! use case of a delete, as the person who undoes. A page somebody changed since the run made it
//! stays and is named, once, as not undone. Only a page the reader sees is counted or named.

use std::collections::BTreeMap;

use bb_core::document::EntryKind;
use bb_core::event::{EntityKind, EntityRef, RecordKind};
use bb_core::id::EntityId;
use bb_core::run::UndoSkipKind;
use serde_json::Value;

use super::service::{UndoMode, outcome_of};
use super::weigh::Net;
use crate::auth::{AppError, AuthStore};
use crate::documents::{DeleteDocument, delete_document, member};

/// The field a skip of a page names: the page as a whole, not one of its members.
pub(crate) const PAGE_FIELD: &str = "page";

/// A page the run made: its record, and the project and address a delete names it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MadePage {
    /// The document.
    pub(crate) document: EntityId,
    /// The ID of its project, as the event wrote it.
    project: String,
    /// Its address, as the event wrote it.
    address: String,
}

/// Whether a net change is about a document.
pub(super) fn of_a_document(net: &Net) -> bool {
    net.entity.kind.as_str() == RecordKind::Document.code()
}

/// The pages the run made: a document whose kind was set to a page by the run, with nothing
/// before. A document the run only changed is not one of them.
pub(super) fn pages_made<'a>(nets: impl Iterator<Item = &'a Net>) -> Vec<MadePage> {
    let mut by_document: BTreeMap<[u8; 16], Vec<&Net>> = BTreeMap::new();
    for net in nets.filter(|net| of_a_document(net)) {
        by_document
            .entry(net.entity.id.to_bytes())
            .or_default()
            .push(net);
    }
    by_document
        .into_values()
        .filter_map(|nets| {
            let after = |field: &str| {
                nets.iter()
                    .find(|net| net.field == field)
                    .and_then(|net| net.after.as_ref())
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            let made = nets.iter().any(|net| {
                net.field == member::KIND
                    && net.before.is_none()
                    && net.after.as_ref().and_then(Value::as_str) == Some(EntryKind::Page.code())
            });
            made.then(|| {
                Some(MadePage {
                    document: nets.first()?.entity.id,
                    project: after(member::PROJECT)?,
                    address: after(member::ADDRESS)?,
                })
            })
            .flatten()
        })
        .collect()
}

impl MadePage {
    /// The delete that takes it back into the trash, as the person whose session is `token`. A
    /// delete names no version (a page changed since stays before it gets here), and a page in the
    /// trash can still be restored there.
    fn delete(&self, token: &str) -> DeleteDocument {
        DeleteDocument {
            session_token: token.to_owned(),
            project: self.project.clone(),
            entry: self.address.clone(),
        }
    }

    /// The record of the page, as the events name it.
    pub(super) fn record(&self) -> EntityRef {
        EntityRef {
            kind: EntityKind::from(RecordKind::Document),
            id: self.document,
        }
    }
}

impl<S: AuthStore> super::RunsOf<'_, '_, S> {
    /// Whether the actor sees the page now, by the one rule of sight of documents.
    pub(super) async fn sees_page(&self, page: &MadePage) -> Result<bool, AppError> {
        Ok(self
            .ctx
            .seen_document_of(self.actor, &page.record())
            .await?
            .is_some())
    }

    /// Takes the page back into the trash through the use case of a delete, or only judges it as
    /// the delete would (`mode`, M10-F12); the reason it stays.
    pub(super) async fn take_back_page(
        &self,
        page: &MadePage,
        mode: UndoMode,
    ) -> Result<Option<UndoSkipKind>, AppError> {
        let delete = page.delete(self.token);
        match mode {
            UndoMode::Preview => outcome_of(self.ctx.preview_delete_document(&delete).await),
            UndoMode::Write => outcome_of(delete_document(self.ctx, delete).await),
        }
    }
}
