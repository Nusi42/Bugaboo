//! What each tool takes (AI-21). The types are the single source: the JSON schema an AI app is
//! shown is generated from them, and the call is read into them, so the two cannot differ.
//!
//! No input asks the AI to choose a person to give work to, to rank or to judge people (COMP-10).
//! `assigned_to` is for the case where the person named the people themselves (ADR-0029
//! decision 9).

use bb_core::ErrorCode;
use bb_core::paging::{PAGE_SIZE_LEAST, PAGE_SIZE_MAX, page_size_within};
use serde::Deserialize;
use serde_json::Number;
use utoipa::ToSchema;
use utoipa::openapi::{Object, ObjectBuilder, Type};

use crate::auth::AppError;

/// The schema of the `limit` of a tool: a whole number in the range of a page (`bb_core::paging`),
/// described by the sentence of its refusal, so the schema an AI app is shown and the refusal say
/// the same.
fn limit_schema() -> Object {
    ObjectBuilder::new()
        .schema_type(Type::Integer)
        .minimum(Some(PAGE_SIZE_LEAST))
        .maximum(Some(PAGE_SIZE_MAX))
        .description(Some(ErrorCode::LimitOutOfRange.text().render()))
        .build()
}

/// The `limit` a tool was given, when it is one: a number outside the range of a page, 0, a
/// negative one and one that is not whole included, is refused with the range
/// (`request.limit-out-of-range`) and never cut to another number.
///
/// # Errors
/// `request.limit-out-of-range` for a number outside the range.
pub(super) fn limit_within(asked: Option<&Number>) -> Result<Option<u32>, AppError> {
    asked
        .map(|asked| {
            asked
                .as_i64()
                .and_then(page_size_within)
                .ok_or(AppError::Refused(ErrorCode::LimitOutOfRange))
        })
        .transpose()
}

/// Search the issues the person may read.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchIssuesInput {
    /// The search, in the search language (for example `title contains "brakes"` or
    /// `status group is not Done and priority is High`), or plain words to find in the title, the
    /// description and the comments.
    pub query: String,
    /// The most issues to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
}

/// Add up the issues a search finds, as the person would see them (QRY-08).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchTotalsInput {
    /// The search, in the search language; empty for every issue the person may read.
    pub query: String,
    /// The word of the field to group by (`priority`, `status`, `assigned to`, …); left out, only
    /// the total of all the issues.
    pub group_by: Option<String>,
    /// The sums wanted besides the count: `estimated`, `time_left`, `time_spent` and
    /// `number:<field>` for an own field of numbers.
    #[serde(default)]
    pub sums: Vec<String>,
    /// Where the page of groups after the last one starts (`next_cursor` of the answer before).
    pub cursor: Option<String>,
}

/// Read one issue.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GetIssueInput {
    /// The issue, by its readable ID (`WEB-142`) or its internal ID.
    pub issue: String,
}

/// Show the relation map of one issue, or of a search's results (ISS-16).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RelationMapInput {
    /// The issue the map starts from, by its readable ID (`WEB-142`) or its internal ID; or leave
    /// it out and give `query`.
    pub issue: Option<String>,
    /// A search in the search language whose results are mapped, instead of an issue.
    pub query: Option<String>,
    /// How many steps away the map of an issue walks; left out for the most the search language
    /// walks.
    pub steps: Option<u32>,
    /// Whether sub-issues and their parents are on the map; they are when left out.
    pub part_of: Option<bool>,
}

/// List the projects the person may see.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProjectsInput {
    /// Words that the name or the short name of a project holds.
    pub search: Option<String>,
    /// The most projects to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
}

/// The issues assigned to the person.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyWorkInput {
    /// The most issues to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
}

/// Create an issue.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateIssueInput {
    /// The project, by its ID or short name.
    pub project: String,
    /// The ID of the issue type.
    pub issue_type: String,
    /// What the issue is about.
    pub title: String,
    /// The long text, in Markdown.
    pub description: Option<String>,
    /// `low`, `normal`, `high` or `critical`.
    pub priority: Option<String>,
    /// The first day of work, as a date like `2026-11-14`.
    pub start_date: Option<String>,
    /// The day it should be done, as a date like `2026-11-14`. Never before the start date.
    pub due_date: Option<String>,
    /// The issue it is created under as a sub-issue, in the project of that issue. An agent can do
    /// this only under an issue that was handed over to it with *create sub-issues*.
    pub parent: Option<String>,
}

/// Change fields of an issue.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateIssueInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// The version of the issue that was read.
    pub version: i64,
    /// A new title.
    pub title: Option<String>,
    /// `low`, `normal`, `high` or `critical`.
    pub priority: Option<String>,
    /// The first day of work, as a date like `2026-11-14`; an empty text takes the date away.
    pub start_date: Option<String>,
    /// The day it should be done, as a date like `2026-11-14`, never before the start date; an
    /// empty text takes the date away.
    pub due_date: Option<String>,
    /// The IDs of the people it is assigned to. Set it only when the person asked for exactly these
    /// people; never choose a person.
    pub assigned_to: Option<Vec<String>>,
    /// The IDs of the releases it was found in, all of them, from `list_releases`.
    pub found_in_release: Option<Vec<String>>,
    /// The ID of the release it is planned for, from `list_releases`; an empty text takes it away.
    pub planned_for_release: Option<String>,
}

/// List the releases offered in a project.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ListReleasesInput {
    /// The project, by its ID or short name.
    pub project: String,
    /// The most releases to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
}

/// Move an issue to another status.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeStatusInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// The version of the issue that was read.
    pub version: i64,
    /// The key of the new status.
    pub status: String,
}

/// Write a comment.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddCommentInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// The comment, in Markdown.
    pub text: String,
}

/// Book the person's own time.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LogTimeInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// The day, as `2027-01-15`.
    pub date: String,
    /// How long, in whole minutes.
    pub minutes: u32,
    /// A note, in plain text.
    pub note: Option<String>,
}

/// Start the person's timer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartTimerInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
}

/// Stop the person's timer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StopTimerInput {
    /// The version of the timer that was read.
    pub version: i64,
}

/// Take an issue that was handed over to you.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// The version of the issue you read. When it is given and the issue changed since, nothing is
    /// taken and you are told what changed.
    pub version: Option<i64>,
}

/// Report a step of your attempt.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// Your plan, in Markdown, when you have one.
    pub plan: Option<String>,
    /// The minutes you spent on the attempt in all, as you count them. It is your word and never a
    /// time entry.
    pub minutes: u32,
    /// The cost of the attempt in all, in cents, as you count it.
    pub cost_cents: u32,
}

/// Ask a question.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AskInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// What you ask, in plain text.
    pub question: String,
}

/// Attach a result to your attempt.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AttachInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// `link` for an address such as a branch, a pull request or a test report, `check` for a check.
    pub kind: String,
    /// What you call it.
    pub label: String,
    /// The address, for `link`.
    pub address: Option<String>,
    /// `passed` or `failed`, for `check`. Bugaboo does not run the check; this is your word.
    pub outcome: Option<String>,
}

/// Give up on an issue.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GiveUpInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
    /// Why you give up, in plain text.
    pub reason: String,
}

/// Say that your attempt is ready for review.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SubmitInput {
    /// The issue, by its readable ID or its internal ID.
    pub issue: String,
}

/// Ask what changed since the mark you got last time.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangesSinceInput {
    /// The mark from the last answer. Leave it out the first time: nothing is told, and you get the
    /// mark of now.
    pub since: Option<String>,
    /// The most changes to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
}

/// Wait until work waits for you, then ask what changed since the mark you got last time.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitForWorkInput {
    /// The mark from the last answer, as for `changes_since`. Leave it out the first time.
    pub since: Option<String>,
    /// The most changes to answer with.
    #[schema(schema_with = limit_schema)]
    pub limit: Option<Number>,
    /// How many seconds to wait at most, from 1 to 300 (five minutes); 60 when left out. Keep the
    /// default behind a proxy that closes quiet connections. When the wait ends with nothing new,
    /// call again with the new mark.
    #[schema(minimum = 1, maximum = 300)]
    pub seconds: Option<u64>,
}

/// Hand issues of your own work over to another agent of your person.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HandOverInput {
    /// The other agent, by its name or its ID.
    pub agent: String,
    /// The issues, by their readable IDs or internal IDs: only issues handed over to you.
    pub issues: Vec<String>,
    /// A note for the other agent; it joins its brief.
    pub note: Option<String>,
    /// What the other agent may do besides what it always may: `change-fields`, `change-status`,
    /// `create-sub-issues`. Never more than your own hand-over of the issue lets you do.
    pub powers: Option<Vec<String>>,
    /// The fields it may change with `change-fields`. Never more than yours.
    pub fields: Option<Vec<String>>,
}

/// Undo what one of your own attempts changed.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoMyRunInput {
    /// The issue of your work, by its readable ID or its internal ID.
    pub issue: String,
    /// The number of the attempt; your newest attempt on the issue when left out.
    pub attempt: Option<i64>,
}

/// Propose a change under your standing rule.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposeInput {
    /// The ID of the standing rule.
    pub rule: String,
    /// The issue the rule found, by its readable ID or its internal ID.
    pub issue: String,
    /// `labels`, `tags`, `type`, `duplicate-of` or `found-in-release`.
    pub field: String,
    /// The value you propose.
    pub value: serde_json::Value,
}

/// One agent you ask the person for.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AskedAgentInput {
    /// The name of the agent; unique among the person's agents.
    pub name: String,
    /// What it is for, in a few words, such as `plans` or `reviews`.
    pub purpose: String,
    /// How many days its key should last. Leave it out for the default of the organization.
    pub key_days: Option<i64>,
}

/// Ask the person for agents, one for each part of the work. Nothing is made until they approve.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AskForAgentsInput {
    /// Why you ask, in a sentence the person reads.
    pub reason: String,
    /// The agents, in order.
    #[schema(inline)]
    pub agents: Vec<AskedAgentInput>,
}

/// Collect the keys of the agents the person approved, once.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CollectAgentKeysInput {
    /// The ID of the request, from the answer of `ask_for_agents`.
    pub request: String,
}

/// Search the documents the person may read: names, the newest text of pages and the text of PDF
/// and plain-text files (DOC-09).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchDocumentsInput {
    /// The words every hit holds; a word may end in `*` to find the words that start with it.
    pub words: String,
    /// The project to search in, by its short name; left out, every project whose documents you
    /// may see.
    pub project: Option<String>,
}

/// Read one document: a page's Markdown, or a file's facts and the text read from it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GetDocumentInput {
    /// The project of the document, by its short name.
    pub project: String,
    /// The address of the document, as `search_documents` gave it (`id`).
    pub document: String,
    /// The number of an older version; left out, the newest.
    pub version: Option<i64>,
}

/// Make a new page in a folder of a project. Nothing is made before the person sees it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePageInput {
    /// The project, by its short name.
    pub project: String,
    /// The address of the folder the page goes into; left out, the top of the documents.
    pub folder: Option<String>,
    /// The title of the page.
    pub title: String,
    /// The text of the page, in Markdown; left out with `ready_made`, the page starts from it.
    pub text: Option<String>,
    /// The name of a ready-made page the page starts from, instead of a text of its own.
    pub ready_made: Option<String>,
    /// For an agent: the issue it works on, by its readable ID. The page is made in the project of
    /// that issue, as a change of the running attempt, which *Undo my run* takes back.
    pub issue: Option<String>,
}
