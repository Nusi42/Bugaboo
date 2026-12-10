//! One call of a tool inside a question: through the registry, as a preview, and never more than
//! the named number of times. A tool that reads answers; a tool that changes something becomes a
//! proposal, or is turned away with a sentence the model reads.

use std::collections::HashMap;

use bb_core::ai::{
    LookUps, PROPOSAL_INPUT_BYTES_MAX, PROPOSALS_MAX, ToolCaller, ToolEffect, ToolScope,
};
use bb_policy::{Authorized, Place};
use serde_json::Value;

use super::system::{
    CHANGED, COULD_NOT_RUN, LIMIT_REACHED, NO_PERSON, NOT_VALID, NOTHING, PROPOSED, TOO_MANY,
};
use super::{Proposal, reference};
use crate::access::Actor;
use crate::ai::AiToolCall;
use crate::ai::context::PeopleMode;
use crate::ai::tools::{AnswerDocument, ToolAnswer, ToolCallQuery, ToolMode, call_tool};
use crate::auth::{AppError, AuthStore, Ctx};

/// The tools of one question: who asks, how people are named, what the tools do, and what came of
/// the calls so far.
pub(super) struct Tools<'a, S: AuthStore> {
    ctx: &'a Ctx<'a, S>,
    actor: &'a Actor,
    token: &'a str,
    question: &'a str,
    people: PeopleMode,
    effects: HashMap<String, ToolEffect>,
    look_ups: LookUps,
    used: usize,
    pub(super) proposals: Vec<Proposal>,
    /// The documents the tools read, each once, in the order they were read.
    pub(super) read: Vec<AnswerDocument>,
}

impl<'a, S: AuthStore> Tools<'a, S> {
    pub(super) fn new(
        ctx: &'a Ctx<'a, S>,
        actor: &'a Actor,
        token: &'a str,
        question: &'a str,
        people: PeopleMode,
        effects: HashMap<String, ToolEffect>,
        look_ups: LookUps,
    ) -> Self {
        Self {
            ctx,
            actor,
            token,
            question,
            people,
            effects,
            look_ups,
            used: 0,
            proposals: Vec::new(),
            read: Vec::new(),
        }
    }

    /// What the model reads of this call.
    ///
    /// # Errors
    /// An internal error when an answer of the registry cannot be read back, which is a fault of
    /// the program and not something the model is told.
    pub(super) async fn call(&mut self, call: &AiToolCall) -> Result<String, AppError> {
        if self.look_ups.calls().is_some_and(|most| self.used >= most) {
            return Ok(LIMIT_REACHED.to_owned());
        }
        self.used += 1;
        // Only previews: a tool that changes something is never run from here, so nothing the
        // model asks for can be saved without *Apply*.
        let answered = call_tool(
            self.ctx,
            ToolCallQuery {
                session_token: self.token.to_owned(),
                caller: ToolCaller::Assistant,
                app: None,
                granted: ToolScope::SeeAndChange,
                people: self.people,
                tool: call.name.clone(),
                input: call.arguments.clone(),
                mode: ToolMode::Preview,
            },
        )
        .await;
        match answered {
            Ok(answer) if self.effects.get(&call.name) == Some(&ToolEffect::Changes) => {
                self.proposed(call, &answer).await
            }
            Ok(answer) => {
                let answer = split(&answer)?;
                for document in answer.documents {
                    if !self.read.contains(&document) {
                        self.read.push(document);
                    }
                }
                Ok(answer.text)
            }
            Err(error) => Ok(sentence_of(&error)),
        }
    }

    /// Where a call works: the project of the issue it names, else the organization.
    async fn place_of(&self, input: &Value) -> Place {
        if let Some(address) = input.get("issue").and_then(Value::as_str)
            && let Ok((issue, _)) = self.ctx.visible_issue(self.actor, address).await
        {
            return Place::Project(issue.project);
        }
        Place::Organization
    }

    async fn proposed(
        &mut self,
        call: &AiToolCall,
        answer: &Authorized<ToolAnswer>,
    ) -> Result<String, AppError> {
        // *Apply* takes no input over this size back, so a proposal of one could never be applied.
        if call.arguments.to_string().len() > PROPOSAL_INPUT_BYTES_MAX {
            return Ok(NOT_VALID.to_owned());
        }
        let shown = split(answer)?;
        if shown.changes.is_empty() {
            return Ok(NOTHING.to_owned());
        }
        let place = self.place_of(&call.arguments).await;
        match self
            .ctx
            .assignment_was_asked_for(
                self.actor,
                self.question,
                place,
                &call.arguments,
                &shown.changes,
            )
            .await
        {
            Ok(true) => {}
            Ok(false) => return Ok(NO_PERSON.to_owned()),
            Err(error) => return Ok(sentence_of(&error)),
        }
        let already = self
            .proposals
            .iter()
            .any(|each| each.tool == call.name && each.input == call.arguments);
        if !already {
            if self.proposals.len() >= PROPOSALS_MAX {
                return Ok(TOO_MANY.to_owned());
            }
            let Some(reference) = reference::create(
                &self.ctx.services.links,
                self.actor.person.id,
                self.ctx.now(),
                &call.name,
                &call.arguments,
            ) else {
                return Ok(COULD_NOT_RUN.to_owned());
            };
            let words = self
                .ctx
                .words_of(self.actor, &call.arguments, &shown.changes)
                .await;
            self.proposals.push(Proposal {
                reference,
                tool: call.name.clone(),
                input: call.arguments.clone(),
                changes: shown.changes,
                words,
            });
        }
        Ok(format!("{}\n{PROPOSED}", shown.text))
    }
}

/// The text and the changes of an answer. An answer leaves the use cases only as its masked JSON,
/// so that is what is read back.
fn split(answer: &Authorized<ToolAnswer>) -> Result<ToolAnswer, AppError> {
    serde_json::from_value(crate::ai::tools::masked(answer)?)
        .map_err(|error| AppError::Internal(error.to_string()))
}

/// A sentence for the model about a call that did not work. It names a class of problem and never
/// what the store said.
fn sentence_of(error: &AppError) -> String {
    match error {
        AppError::Refused(code) => code.text().render(),
        AppError::Mistakes(mistakes) => crate::ai::tools::search_refusal(mistakes),
        AppError::RefusedAtField { code, field } => crate::ai::tools::field_refusal(*code, field),
        AppError::RefusedInput { field, choices } => {
            crate::ai::tools::input_refusal(field.as_deref(), choices)
        }
        AppError::Stale(_) | AppError::Conflict(_) => CHANGED.to_owned(),
        _ => COULD_NOT_RUN.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use bb_core::ErrorCode;

    use super::*;

    #[test]
    fn ai_21_a_value_refused_at_a_field_names_the_field_as_mcp_does() {
        let refused = AppError::RefusedAtField {
            code: ErrorCode::FieldTooLong,
            field: "title".to_owned(),
        };
        let sentence = sentence_of(&refused);
        assert_eq!(
            sentence,
            crate::ai::tools::field_refusal(ErrorCode::FieldTooLong, "title")
        );
        assert!(sentence.contains("title"), "{sentence}");
        assert_ne!(sentence, NOT_VALID);
    }
}
