//! The change of a folder or a document as it is planned before it is written: its name, its
//! folder and the values of own fields of a page or a file (CF-08), and the members of its event.

use bb_core::ErrorCode;
use bb_core::event::{FieldChange, RecordKind};
use bb_core::id::FolderId;
use bb_core::version::counted_up;
use serde_json::json;

use super::place::Entry;
use super::types::ChangeDocument;
use super::write::{folder_value, member};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx};
use crate::event_members::difference;
use crate::fields::{Item, Making, PlannedValues};

impl<S: AuthStore> Ctx<'_, S> {
    /// A change of `current` to `name` in `folder`: the values of own fields it asks for and the
    /// members of its event.
    pub(super) async fn planned_change(
        &self,
        actor: &Actor,
        held: &bb_policy::Evaluation,
        (current, input): (&Entry, &ChangeDocument),
        (name, folder): (&str, Option<FolderId>),
    ) -> Result<(PlannedValues, Vec<FieldChange>), AppError> {
        let own = self.planned_own_values(actor, held, current, input).await?;
        let changes = change_members(current, name, folder, &own);
        Ok((own, changes))
    }

    /// The values of own fields a change of a page or a file asks for, checked as on any item:
    /// the mask of the person first, then the rules of each field (CF-08, `fields/values.rs`). A
    /// folder holds no own fields.
    async fn planned_own_values(
        &self,
        actor: &Actor,
        held: &bb_policy::Evaluation,
        current: &Entry,
        input: &ChangeDocument,
    ) -> Result<PlannedValues, AppError> {
        if input.fields.is_empty() {
            return Ok(PlannedValues::default());
        }
        let Entry::Document(document) = current else {
            return Err(ErrorCode::InvalidRequest.into());
        };
        let id = document.id.into();
        let item = Item {
            kind: RecordKind::Document,
            id: Some(id),
            chain: self.chain_of(document.project).await?,
            issue_type: None,
            reported_by: None,
        };
        let stored = self.load_values(RecordKind::Document, &[id]).await?;
        self.plan_values(actor, held, &item, &input.fields, &stored, Making::Change)
            .await
    }
}

/// The members of the event of a change: the name and the folder where they differ, the own fields,
/// and the version counted up.
fn change_members(
    current: &Entry,
    name: &str,
    folder: Option<FolderId>,
    own: &PlannedValues,
) -> Vec<FieldChange> {
    [
        difference(member::NAME, json!(current.name()), json!(name)),
        difference(
            member::FOLDER,
            folder_value(current.parent()),
            folder_value(folder),
        ),
    ]
    .into_iter()
    .flatten()
    .chain(own.changes())
    .chain(std::iter::once(counted_up(current.version())))
    .collect()
}
