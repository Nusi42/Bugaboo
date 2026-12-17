//! Agent work (AI-31 to AI-35, ADR-0029): the rules of hand-overs, standing rules and the review,
//! written once and free of storage.
//!
//! A person gives an agent work in two ways only: a hand-over of issues by their IDs, or a standing
//! rule over a saved search that proposes or hands over what it finds. What the agent does on an issue is its own record.
//! The functions here answer the questions both the use cases and the jobs ask: when does it end,
//! what is missing in the brief, is an attempt accepted by itself.

use jiff::{SignedDuration, Timestamp};

use crate::settings::{AGENTS_HAND_OVER_DAYS, AGENTS_RULE_DAYS, SettingDefinition};

/// The default of a whole-number setting, or 0 for a setting that is none.
const fn default_days(definition: &SettingDefinition) -> i64 {
    match definition.default_integer() {
        Some(days) => days,
        None => 0,
    }
}

/// The largest value of a bounded whole-number setting, or 0 for one that is not.
const fn most_days(definition: &SettingDefinition) -> i64 {
    match definition.bounds() {
        Some((_, most)) => most,
        None => 0,
    }
}

/// A hand-over ends after this many days unless the person set another end (ADR-0029, decision
/// 3); the number is the default of the setting `agents.hand-over-days`, written there once.
pub const DEFAULT_HAND_OVER_DAYS: i64 = default_days(AGENTS_HAND_OVER_DAYS.definition());
/// The longest a hand-over can last, so no work stays open for good (the bound of the setting).
pub const MOST_HAND_OVER_DAYS: i64 = most_days(AGENTS_HAND_OVER_DAYS.definition());
/// A standing rule runs out after this many days unless set otherwise (the default of the setting
/// `agents.rule-days`); with the setting `agents.rules-never-run-out` on, a rule can also have no
/// end.
pub const DEFAULT_RULE_DAYS: i64 = default_days(AGENTS_RULE_DAYS.definition());
/// The longest a standing rule can last, however often it is set or renewed (the bound of the
/// setting).
pub const MOST_RULE_DAYS: i64 = most_days(AGENTS_RULE_DAYS.definition());
/// The notification *A standing rule runs out soon* comes this many days before the end.
pub const RULE_WARNING_DAYS: i64 = 3;
/// The most issues one hand-over names.
pub const MOST_ISSUES_OF_A_HAND_OVER: usize = 100;
/// How long *Wait for work* waits when the agent does not say: a minute, below the time after which
/// common proxies (about 100 seconds) and many clients give up on a quiet connection (ADR-0029,
/// amendment M9).
pub const WAIT_SECONDS_DEFAULT: u64 = 60;
/// The longest *Wait for work* waits for one call: five minutes, for a setup without a proxy.
pub const WAIT_SECONDS_MOST: u64 = 300;
/// How deep a chain of hand-overs goes: a person's hand-over is at depth 0, a hand-over by an agent
/// one deeper than the agent's own hand-over of that issue (ADR-0029, amendment M9). Three steps
/// cover plan, build and check; with one open hand-over of an issue per agent no loop gets past it.
pub const MOST_HAND_OVER_DEPTH: i64 = 3;

words! {
    /// The state of the agent work on an issue. It is not the issue's status.
    pub enum AgentWorkState {
        /// Handed over, and the agent has not taken it yet.
        WaitingForTheAgent => "waiting-for-the-agent",
        /// An attempt is running.
        AgentWorking => "agent-working",
        /// A question or a plan waits for a person.
        WaitingForYou => "waiting-for-you",
        /// An attempt is ready and waits for the review.
        ReadyForReview => "ready-for-review",
        /// The agent gave up, with a reason.
        AgentGaveUp => "agent-gave-up",
        /// The agent was stopped, its person lost access, or the hand-over ran out.
        Stopped => "stopped",
    }
    messages name = "agent-work.state."
}

crate::words_in_api!(AgentWorkState, "The state of the agent work on an issue.");

words! {
    /// Why work on an issue stopped, when it stopped without a review and without the agent giving up.
    pub enum StopCause {
        /// The agent was stopped: by its person, by an administrator, or with every agent of a person.
        AgentStopped => "agent-stopped",
        /// The person the agent works for lost the right to agents.
        AccessLost => "access-lost",
        /// The agent was given to another person, and what it was handed stops.
        HandedOn => "handed-on",
        /// The hand-over ran out.
        RanOut => "ran-out",
    }
}

crate::words_in_api!(StopCause, "Why work on an issue stopped.");

words! {
    /// What work that waits for a person waits for (*My agents*, *Waiting for you*).
    pub enum WaitsFor {
        /// A question of the agent.
        Question => "question",
        /// A plan to approve.
        Plan => "plan",
        /// A result to review.
        Review => "review",
    }
}

crate::words_in_api!(WaitsFor, "What work that waits for a person waits for.");

words! {
    /// What a hand-over lets the agent do on top of what it always may (read the issue and what it
    /// links to, comment, report, attach results, link related issues).
    pub enum HandOverPower {
        /// Change the fields the hand-over names.
        ChangeFields => "change-fields",
        /// Change the status.
        ChangeStatus => "change-status",
        /// Create sub-issues.
        CreateSubIssues => "create-sub-issues",
    }
}

crate::words_in_api!(
    HandOverPower,
    "What a hand-over lets the agent do besides what it always may."
);

words! {
    /// How a standing rule works on what its saved search finds (ADR-0029, amendment "Rules that
    /// hand over"). It is chosen when the rule is made and does not change.
    pub enum RuleWay {
        /// The agent reads what the rule finds and proposes; nothing changes until a person applies it.
        Propose => "propose",
        /// Each issue the rule finds is handed over to the agent, once.
        HandOver => "hand-over",
    }
}

crate::words_in_api!(RuleWay, "How a standing rule works on what it finds.");

words! {
    /// The fields a standing rule may propose a change to. Never a field that holds people, never the
    /// status: the list is closed, so there is no word for them (COMP-10).
    pub enum RuleField {
        /// Labels.
        Labels => "labels",
        /// Tags.
        Tags => "tags",
        /// The type of the issue.
        Type => "type",
        /// Duplicate of.
        DuplicateOf => "duplicate-of",
        /// Found in release.
        FoundInRelease => "found-in-release",
    }
}

crate::words_in_api!(
    RuleField,
    "A field a standing rule may propose a change to."
);

words! {
    /// The answers of a review.
    pub enum ReviewAnswer {
        /// Keep the result; the hand-over ends.
        Accept => "accept",
        /// Try again; the note joins the brief.
        SendBack => "send-back",
        /// Undo everything the attempts changed.
        ThrowAway => "throw-away",
    }
}

crate::words_in_api!(ReviewAnswer, "How a person answers a result at the review.");

words! {
    /// The result of one check an agent attached (M7-Q8). Bugaboo does not run or verify checks.
    pub enum CheckResult {
        /// The check passed.
        Passed => "passed",
        /// The check failed.
        Failed => "failed",
    }
}

crate::words_in_api!(
    CheckResult,
    "The result of a check an agent attached to an attempt."
);

words! {
    /// The parts of a brief that a hand-over takes from the issue. What is missing is named, and
    /// never stops the hand-over.
    pub enum BriefPart {
        /// The description.
        Description => "description",
        /// *Steps to reproduce*.
        StepsToReproduce => "steps-to-reproduce",
        /// *Done when*.
        DoneWhen => "done-when",
    }
    messages name = "agent-work.lack-"
}

crate::words_in_api!(BriefPart, "A part of a brief taken from the issue.");

/// The parts of the brief that the issue leaves empty, in the order of [`BriefPart`]. A part the
/// reader may not see (`None`) is not named: whether it is empty is not theirs to learn.
#[must_use]
pub fn missing_in_brief(
    description: &str,
    steps: Option<&str>,
    done_when: Option<&str>,
) -> Vec<BriefPart> {
    [
        (BriefPart::Description, Some(description)),
        (BriefPart::StepsToReproduce, steps),
        (BriefPart::DoneWhen, done_when),
    ]
    .into_iter()
    .filter(|(_, text)| text.is_some_and(|text| text.trim().is_empty()))
    .map(|(part, _)| part)
    .collect()
}

/// Why an end cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndError {
    /// The end is not after the start, or is further away than the longest.
    OutOfRange,
    /// A rule with no end was asked for where the organization does not allow it.
    NotAllowed,
}

/// The end of something that lasts `days` from `start`, for `days` of `1..=most`; `None` takes the
/// default.
fn end_after(
    start: Timestamp,
    days: Option<i64>,
    default: i64,
    most: i64,
) -> Result<Timestamp, EndError> {
    let days = days.unwrap_or(default);
    if !(1..=most).contains(&days) {
        return Err(EndError::OutOfRange);
    }
    start
        .checked_add(SignedDuration::from_hours(24 * days))
        .map_err(|_| EndError::OutOfRange)
}

/// The end of a hand-over made at `start`: 14 days unless set, at most 90.
///
/// # Errors
/// [`EndError::OutOfRange`] for fewer than one day or more than the most.
pub fn hand_over_end(start: Timestamp, days: Option<i64>) -> Result<Timestamp, EndError> {
    end_after(start, days, DEFAULT_HAND_OVER_DAYS, MOST_HAND_OVER_DAYS)
}

/// The end of a standing rule made or renewed at `start`: 30 days unless set, never more than 90.
///
/// # Errors
/// [`EndError::OutOfRange`] for fewer than one day or more than 90.
pub fn rule_end(start: Timestamp, days: Option<i64>) -> Result<Timestamp, EndError> {
    end_after(start, days, DEFAULT_RULE_DAYS, MOST_RULE_DAYS)
}

/// The end of a standing rule as a person asked for it: `never` is a rule with no end (`None`),
/// allowed only where the organization allows it; otherwise the end after `days` (30 unless set,
/// at most 90).
///
/// # Errors
/// [`EndError::NotAllowed`] for `never` where it is not allowed, [`EndError::OutOfRange`] for days
/// out of range (also with `never`, which names no days).
pub fn rule_end_asked(
    start: Timestamp,
    days: Option<i64>,
    never: bool,
    never_allowed: bool,
) -> Result<Option<Timestamp>, EndError> {
    match (never, days) {
        (true, Some(_)) => Err(EndError::OutOfRange),
        (true, None) if never_allowed => Ok(None),
        (true, None) => Err(EndError::NotAllowed),
        (false, days) => rule_end(start, days).map(Some),
    }
}

/// When the warning that a rule runs out comes: three days before its end.
#[must_use]
pub fn rule_warning_at(end: Timestamp) -> Option<Timestamp> {
    end.checked_sub(SignedDuration::from_hours(24 * RULE_WARNING_DAYS))
        .ok()
}

/// The members of an issue an agent can be given to change, by their keys: the word of the field
/// in the catalogue (`Field::code`) as events and levels name it.
pub mod issue_member {
    use crate::fields::Field;

    /// The issue type.
    pub const ISSUE_TYPE: &str = "issue-type";
    /// The title.
    pub const TITLE: &str = Field::Title.code();
    /// The description.
    pub const DESCRIPTION: &str = Field::Description.code();
    /// The status: only when the hand-over ticked it.
    pub const STATUS: &str = Field::Status.code();
    /// The priority.
    pub const PRIORITY: &str = Field::Priority.code();
    /// *Estimated time*.
    pub const ESTIMATED_TIME: &str = Field::EstimatedTime.code();
    /// *Time left*.
    pub const TIME_LEFT: &str = Field::TimeLeft.code();
    /// *Start date*.
    pub const START_DATE: &str = Field::StartDate.code();
    /// *Due date*.
    pub const DUE_DATE: &str = Field::DueDate.code();
    /// The labels.
    pub const LABELS: &str = Field::Labels.code();
    /// The tags.
    pub const TAGS: &str = Field::Tags.code();
    /// The relations of an issue: an agent links related issues without being given anything, and
    /// takes a link away only when it was given this.
    pub const RELATIONS: &str = "relations";
    /// The comments of an issue: an agent adds its own, and edits, deletes or restores one only
    /// when it was given this.
    pub const COMMENTS: &str = "comments";
    /// The attachments of an issue: an agent attaches results, and deletes or restores a file only
    /// when it was given this.
    pub const ATTACHMENTS: &str = "attachments";
    /// *Assigned to*: holds people.
    pub const ASSIGNED_TO: &str = Field::AssignedTo.code();
    /// *Reported by*: holds people.
    pub const REPORTED_BY: &str = Field::ReportedBy.code();
    /// The followers of an issue: hold people.
    pub const FOLLOWERS: &str = "followers";

    /// The members a hand-over can name next to the own fields of the catalogue; the status is
    /// ticked as a power, never named.
    pub const NAMEABLE: [&str; 13] = [
        TITLE,
        DESCRIPTION,
        PRIORITY,
        ESTIMATED_TIME,
        TIME_LEFT,
        START_DATE,
        DUE_DATE,
        ISSUE_TYPE,
        LABELS,
        TAGS,
        RELATIONS,
        COMMENTS,
        ATTACHMENTS,
    ];

    /// The members that hold people. An agent never changes one of them, whatever it was given
    /// (ADR-0029, decision 3; COMP-10).
    pub const PEOPLE: [&str; 3] = [ASSIGNED_TO, FOLLOWERS, REPORTED_BY];

    /// Whether the member holds people.
    #[must_use]
    pub fn holds_people(member: &str) -> bool {
        PEOPLE.contains(&member)
    }
}

/// What an agent may change on one issue, from the hand-overs and standing rules it works under
/// (ADR-0029, decision 3). Reading, commenting, reporting and attaching are always allowed and are
/// not part of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowance {
    /// The members of the issue it may change, by their keys.
    pub fields: Vec<String>,
    /// Whether it may change the status.
    pub status: bool,
    /// Whether it may create sub-issues.
    pub sub_issues: bool,
}

impl Allowance {
    /// The allowance a hand-over gives: its ticks and, when it may change fields, the named ones.
    #[must_use]
    pub fn of_hand_over(powers: &[HandOverPower], fields: &[String]) -> Self {
        Self {
            fields: if powers.contains(&HandOverPower::ChangeFields) {
                fields.to_vec()
            } else {
                Vec::new()
            },
            status: powers.contains(&HandOverPower::ChangeStatus),
            sub_issues: powers.contains(&HandOverPower::CreateSubIssues),
        }
    }

    /// Adds what another hand-over allows on the same issue.
    pub fn add(&mut self, other: Self) {
        for field in other.fields {
            if !self.fields.contains(&field) {
                self.fields.push(field);
            }
        }
        self.status |= other.status;
        self.sub_issues |= other.sub_issues;
    }

    /// Whether the agent may change this member of the issue: never one that holds people, and
    /// the status only when it was ticked.
    #[must_use]
    pub fn may_change(&self, member: &str, status_member: &str) -> bool {
        if issue_member::holds_people(member) {
            return false;
        }
        if member == status_member {
            return self.status;
        }
        self.fields.iter().any(|field| field == member)
    }
}

/// The words a search names the agent that works on an issue and where its work is by, written
/// from their codes like the words of the fields (`agent`, `agent state`): the one place they are
/// written, for the search language and for the browser's list of words.
#[must_use]
pub fn agent_search_words() -> [String; 2] {
    [
        crate::fields::code_word("agent"),
        crate::fields::code_word("agent-state"),
    ]
}

/// The state of agent work after the agent is stopped or its person loses access: open work is
/// *Stopped*, work that ended stays as it ended.
#[must_use]
pub fn after_stop(state: AgentWorkState) -> AgentWorkState {
    AgentWorkState::Stopped.or_keep_ended(state)
}

impl AgentWorkState {
    fn or_keep_ended(self, was: Self) -> Self {
        if Self::ENDED.contains(&was) {
            was
        } else {
            self
        }
    }

    /// The states that end work: the agent gave up, or it was stopped. Everything that asks whether
    /// work is open (use cases, statements, searches) asks through this.
    pub const ENDED: [Self; 2] = [Self::AgentGaveUp, Self::Stopped];

    /// Whether the work is still open (an attempt may start or go on).
    #[must_use]
    pub fn is_open(self) -> bool {
        !Self::ENDED.contains(&self)
    }

    /// The states in which an attempt is running.
    pub const IN_ATTEMPT: [Self; 2] = [Self::AgentWorking, Self::WaitingForYou];

    /// Whether an attempt is running in this state: the agent works, or has asked and waits. Of two
    /// pieces of work on one issue, only one is in an attempt at a time (ADR-0029, decision 9). The
    /// one place that says it.
    #[must_use]
    pub const fn in_attempt(self) -> bool {
        matches!(self, Self::AgentWorking | Self::WaitingForYou)
    }

    /// The states in which work waits for a person: a question or a plan to answer, a result to
    /// review. The one list; the statements of the store and `waits_for` read it.
    pub const WAITING_FOR_A_PERSON: [Self; 2] = [Self::WaitingForYou, Self::ReadyForReview];

    /// Whether work in this state waits for a person.
    #[must_use]
    pub fn waits_for_a_person(self) -> bool {
        Self::WAITING_FOR_A_PERSON.contains(&self)
    }

    /// What work in this state waits for, when it waits for a person: a result to review, a
    /// question when one is unanswered, and a plan otherwise. The one place that says it.
    #[must_use]
    pub fn waits_for(self, question_open: bool) -> Option<WaitsFor> {
        if !self.waits_for_a_person() {
            return None;
        }
        Some(match self {
            Self::ReadyForReview => WaitsFor::Review,
            _ if question_open => WaitsFor::Question,
            _ => WaitsFor::Plan,
        })
    }

    /// The state after a question: *Waiting for you*. None for work that cannot ask: work that
    /// ended, and a result that waits for its review (the one place that says so).
    #[must_use]
    pub fn after_question(self) -> Option<Self> {
        (self.is_open() && self != Self::ReadyForReview).then_some(Self::WaitingForYou)
    }
}

/// Whether a result an agent attached as a link is a web address: `http` or `https`, with a host, and
/// nothing that is not part of an address. The one rule for the link of a result, so that no other
/// scheme (`javascript:`, `data:`, `file:`) is ever stored to be shown as a link.
#[must_use]
pub fn is_web_address(text: &str) -> bool {
    let rest = ["https://", "http://"].iter().find_map(|scheme| {
        text.get(..scheme.len())
            .filter(|start| start.eq_ignore_ascii_case(scheme))
            .map(|_| &text[scheme.len()..])
    });
    // Only printable ASCII after the scheme: no space, no control and no format character (the
    // right-to-left override U+202E and its kind) that could make an address read as another.
    rest.is_some_and(|rest| {
        rest.chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
            && rest.chars().all(|each| each.is_ascii_graphic())
    })
}

/// Whether an attempt is accepted by itself (M7-Q8): only when the project allows it, the
/// hand-over did not turn it off, the attempt has at least one check, and every check passed.
#[must_use]
pub fn accepts_by_itself(
    project_allows: bool,
    hand_over_allows: bool,
    checks: &[CheckResult],
) -> bool {
    project_allows
        && hand_over_allows
        && !checks.is_empty()
        && checks.iter().all(|check| *check == CheckResult::Passed)
}

#[cfg(test)]
mod tests {
    use super::is_web_address;

    #[test]
    fn ai_36_only_a_web_address_is_a_link_a_result_may_carry() {
        for good in [
            "https://example.test/pull/1",
            "HTTP://example.test",
            "http://a",
        ] {
            assert!(is_web_address(good), "{good}");
        }
        for bad in [
            "",
            "https://",
            "https:// x",
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///x",
            "//example.test",
            "https://exa mple.test",
            "https://a\u{7}b",
            "https://example.test/\u{202e}gpj.exe",
            "https://ex\u{430}mple.test",
            "https://example.test/\u{200b}",
        ] {
            assert!(!is_web_address(bad), "{bad}");
        }
    }

    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn ai_31_a_hand_over_runs_out_after_14_days() {
        let start = at("2026-11-01T10:00:00Z");
        assert_eq!(hand_over_end(start, None), Ok(at("2026-11-15T10:00:00Z")));
        assert_eq!(hand_over_end(start, Some(0)), Err(EndError::OutOfRange));
    }

    #[test]
    fn ai_31_the_brief_names_what_is_missing_and_does_not_stop_the_hand_over() {
        let missing = missing_in_brief("Crash on save", Some("  "), Some(""));
        assert_eq!(
            missing,
            vec![BriefPart::StepsToReproduce, BriefPart::DoneWhen]
        );
        assert!(missing_in_brief("a", Some("b"), Some("c")).is_empty());
        // A part the reader may not see is not named, empty or not.
        assert_eq!(
            missing_in_brief("a", None, Some("")),
            vec![BriefPart::DoneWhen]
        );
    }

    #[test]
    fn ai_32_a_standing_rule_runs_out_after_30_days_and_never_after_more_than_90() {
        let start = at("2026-11-01T00:00:00Z");
        assert_eq!(rule_end(start, None), Ok(at("2026-12-01T00:00:00Z")));
        assert!(rule_end(start, Some(MOST_RULE_DAYS)).is_ok());
        assert_eq!(rule_end(start, Some(91)), Err(EndError::OutOfRange));
        let end = at("2026-12-01T00:00:00Z");
        assert_eq!(rule_warning_at(end), Some(at("2026-11-28T00:00:00Z")));
    }

    #[test]
    fn m7_wp14_a_rule_has_no_end_only_where_the_organization_allows_it() {
        let start = at("2026-11-01T00:00:00Z");
        assert_eq!(rule_end_asked(start, None, true, true), Ok(None));
        assert_eq!(
            rule_end_asked(start, None, true, false),
            Err(EndError::NotAllowed)
        );
        assert_eq!(
            rule_end_asked(start, Some(10), true, true),
            Err(EndError::OutOfRange)
        );
        assert_eq!(
            rule_end_asked(start, None, false, false),
            Ok(Some(at("2026-12-01T00:00:00Z")))
        );
        // The allowance does not lift the bound of days.
        assert_eq!(
            rule_end_asked(start, Some(91), false, true),
            Err(EndError::OutOfRange)
        );
    }

    #[test]
    fn ai_32_a_standing_rule_never_changes_people_fields() {
        // The list of fields is closed: no word names a field of people or the status.
        for field in RuleField::ALL {
            let code = field.code();
            for forbidden in ["assigned-to", "followers", "reported-by", "status"] {
                assert_ne!(code, forbidden);
            }
        }
    }

    #[test]
    fn ai_32_an_agent_never_changes_a_member_that_holds_people_or_the_status_unasked() {
        let hand_over = Allowance::of_hand_over(
            &[HandOverPower::ChangeFields],
            &[
                issue_member::TITLE.to_owned(),
                issue_member::ASSIGNED_TO.to_owned(),
            ],
        );
        assert!(hand_over.may_change("title", "status"));
        assert!(
            !hand_over.may_change("assigned-to", "status"),
            "people never"
        );
        assert!(!hand_over.may_change("status", "status"), "not ticked");
        assert!(!hand_over.may_change("priority", "status"), "not named");
        let status = Allowance::of_hand_over(&[HandOverPower::ChangeStatus], &[]);
        assert!(status.may_change("status", "status"));
    }

    #[test]
    fn ai_33_open_work_becomes_stopped_and_ended_work_stays() {
        assert_eq!(
            after_stop(AgentWorkState::AgentWorking),
            AgentWorkState::Stopped
        );
        assert_eq!(
            after_stop(AgentWorkState::WaitingForYou),
            AgentWorkState::Stopped
        );
        assert_eq!(
            after_stop(AgentWorkState::AgentGaveUp),
            AgentWorkState::AgentGaveUp
        );
    }

    #[test]
    fn ai_34_a_question_sets_waiting_for_you() {
        assert_eq!(
            AgentWorkState::AgentWorking.after_question(),
            Some(AgentWorkState::WaitingForYou)
        );
        assert_eq!(AgentWorkState::Stopped.after_question(), None);
        assert_eq!(AgentWorkState::ReadyForReview.after_question(), None);
    }

    #[test]
    fn ai_35_an_attempt_without_a_check_or_with_a_failed_one_waits_for_a_person() {
        use CheckResult::{Failed, Passed};
        assert!(accepts_by_itself(true, true, &[Passed, Passed]));
        assert!(!accepts_by_itself(true, true, &[]));
        assert!(!accepts_by_itself(true, true, &[Passed, Failed]));
        assert!(!accepts_by_itself(false, true, &[Passed]));
        assert!(!accepts_by_itself(true, false, &[Passed]));
    }
}
