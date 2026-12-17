//! The mark of a text written with AI (COMP-08, COMP-09, ADR-0013): *Written with the assistant*,
//! *Written by an AI app* or *Written by an agent*. It is stored with each text that can carry it
//! (the description of an issue, a comment, a text of an own field), set from the actor and the
//! channel of the change and never from what a client sends, shown beside the text, given in the
//! API and in every export.
//!
//! A text a person writes by hand has no mark. A person who edits a marked text keeps the mark;
//! the history says who changed it.

use serde::{Deserialize, Serialize};

use crate::event::{Actor, Channel, EntityKind, FieldChange, RecordKind};
use crate::id::{AgentId, EntityId, FieldId};
use crate::personal::Entity;

words! {
    /// Who wrote a text with AI.
    pub enum WrittenBy {
        /// The built-in assistant, applied by a person.
        Assistant => "assistant",
        /// An outside AI app connected through MCP.
        App => "app",
        /// An agent.
        Agent => "agent",
    }
}

words_in_api!(WrittenBy, "How a text that AI wrote was written.");

/// The mark a change by `actor` through `channel` puts on the texts it writes; none for a person
/// writing by hand. A program that works as an agent of the organization copies or makes text, so
/// its text has the mark only when the program says that AI wrote it (ADR-0029). The one function
/// that decides it.
#[must_use]
pub const fn written_by(actor: Actor, channel: Channel) -> Option<WrittenBy> {
    match (actor, channel) {
        (
            Actor::Agent {
                person: Some(_), ..
            },
            _,
        )
        | (Actor::Agent { person: None, .. }, Channel::AiProgram) => Some(WrittenBy::Agent),
        (Actor::Agent { person: None, .. }, _) => None,
        (_, Channel::Assistant) => Some(WrittenBy::Assistant),
        (_, Channel::Mcp | Channel::AiProgram) => Some(WrittenBy::App),
        _ => None,
    }
}

/// The part of a record that a member of an event is a text of: the description of an issue, the
/// text of a comment, the value of an own field when it is text, and the text of the first version
/// of a page, which only the making of the page writes with nothing before it (DOC-09: a later
/// version is a person's save). None for every other member.
#[must_use]
pub fn text_part(kind: &EntityKind, change: &FieldChange) -> Option<TextPart> {
    let is_text = change
        .after
        .as_ref()
        .is_some_and(serde_json::Value::is_string);
    let issue = EntityKind::from(RecordKind::Issue);
    let comment = EntityKind::from(RecordKind::Comment);
    let document = EntityKind::from(RecordKind::Document);
    let first_page = *kind == document
        && change.field == crate::document::version_members::TEXT
        && change.before.is_none();
    let text_of_record = (*kind == issue && change.field == "description")
        || (*kind == comment && change.field == "text")
        || (*kind == issue && change.field.parse::<FieldId>().is_ok())
        || first_page;
    (text_of_record && is_text).then(|| TextPart(change.field.clone()))
}

/// The part of a record that holds a text: `description`, `text`, or the ID of an own field. Never
/// anything a person typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TextPart(String);

impl TextPart {
    /// The part with this name, as it is stored.
    #[must_use]
    pub const fn from_stored(name: String) -> Self {
        Self(name)
    }

    /// The name of the part.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl crate::personal::NotPersonal for TextPart {}

/// The mark of one text, as it is stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Entity)]
pub struct TextMark {
    /// The kind of record that holds the text.
    #[not_personal]
    pub entity_kind: EntityKind,
    /// The record.
    #[not_personal]
    #[names_no_person]
    pub entity_id: EntityId,
    /// The part of the record: `description`, `text`, or the ID of an own field.
    #[not_personal]
    pub part: TextPart,
    /// How the text was written.
    #[not_personal]
    pub written_by: WrittenBy,
    /// The name of the AI app, for `App`.
    #[personal(category = "activity", basis = "legitimate_interests")]
    pub app: Option<String>,
    /// The agent, for `Agent`.
    #[personal(category = "activity", basis = "legitimate_interests")]
    pub agent: Option<AgentId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(field: &str, before: Option<&str>) -> FieldChange {
        FieldChange {
            field: field.to_owned(),
            before: before.map(|text| serde_json::json!(text)),
            after: Some(serde_json::json!("# Release checklist")),
        }
    }

    #[test]
    fn auth_08_the_text_of_an_agent_of_the_organization_is_marked_only_when_it_says_ai_wrote_it() {
        let mut ids = crate::id::SequentialIds::default();
        let agent = AgentId::generate(&mut ids);
        let person = crate::id::UserId::generate(&mut ids);
        let of_the_organization = Actor::of_agent(agent, crate::id::UserId::of_agent(agent));
        for channel in [Channel::Api, Channel::Mcp] {
            assert_eq!(written_by(of_the_organization, channel), None);
            assert_eq!(
                written_by(Actor::of_agent(agent, person), channel),
                Some(WrittenBy::Agent)
            );
        }
        assert_eq!(
            written_by(of_the_organization, Channel::AiProgram),
            Some(WrittenBy::Agent)
        );
    }

    #[test]
    fn doc_09_only_the_first_text_of_a_page_is_a_text_that_carries_a_mark() {
        let document = EntityKind::from(RecordKind::Document);
        let first = text_part(&document, &change("text", None));
        assert_eq!(
            first.map(|part| part.as_str().to_owned()),
            Some("text".to_owned())
        );
        // A later save has the text before it: it is a person's version and keeps no new mark.
        assert!(text_part(&document, &change("text", Some("old"))).is_none());
        assert!(text_part(&document, &change("name", None)).is_none());
    }
}
