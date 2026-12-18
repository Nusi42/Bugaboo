//! Listing and calling tools: the only path from the assistant, an AI app or an agent to a use case
//! (AI-04, AI-05, ADR-0013).
//!
//! A call runs as the actor, so it can never do or read more than the person; the scope of the key
//! or of the app only narrows. The tool is found in the registry and run through the function the
//! registry names; nothing here knows one tool from another. What the AI gets back is text: the
//! answer of the use case as the person may read it, without what is kept from AI, with every text
//! people wrote in a fence.

use bb_core::ErrorCode;
use bb_core::ai::{ToolCaller, ToolEffect, ToolOutcome, ToolScope};
use bb_core::event::RecordKind;
use bb_core::message::{self, Message};
use bb_core::sign_in::SecurityAction;
use bb_policy::{Authorized, Masked, Place};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::log::Called;
use super::preview::{ProposedChange, as_saved, proposed_changes};
use super::registry::{Need, Run, ToolSpec, registry};
use crate::access::Actor;
use crate::ai::context::{Part, PeopleMode, nonce, render};
use crate::auth::{AppError, AuthStore, Ctx};

/// Whether a call runs the tool or only says what it would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolMode {
    /// Run the tool. A tool that changes something is not run here: it is run by *Apply*, or by
    /// an app with the scope to change (the assistant and MCP packages).
    Run,
    /// Say what a tool that changes something would do, without saving. A tool that reads answers
    /// as it does when it runs.
    Preview,
    /// Save what the preview of a tool that changes something showed, with the use case of the
    /// tool, as the person, through the channel of the caller. Only a tool that changes something
    /// is applied.
    Apply,
}

/// One call of a tool.
pub struct ToolCallQuery {
    /// The secret of the session, or the access key, the call acts for.
    pub session_token: String,
    /// How the tool is called.
    pub caller: ToolCaller,
    /// The name an AI app gave itself, if it is one.
    pub app: Option<String>,
    /// What the app or the assistant was allowed, narrowing the person further.
    pub granted: ToolScope,
    /// How people are named in the answer.
    pub people: PeopleMode,
    /// The name of the tool.
    pub tool: String,
    /// Its input, as JSON.
    pub input: Value,
    /// Run it or preview it.
    pub mode: ToolMode,
}

/// What the AI reads back from a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolAnswer {
    /// The text, with the fences of the texts people wrote.
    pub text: String,
    /// For a preview or an *Apply*: what the tool changes, as the person may read it. Empty for a
    /// tool that reads. The AI reads `text`; this is for the person, and the assistant
    /// reads it back from the masked answer.
    pub changes: Vec<ProposedChange>,
    /// For an *Apply*: what makes it undone again, where the change made something new (a comment,
    /// a time entry, an issue, a running timer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<ToolUndo>,
    /// For an *Apply* that changed an issue: the version the issue is at after the change, as the
    /// write itself gave it back. *Undo* of fields is made on this version, so a change by
    /// somebody else in between is never overwritten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<i64>,
    /// The documents the call read (`get_document`), which the answer of the assistant names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<super::documents::AnswerDocument>,
}

/// What an *Apply* made, and so what *Undo* takes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum UndoKind {
    /// A comment.
    Comment,
    /// A time entry.
    TimeEntry,
    /// An issue.
    Issue,
    /// The running timer, which there is one of.
    Timer,
}

/// What *Undo* of an applied change takes away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolUndo {
    /// What was made.
    pub kind: UndoKind,
    /// Its ID; empty for the timer, which there is one of.
    pub id: String,
    /// The version it was made at, as the write gave it back: *Undo* takes it away only while it
    /// is still at this version.
    pub version: i64,
}

/// The name of the part an *Apply* leaves for the way back.
pub(super) const UNDO_PART: &str = "undo";

/// The name of the part an *Apply* leaves with what it saved ([`Saved`]).
const SAVED_PART: &str = "saved";

/// What an *Apply* saved. The call takes it out of the parts and tells it in one line under the
/// answer, so an answer of a call that saved never reads like a preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(super) enum Saved {
    /// A new issue, by its readable ID, at its first version.
    NewIssue {
        /// The readable ID.
        key: String,
        /// The version the write gave back.
        version: i64,
    },
    /// A change to an issue, at the version the write gave back: not read again, so it is the
    /// version of this change and never one a later change by somebody else made. *Undo* of fields
    /// is made on it.
    Issue {
        /// The readable ID.
        key: String,
        /// The version the write gave back.
        version: i64,
    },
    /// A change to an issue the actor may not name by its readable ID: the version is still the one
    /// *Undo* of fields is made on.
    Version {
        /// The version the write gave back.
        version: i64,
    },
    /// The timer was stopped before it ran a minute: nothing was booked.
    TimerStoppedEmpty,
    /// Something saved on an issue: a comment, a time entry, the timer, the work of an agent or a
    /// proposal.
    On {
        /// The readable ID of the issue.
        key: String,
    },
    /// A new page, by the address of its page.
    NewPage {
        /// The full address of the page.
        address: String,
    },
    /// Something saved that names no issue the actor may name.
    Done,
    /// A change that changed nothing, so nothing was written.
    Nothing,
}

impl Saved {
    /// Something saved on the issue with this readable ID, or [`Self::Done`] when the actor may not
    /// name it: the line never repeats an address the caller gave.
    pub(super) fn on(key: Option<String>) -> Self {
        key.map_or(Self::Done, |key| Self::On { key })
    }

    /// The part that carries it, among the parts of an *Apply*.
    pub(super) fn part(&self) -> Part {
        Part {
            name: SAVED_PART,
            value: serde_json::to_value(self).unwrap_or(Value::Null),
            author: bb_core::ai::AuthorKind::Assistant,
            project: None,
        }
    }

    /// The line the AI reads under the answer.
    fn sentence(&self) -> String {
        match self {
            Self::NewIssue { key, version } => {
                message::ai_saved_new_issue(message::AiSavedNewIssue {
                    issue: &key,
                    version: &version,
                })
            }
            Self::Issue { key, version } => message::ai_saved_issue(message::AiSavedIssue {
                issue: &key,
                version: &version,
            }),
            Self::Version { version } => message::ai_saved_version(version),
            Self::TimerStoppedEmpty => Message::from(message::AI_SAVED_TIMER_STOPPED_EMPTY),
            Self::On { key } => message::ai_saved_on(key),
            Self::NewPage { address } => message::ai_saved_new_page(address),
            Self::Done => Message::from(message::AI_SAVED_DONE),
            Self::Nothing => Message::from(message::AI_SAVED_NOTHING),
        }
        .render()
    }

    /// The version of a changed issue, which *Undo* of its fields is made on.
    pub(super) const fn version_of_change(&self) -> Option<i64> {
        match self {
            Self::Issue { version, .. } | Self::Version { version } => Some(*version),
            _ => None,
        }
    }
}

/// The line of an answer that shows nothing else, so it never reads like the sentence on fences
/// alone: a tool that reads found nothing, and the preview of a change has nothing to change.
fn nothing_shown(effect: ToolEffect) -> String {
    Message::from(match effect {
        ToolEffect::Reads => message::AI_ANSWER_NOTHING_FOUND,
        ToolEffect::Changes => message::AI_ANSWER_NO_CHANGE,
    })
    .render()
}

impl Masked for ToolAnswer {}

/// Ask which tools a caller may use.
pub struct ToolListQuery {
    /// The secret of the session, or the access key.
    pub session_token: String,
    /// What the app or the assistant was allowed.
    pub granted: ToolScope,
    /// How the tools are called, which decides what is kept from AI.
    pub caller: ToolCaller,
}

/// One tool as an AI app is shown it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ToolListing {
    /// The name.
    pub name: &'static str,
    /// What it does, in plain words.
    pub description: String,
    /// Whether it reads or changes.
    pub effect: ToolEffect,
    /// The schema of its input.
    pub input_schema: Value,
}

/// The tools a caller may use.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ToolList {
    /// The tools.
    pub tools: Vec<ToolListing>,
}

impl Masked for ToolList {}

/// What the actor may do with tools: a key that may only look, or an app that may only look, lists
/// and calls no tool that changes anything (AI-04).
fn effective_scope(actor: &Actor, granted: ToolScope) -> ToolScope {
    if actor.key_may_change() {
        granted
    } else {
        ToolScope::SeeOnly
    }
}

/// Whether the scope lets the actor call the tool and the tool is for this kind of actor: the gate
/// of every call, and the first half of what is listed.
fn may_call(actor: &Actor, granted: ToolScope, spec: &ToolSpec<impl AuthStore>) -> bool {
    effective_scope(actor, granted).covers(spec.scope()) && offered_to(actor, spec.tool)
}

/// Whether the tool is for this actor at all: a tool of agents only for an agent, and a tool about a
/// person's own time (M7-Q7) never for an agent.
fn offered_to(actor: &Actor, tool: bb_core::ai::Tool) -> bool {
    if tool.is_for_programs() {
        // A program signs in with a person's key or an app's grant; the assistant has neither.
        actor.key.is_some() && actor.agent().is_none()
    } else if actor.agent_at_work().is_some() {
        !tool.is_for_people()
    } else if actor.acts_for_the_organization() {
        // It has no hand-overs, standing rules or questions, and no time or agents of its own.
        !tool.is_for_people() && !tool.is_for_agents()
    } else {
        !tool.is_for_agents()
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Which of `tools` the actor may use somewhere, for the list: the call may be made
    /// ([`may_call`]), and some project meets what the tool needs ([`Need`]: the permission its use
    /// case checks), judged as the actor (narrowed to the key, the app or the work of the agent).
    /// A call is still judged by the use case at its place, so a tool left out is refused there as
    /// before. The view of the projects is read once, and only when a tool needs it.
    async fn usable<'t>(
        &self,
        actor: &Actor,
        asked: &ToolListQuery,
        tools: &'t [ToolSpec<S>],
    ) -> Result<Vec<&'t ToolSpec<S>>, AppError> {
        let mut seen = None;
        let mut usable = Vec::new();
        for spec in tools {
            if !may_call(actor, asked.granted, spec) {
                continue;
            }
            let need = spec.need();
            if !matches!(need, Need::Nothing) {
                if seen.is_none() {
                    seen = Some((
                        self.shown_to(actor).await?,
                        self.withheld(asked.caller).await?,
                    ));
                }
                // A project kept from AI allows no tool: the tool would find nothing there. Only
                // while the organization holds no project does its role for the whole
                // organization decide, as it will in the first project; once there are projects,
                // they decide, so a *No access* row or a mark *Never sent to AI* counts as it
                // does for the call.
                let allowed = seen.as_ref().is_some_and(|(shown, withheld)| {
                    if shown.holds_no_project() {
                        shown.at_organization(|held| need.met_by(held))
                    } else {
                        shown.anywhere(|project, held| {
                            !withheld.hides_project(project) && need.met_by(held)
                        })
                    }
                });
                if !allowed {
                    continue;
                }
            }
            usable.push(spec);
        }
        Ok(usable)
    }
}

/// The tools the caller may use, in the order of the registry.
///
/// # Errors
/// `auth.not-signed-in` without a person.
pub async fn list_tools<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ToolListQuery,
) -> Result<Authorized<ToolList>, AppError> {
    let actor = ctx.actor_of_message(&input.session_token).await?;
    let all = registry::<S>();
    let tools = ctx
        .usable(&actor, &input, &all)
        .await?
        .into_iter()
        .map(|spec| ToolListing {
            name: spec.name(),
            description: Message::from(spec.tool.description()).render(),
            effect: spec.effect(),
            input_schema: spec.input_schema(),
        })
        .collect();
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    Ok(held.authorize(ToolList { tools }))
}

/// How a call ended, for the log.
fn outcome_of<T>(result: &Result<T, AppError>) -> ToolOutcome {
    match result {
        Ok(_) => ToolOutcome::Done,
        Err(AppError::Refused(_) | AppError::Mistakes(_)) => ToolOutcome::Refused,
        Err(_) => ToolOutcome::Failed,
    }
}

/// Calls a tool as the person behind the session or key, and writes one row of the log of tool
/// calls whatever happens (never the content), also for a name that is no tool.
///
/// # Errors
/// `resource.not-found` for a tool that does not exist, `access.forbidden` for a tool the scope
/// does not allow (the security log gets a row), `request.invalid` for an input that is not the
/// tool's, and what the use case refuses: a search that names a field kept from AI is answered as a
/// search for a field that does not exist, and an issue or a project kept from AI as one that is
/// not there.
pub async fn call_tool<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    request: ToolCallQuery,
) -> Result<Authorized<ToolAnswer>, AppError> {
    let actor = ctx.actor_of_message(&request.session_token).await?;
    if request.caller.acts_by_itself() {
        // The call was counted per grant and per person at the entry of MCP (`mcp_identity`).
        ctx.enter_mcp();
    }
    let bytes_in = request.input.to_string().len();
    let tools = registry::<S>();
    let found = tools.iter().find(|spec| spec.name() == request.tool);
    let result = match found {
        None => {
            ctx.note(SecurityAction::AiToolRefused, Some(actor.person.id), None)
                .await;
            Err(AppError::Refused(ErrorCode::NotFound))
        }
        Some(spec) if !may_call(&actor, request.granted, spec) => {
            ctx.note(SecurityAction::AiToolRefused, Some(actor.person.id), None)
                .await;
            Err(AppError::Refused(ErrorCode::Forbidden))
        }
        Some(spec) => ctx.run_tool(&actor, spec, &request).await,
    };
    let outcome = if found.is_none() {
        ToolOutcome::Unknown
    } else {
        outcome_of(&result)
    };
    ctx.log_tool_call(Called {
        person: actor.person.id,
        caller: request.caller,
        app: request.app.as_deref(),
        tool: found.map(|spec| spec.tool),
        // A preview changes nothing, so the log calls it a read.
        effect: found.map(|spec| {
            if request.mode == ToolMode::Preview {
                ToolEffect::Reads
            } else {
                spec.effect()
            }
        }),
        bytes_in,
        bytes_out: result.as_ref().map_or(0, |answer| answer.text.len()),
        outcome,
    })
    .await;
    let answer = result?;
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    Ok(held.authorize(answer))
}

/// The way back an *Apply* left among its parts, taken out so the AI never reads it.
fn take_undo(parts: &mut Vec<Part>) -> Option<ToolUndo> {
    let at = parts.iter().position(|part| part.name == UNDO_PART)?;
    serde_json::from_value(parts.remove(at).value).ok()
}

/// What an *Apply* saved, taken out of the parts like the way back.
fn take_saved(parts: &mut Vec<Part>) -> Option<Saved> {
    let at = parts.iter().position(|part| part.name == SAVED_PART)?;
    serde_json::from_value(parts.remove(at).value).ok()
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The answer for a stale version, as the actor may read it: judged with the actor (an agent
    /// with its narrowing, an app with its grant), not with the person behind it, so the issue must be
    /// one the actor reaches and the fields are those it may see; and without a field that is kept
    /// from AI.
    async fn conflict_for_ai(
        &self,
        actor: &Actor,
        stale: &crate::editing::Stale,
        withheld: &crate::ai::Withheld,
    ) -> AppError {
        let is_issue = stale.record.kind == bb_core::event::EntityKind::from(RecordKind::Issue);
        let issue = match bb_core::id::IssueId::from_bytes(stale.record.id.to_bytes()) {
            Ok(id) if is_issue => self.seen_issue_by_id(actor, id).await,
            _ => Ok(None),
        };
        let (issue, held) = match issue {
            Ok(Some(found)) => found,
            Ok(None) => return AppError::Refused(ErrorCode::NotFound),
            Err(error) => return error,
        };
        let hidden = |field: &str| {
            bb_core::fields::FieldKey::from_code(field).is_some_and(|key| {
                withheld.hides_field(key)
                    || held.field_level_for(Some(issue.issue_type), key)
                        < bb_core::access::FieldLevel::CanSee
            })
        };
        match self.conflict_of(stale).await {
            AppError::Conflict(mut conflict) => {
                conflict.fields.retain(|field| !hidden(field));
                conflict.current.retain(|field, _| !hidden(field));
                // Who changed it was judged for the person; an agent is told what changed, not by
                // whom.
                conflict.changed_by = None;
                AppError::Conflict(conflict)
            }
            other => other,
        }
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Runs the tool for an actor whose scope allows it, through the function the registry names,
    /// and writes what the AI reads.
    async fn run_tool(
        &self,
        actor: &Actor,
        spec: &ToolSpec<S>,
        request: &ToolCallQuery,
    ) -> Result<ToolAnswer, AppError> {
        // An AI app that was given the scope to change runs a tool that changes something at once, as
        // its own act: that is *Apply* for it. The assistant only proposes, and *Apply* is the
        // person's.
        let mode = if request.caller.acts_by_itself()
            && request.mode == ToolMode::Run
            && spec.effect() == ToolEffect::Changes
        {
            ToolMode::Apply
        } else {
            request.mode
        };
        let refused = match mode {
            // A tool that changes something is run by *Apply* and by apps with the scope to change.
            ToolMode::Run => spec.effect() == ToolEffect::Changes,
            ToolMode::Preview => false,
            ToolMode::Apply => spec.effect() != ToolEffect::Changes,
        };
        if refused {
            return Err(AppError::Refused(ErrorCode::Forbidden));
        }
        // What is kept from AI is read first, for a preview as for a read.
        let withheld = self.withheld(request.caller).await?;
        // Whoever calls, what a tool reads of documents is read by AI (AI-03), until it returns.
        let _for_ai = self.read_for_ai(withheld.clone());
        let run = Run {
            actor,
            token: request.session_token.as_str(),
            input: &request.input,
            withheld: &withheld,
            caller: request.caller,
            schema: spec.schema_maker(),
        };
        let outcome = if mode == ToolMode::Apply {
            // What an agent changes counts against its limits, before anything is written.
            if actor.agent().is_some() {
                self.expect_change();
            }
            let applied = spec
                .apply(self, run)
                .ok_or(AppError::Refused(ErrorCode::Forbidden))?;
            // What the use case records says it was made through the assistant or an AI app.
            self.act_through(request.caller.channel());
            let result = applied.await;
            self.settle_agent_change(result.is_ok());
            result
        } else {
            spec.run(self, run).await
        };
        let mut parts = match outcome {
            Ok(parts) => parts,
            // A change made from an old version tells what changed, as the actor may read it and
            // without what is kept from AI.
            Err(AppError::Stale(stale)) => {
                return Err(self.conflict_for_ai(actor, &stale, &withheld).await);
            }
            Err(error) => return Err(error),
        };
        let documents = super::documents::documents_read(&parts);
        let undo = take_undo(&mut parts);
        let saved = take_saved(&mut parts);
        if mode == ToolMode::Apply {
            as_saved(&mut parts);
        }
        let changes = if spec.effect() == ToolEffect::Changes {
            proposed_changes(&parts)
        } else {
            Vec::new()
        };
        let people = self
            .people_as(actor.person.id, request.people, &parts)
            .await?;
        let mut text = render(&parts, &people, &nonce()?);
        let last = match &saved {
            Some(saved) => Some(saved.sentence()),
            None if parts.is_empty() => Some(nothing_shown(spec.effect())),
            None => None,
        };
        if let Some(last) = last {
            text.push_str(&last);
            text.push('\n');
        }
        Ok(ToolAnswer {
            text,
            changes,
            undo,
            version: saved.as_ref().and_then(Saved::version_of_change),
            documents,
        })
    }
}
