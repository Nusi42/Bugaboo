//! The book of a run: what each person kept, was refused and read. The people write it while they
//! work (the test of the server in memory, the driver of `cargo xtask load` as a JSON file); the
//! rules that judge it are in [`crate::judge`] and nowhere else.

use serde::{Deserialize, Serialize};

/// An issue the people work on.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Work {
    /// The ID of the issue.
    pub id: String,
    /// Its readable ID.
    pub key: String,
    /// The ID of the Guest who reported it; none for an issue the team made. A Guest hears only
    /// of the issues they reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reporter: Option<String>,
}

/// A change the server kept.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Kept {
    /// The readable ID of the issue.
    pub key: String,
    /// The version the issue had after the change.
    pub version: i64,
    /// The description, when the change was a save of the description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The title, when the change was a new title (M3-F93).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The key of the status, when the change was a status change under the workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// A version of an issue that a person read.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Seen {
    /// Who read it (the number of the person in the run).
    pub person: u32,
    /// The readable ID of the issue.
    pub key: String,
    /// The version they read.
    pub version: i64,
}

/// How the text of a draft came to an end.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftEnd {
    /// The save went through: the text is the description now.
    Saved,
    /// The save was refused (a lost lock, a take-over, a changed text): the text stays as the draft.
    Refused,
    /// The editor went away without letting go: the heartbeat draft stays.
    Vanished,
}

/// The text of a draft that somebody sent with a heartbeat, and what became of it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Drafted {
    /// The ID of the person.
    pub holder: String,
    /// The readable ID of the issue.
    pub key: String,
    /// The text.
    pub text: String,
    /// What became of it.
    pub ending: DraftEnd,
    /// For a refused save: whether the person found the text as their draft at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_as_draft: Option<bool>,
}

/// A save of a page the server kept, or a restore of one of its versions (architecture §11, "Ten
/// people on documents").
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PageKept {
    /// The ID of the page.
    pub page: String,
    /// The version the page had after it.
    pub version: i64,
    /// The text it saved.
    pub text: String,
    /// The ID of the person.
    pub by: String,
}

/// The text a person typed into a page, and what became of it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PageTyped {
    /// The ID of the page.
    pub page: String,
    /// The ID of the person.
    pub holder: String,
    /// The text.
    pub text: String,
    /// What became of it.
    pub ending: DraftEnd,
    /// For a refused save: whether the person found the text as their draft at once; none when
    /// the editor could not show it, as for a page that went into the trash (the draft is then
    /// read from the database).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_as_draft: Option<bool>,
}

/// People who locked one file at the same moment, and who got the lock.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FileLockRace {
    /// The ID of the file.
    pub file: String,
    /// The IDs of the people who asked.
    pub people: Vec<String>,
    /// The IDs of the people the server gave the lock.
    pub locked: Vec<String>,
}

/// A new version of a file the server kept.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FileUploaded {
    /// The ID of the file.
    pub file: String,
    /// The version the file had after it.
    pub version: i64,
    /// The ID of the person.
    pub by: String,
}

/// What a person read of the documents of a project after a folder was restricted.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DocumentsRead {
    /// The ID of the person.
    pub person: String,
    /// Whether the person is outside the groups of the restriction.
    pub kept_out: bool,
    /// The IDs of the folders and documents the read named.
    pub saw: Vec<String>,
}

/// A search a person made while others changed data, and what they were told (architecture §11,
/// "Searches while others change data").
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Searched {
    /// The ID of the person.
    pub holder: String,
    /// The text of the search.
    pub query: String,
    /// Whether the search asks for every issue the person reads, which no change of the run alters.
    pub everything: bool,
    /// Whether the search reads the own field that Guests may not see.
    pub reads_hidden: bool,
    /// The readable IDs of the issues the first page held.
    pub found: Vec<String>,
    /// Whether there was a page after the first.
    pub more: bool,
    /// What the count line said, for a search that asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// The code of the refusal, when the search was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// A change of a work day that the server kept: a start, a tap of a break, an end, a change typed
/// afterwards.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Dayed {
    /// The ID of the person whose day it is.
    pub person: String,
    /// The date of the day (`2027-01-14`).
    pub date: String,
}

/// An agent of the run and the person who answers for it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Agented {
    /// The ID of the agent.
    pub agent: String,
    /// The ID of the person responsible for it.
    pub person: String,
}

/// An issue handed over to an agent.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct HandedOver {
    /// The ID of the agent.
    pub agent: String,
    /// The readable ID of the issue.
    pub key: String,
}

/// Agents that took the same issue at the same moment, and which of them got it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Raced {
    /// The readable ID of the issue.
    pub key: String,
    /// The agents that asked to take it.
    pub askers: Vec<String>,
    /// The agents that were told they had it.
    pub winners: Vec<String>,
}

/// A person who lost access to agents while their agent worked, and what the agent still kept.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Lost {
    /// The ID of the agent.
    pub agent: String,
    /// The ID of the person.
    pub person: String,
    /// How many calls of the agent that came after were answered and kept a change.
    pub kept_after: u64,
}

/// A move of a bar that the server kept: the dates the issue had after it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Moved {
    /// The readable ID of the issue.
    pub key: String,
    /// The version the issue had after the move.
    pub version: i64,
    /// Its start date after the move (`2027-01-14`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// Its due date after the move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
}

/// A plan warning that somebody kept and accepted, and the dates of its issue then.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Accepted {
    /// The readable ID of the issue.
    pub key: String,
    /// Its start date when the warning was accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// Its due date when the warning was accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
}

/// An away time that a person entered while others read the plan.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct AwayEntered {
    /// The ID of the person who is away.
    pub person: String,
    /// The first day (`2027-01-14`).
    pub first: String,
    /// The last day.
    pub last: String,
    /// Whether the first answer of the plan after the away time was entered showed the days.
    pub shown_on_next_read: bool,
}

/// One issue that *Move it after* named, and the version it had before.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct NamedByMove {
    /// The readable ID of the issue.
    pub key: String,
    /// The version it had when the preview was read.
    pub version: i64,
}

/// A *Move it after* that was applied while somebody changed one of the issues it moves.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MovedAfter {
    /// The issues the move names, with the versions the preview read.
    pub named: Vec<NamedByMove>,
    /// The readable ID of the issue somebody changed meanwhile.
    pub changed: String,
    /// Whether the server kept the move.
    pub kept: bool,
}

/// The backup an administrator made through the route while the people worked (OPS-07): a restore
/// of it holds every change that was kept before it was asked for.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BackedUp {
    /// The name of the backup file.
    pub name: String,
    /// How many of the changes the book kept had been answered before the backup was asked for:
    /// the first ones of `kept`.
    pub kept_before: u64,
}

/// A person an administrator switched off, or switched off and removed, while the others worked
/// (PRIV-04).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Left {
    /// The ID of the person.
    pub person: String,
    /// Whether the person was removed after they were switched off.
    pub removed: bool,
    /// Whether the save the person's open page sent after it was refused.
    pub refused_at_next_save: bool,
}

/// A change of a view that came second (a card dropped, a day dragged, a date typed on the page, a
/// dashboard saved): the server refused it and told the person the version the record has now and
/// who made it, so the screen asks *Keep Ben's change* or *Use mine* (architecture §11, "Ten
/// people on the views").
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Told {
    /// The readable ID of the issue, or the ID of the dashboard.
    pub key: String,
    /// The version the change was sent on.
    pub sent_on: i64,
    /// The version the answer named: what *Use mine* sends again.
    pub newer: i64,
    /// The ID of the person the answer named as the one who changed it; none when it named nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The ID of the person whose kept change made the version `newer`, as the people know it.
    pub keeper: String,
}

/// A card as the board showed it to a person once everybody had moved theirs.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct OnBoard {
    /// The readable ID of the issue.
    pub key: String,
    /// The key of the status of the column the card was in.
    pub status: String,
}

/// A move of a card sent after the workflow of its issue was changed, and what became of it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MovedUnderWorkflow {
    /// The readable ID of the issue.
    pub key: String,
    /// The key of the status the card was dropped on.
    pub to: String,
    /// Whether the workflow as it was when the move was sent allows the change.
    pub allowed: bool,
    /// The code of the refusal, when the move was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// A change of a dashboard that the server kept, with what the dashboard held after it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DashboardKept {
    /// The ID of the dashboard.
    pub dashboard: String,
    /// The version it had after the change.
    pub version: i64,
    /// Its name after the change.
    pub name: String,
    /// The titles of its boxes after the change, in their order.
    pub boxes: Vec<String>,
}

/// A box that a tab of the maker added to a dashboard and that no later change took away.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BoxAdded {
    /// The ID of the dashboard.
    pub dashboard: String,
    /// The title of the box.
    pub title: String,
}

/// A change of an issue sent while somebody retired a release (ISS-08): a choice of *Planned for
/// release*, or a change of another field of an issue that names the release.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PlannedFor {
    /// The readable ID of the issue.
    pub key: String,
    /// The ID of the release the change chose; none for a change of another field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    /// Whether the change was sent after the retirement was answered.
    pub after_retired: bool,
    /// The version the issue had after the change, when the server kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<i64>,
    /// The code of the refusal, when it was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// A release that was retired while the people worked.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Retired {
    /// The ID of the release.
    pub release: String,
}

/// The e-mails of a person's e-mailed search around the moment its saved search stopped being
/// shared with them (QRY-07).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Mailed {
    /// The ID of the person.
    pub person: String,
    /// The ID of the saved search.
    pub search: String,
    /// Whether the person may still open the search after the share was stopped (its maker).
    pub keeps: bool,
    /// How many of its e-mails went in the round of sending the stop came in.
    pub while_stopped: u64,
    /// How many went in the rounds after it.
    pub after: u64,
}

/// Everything the people did that counts, in the order it happened to each of them.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Book {
    /// The issues of the run.
    pub issues: Vec<Work>,
    /// The changes the server kept.
    pub kept: Vec<Kept>,
    /// The readable ID of the issue of every comment that was written.
    pub comments: Vec<String>,
    /// The versions people read.
    pub seen: Vec<Seen>,
    /// Every text that was sent as a draft.
    pub drafted: Vec<Drafted>,
    /// What the people saw break a rule while they worked.
    pub broken: Vec<String>,
    /// The readable ID of the issue of every file that was added.
    #[serde(default)]
    pub files: Vec<String>,
    /// The IDs of the Guests of the run: what they are told is judged by what a Guest may see.
    #[serde(default)]
    pub guests: Vec<String>,
    /// The keys of the own fields the run hid from Guests.
    #[serde(default)]
    pub hidden_from_guests: Vec<String>,
    /// The searches people made.
    #[serde(default)]
    pub searched: Vec<Searched>,
    /// The readable ID of the issue of every time entry a stop of a timer saved (architecture
    /// §11, "Timers and working hours start and stop at the same time").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timed: Vec<String>,
    /// Every change of a work day that the server kept (architecture §11, "Timers and working
    /// hours start and stop at the same time"): each is a version of the day with its event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<Dayed>,
    /// The agents of the run (architecture §11, "Ten people with agents").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<Agented>,
    /// The issues handed over to agents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handed: Vec<HandedOver>,
    /// The issues agents took at the same moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub races: Vec<Raced>,
    /// The people who lost access while their agent worked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<Lost>,
    /// The readable ID of every issue whose change an undo of a run named as skipped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// The moves of bars that the server kept (architecture §11, "Ten people plan at once").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<Moved>,
    /// The plan warnings people accepted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<Accepted>,
    /// The away times people entered while others read the plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub away: Vec<AwayEntered>,
    /// The moves after something that were applied while somebody changed an issue they move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved_after: Vec<MovedAfter>,
    /// The backup made while the people worked (architecture §11, "The long run").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<BackedUp>,
    /// The people who were switched off or removed while the others worked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Left>,
    /// The changes of views that came second, and what they were told (architecture §11, "Ten
    /// people on the views").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<Told>,
    /// The cards of the board as a person read it at the end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board: Vec<OnBoard>,
    /// The moves of cards sent after their workflow changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub under_workflow: Vec<MovedUnderWorkflow>,
    /// The changes of dashboards that the server kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dashboards: Vec<DashboardKept>,
    /// The boxes the tabs added that nobody took away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boxes_added: Vec<BoxAdded>,
    /// The release retired while people planned issues for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired: Option<Retired>,
    /// The changes of issues sent while the release was retired.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planned_for: Vec<PlannedFor>,
    /// The e-mailed searches of a saved search whose share was stopped while they were sent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mailed: Vec<Mailed>,
    /// The saves and restores of pages the server kept (architecture §11, "Ten people on
    /// documents").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages_kept: Vec<PageKept>,
    /// The texts people typed into pages, and what became of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages_typed: Vec<PageTyped>,
    /// The pages whose folder went to the trash while somebody edited them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trashed_while_edited: Vec<String>,
    /// The files people locked at the same moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_locks: Vec<FileLockRace>,
    /// The new versions of files the server kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uploaded: Vec<FileUploaded>,
    /// The IDs of the folders and documents inside a folder restricted while people read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restricted: Vec<String>,
    /// The reads of the documents after the restriction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents_read: Vec<DocumentsRead>,
}

impl Book {
    /// The readable ID of the issue with this ID, or the ID itself.
    #[must_use]
    pub fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.issues
            .iter()
            .find(|work| work.id == id)
            .map_or(id, |work| work.key.as_str())
    }
}

/// The last draft each person sent for each issue, in the order the people sent them. What became
/// of it is what the database must still show, unless a later save went through.
#[must_use]
pub(crate) fn last_drafts(book: &Book) -> Vec<&Drafted> {
    let mut last: Vec<&Drafted> = Vec::new();
    for drafted in &book.drafted {
        match last
            .iter()
            .position(|each| each.holder == drafted.holder && each.key == drafted.key)
        {
            Some(at) => last[at] = drafted,
            None => last.push(drafted),
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of the book in the shape the driver writes (its types are generated from the ones
    /// above, `cargo xtask gen load-book`): read, and written back unchanged.
    #[test]
    fn test_concurrent_the_book_of_the_driver_is_read_and_written_back_unchanged() {
        let example = serde_json::json!({
            "issues": [{"id": "00000000-0000-4000-8000-000000000001", "key": "LOAD-1", "reporter": "00000000-0000-4000-8000-000000000004"}],
            "kept": [
                {"key": "LOAD-1", "version": 2},
                {"key": "LOAD-1", "version": 3, "text": "A text that was kept"},
                {"key": "LOAD-1", "version": 4, "title": "A title", "status": "in-progress"}
            ],
            "comments": ["LOAD-1"],
            "seen": [{"person": 1, "key": "LOAD-1", "version": 2}],
            "drafted": [
                {
                    "holder": "00000000-0000-4000-8000-000000000002",
                    "key": "LOAD-1",
                    "text": "A text that was refused",
                    "ending": "refused",
                    "found_as_draft": true
                },
                {
                    "holder": "00000000-0000-4000-8000-000000000003",
                    "key": "LOAD-1",
                    "text": "A text that was left behind",
                    "ending": "vanished"
                }
            ],
            "broken": [],
            "files": ["LOAD-1"],
            "guests": ["00000000-0000-4000-8000-000000000004"],
            "hidden_from_guests": ["00000000-0000-4000-8000-000000000005"],
            "searched": [
                {
                    "holder": "00000000-0000-4000-8000-000000000002",
                    "query": "",
                    "everything": true,
                    "reads_hidden": false,
                    "found": ["LOAD-1"],
                    "more": false,
                    "count": 1
                },
                {
                    "holder": "00000000-0000-4000-8000-000000000004",
                    "query": "internalNote is x",
                    "everything": false,
                    "reads_hidden": true,
                    "found": [],
                    "more": false,
                    "refused": "search.invalid"
                }
            ]
        });
        let book: Book = serde_json::from_value(example.clone()).unwrap();
        assert_eq!(book.kept.len(), 3);
        assert_eq!(book.searched.len(), 2);
        assert_eq!(book.drafted[1].ending, DraftEnd::Vanished);
        assert_eq!(serde_json::to_value(&book).unwrap(), example);
    }
}
