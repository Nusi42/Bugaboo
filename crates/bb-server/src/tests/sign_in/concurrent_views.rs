//! Ten people on the views at once, through the real wiring, on both databases (TEST-CONCURRENT,
//! architecture §11 "Ten people on the views", PLAN-06, PLAN-09, CFG-03, ISS-08, QRY-07).
//!
//! Ten people drag cards across one board, two of them the same card to two columns; cards are
//! moved while the workflow of their project changes; a day is dragged on the calendar while
//! somebody types the same due date on the issue page; two tabs of the maker change one
//! dashboard; a release is retired while issues are planned for it; and a saved search stops being
//! shared while its e-mailed searches are sent. The people write the book of what they did; what
//! must hold afterwards is not defined here but in `bb-load-check` (`views.rs`), as for the other
//! runs of ten people.

use std::sync::{Arc, Mutex};

use bb_app::access::StartingRole;
use bb_load_check::{
    Afterwards, Book, BoxAdded, DashboardKept, Kept, Mailed, Moved, MovedUnderWorkflow, OnBoard,
    PlannedFor, Retired, Told, check,
};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::calendar_http::{calendar, march};
use super::concurrent_plan::{Shared, book, register};
use super::dashboards_http::{DASHBOARDS, create, results};
use super::http::{ADA_EMAIL, Browser, rig_and_app};
use super::issues_site::{ISSUES, PROJECTS, Site, id_of, key_of, ok, text_in};
use super::plan_site::issue;
use super::rig::Rig;
use super::search_mail_http::{EVERY_DAY, SEARCHES, mails_to, pass_hours, save, set, start};
use super::views_site::{
    acme_board, board, card, cards, column_keys, keys_in, move_to, own_workflow,
    publish_own_workflow,
};

/// Ten people, as in every run of ten people.
const PEOPLE: usize = 10;
/// The cards the ten move on the board, two people to a card.
const CARDS: usize = PEOPLE / 2;
/// The hours of e-mails before the share is stopped, while it is stopped, and after.
const DAY: i64 = 24;

/// A person of the run: their browser and their ID.
struct Person {
    browser: Browser,
    id: String,
}

/// The book of the run, and who kept which version of what, so a change that came second can be
/// judged by the person it was told of.
#[derive(Clone, Default)]
struct Run {
    book: Shared,
    keepers: Arc<Mutex<Vec<(String, i64, String)>>>,
}

impl Run {
    /// Writes down that `person` kept `kept`.
    fn kept(&self, person: &str, kept: Kept) -> Result<(), Failure> {
        self.keepers
            .lock()
            .map_err(|_| "the keepers are poisoned")?
            .push((kept.key.clone(), kept.version, person.to_owned()));
        book(&self.book)?.kept.push(kept);
        Ok(())
    }

    /// Writes down that a change of `key` sent on `sent_on` came second, with what it was told.
    fn told(&self, key: &str, sent_on: i64, conflict: &Value) -> Result<i64, Failure> {
        let newer = conflict["version"].as_i64().ok_or("no newer version")?;
        book(&self.book)?.told.push(Told {
            key: key.to_owned(),
            sent_on,
            newer,
            by: conflict["changed_by"]["id"].as_str().map(str::to_owned),
            keeper: String::new(),
        });
        Ok(newer)
    }

    /// Writes down that `person` kept the version `version` of the dashboard `id`.
    fn dashboard_kept(&self, person: &str, id: &str, answer: &Value) -> Result<(), Failure> {
        let version = answer["version"].as_i64().ok_or("no version")?;
        self.keepers
            .lock()
            .map_err(|_| "the keepers are poisoned")?
            .push((id.to_owned(), version, person.to_owned()));
        book(&self.book)?.dashboards.push(DashboardKept {
            dashboard: id.to_owned(),
            version,
            name: answer["name"].as_str().unwrap_or_default().to_owned(),
            boxes: titles(answer),
        });
        Ok(())
    }

    /// The book, with the person who kept each version a change that came second was told of.
    fn finish(self) -> Result<Book, Failure> {
        let keepers = self
            .keepers
            .lock()
            .map_err(|_| "the keepers are poisoned")?
            .clone();
        let mut book = std::mem::take(&mut *book(&self.book)?);
        for told in &mut book.told {
            told.keeper = keepers
                .iter()
                .find(|(key, version, _)| *key == told.key && *version == told.newer)
                .map(|(_, _, person)| person.clone())
                .unwrap_or_default();
        }
        Ok(book)
    }
}

/// What the server answered to a change: the version it kept, or the code of its refusal.
enum Answer {
    Kept(i64),
    Refused(String),
}

/// Changes an issue with `members` on the version the person read; a change that came second is
/// written down with what it was told and sent again on the newer version (*Use mine*). What was
/// kept goes into the book.
async fn until_kept(
    person: &mut Person,
    run: &Run,
    key: &str,
    members: &Value,
    read: i64,
) -> Result<Answer, Failure> {
    let mut version = read;
    loop {
        let mut body = json!({"version": version});
        if let (Some(body), Some(members)) = (body.as_object_mut(), members.as_object()) {
            body.extend(members.clone());
        }
        let reply = person
            .browser
            .send("PATCH", &format!("{ISSUES}/{key}"), Some(body))
            .await?;
        if reply.status.is_success() {
            let kept = reply.body["version"].as_i64().ok_or("no version")?;
            let text = |member: &str| members[member].as_str().map(str::to_owned);
            run.kept(
                &person.id,
                Kept {
                    key: key.to_owned(),
                    version: kept,
                    title: text("title"),
                    status: text("status"),
                    ..Kept::default()
                },
            )?;
            if members.get("due_date").is_some() {
                book(&run.book)?.moved.push(Moved {
                    key: key.to_owned(),
                    version: kept,
                    start: None,
                    due: text("due_date"),
                });
            }
            return Ok(Answer::Kept(kept));
        }
        if reply.code() != "edit.version-changed" {
            return Ok(Answer::Refused(reply.code().to_owned()));
        }
        version = run.told(key, version, &reply.body["conflict"])?;
    }
}

/// Ten Team members of ACME, signed in.
async fn people(site: &Site<'_>, prefix: &str) -> Result<Vec<Person>, Failure> {
    let mut people = Vec::new();
    for number in 0..PEOPLE {
        let (browser, id) = site
            .person_in_acme(StartingRole::TeamMember, &format!("{prefix}{number}"))
            .await?;
        people.push(Person {
            browser,
            id: id.to_string(),
        });
    }
    Ok(people)
}

/// Issues of ACME with these members, put in the book: their readable IDs.
async fn issues(
    site: &Site<'_>,
    ada: &mut Browser,
    run: &Run,
    (title, count): (&str, usize),
    members: impl Fn(usize) -> Value,
) -> Result<Vec<String>, Failure> {
    let mut keys = Vec::new();
    for number in 0..count {
        let mut body = site.new_issue(&format!("{title} {number}"));
        if let (Some(body), Value::Object(more)) = (body.as_object_mut(), members(number)) {
            body.extend(more);
        }
        let key = key_of(
            &ada.send(
                "POST",
                &format!("{PROJECTS}/{}/issues", site.acme),
                Some(body),
            )
            .await?,
        )?;
        register(ada, &run.book, &key).await?;
        keys.push(key);
    }
    Ok(keys)
}

/// Drops the card of `key` on the column `column` of the board the person read: the status change
/// the board offers there, on the version of the card.
async fn drop_card(
    person: &mut Person,
    run: &Run,
    read: &Value,
    (key, column): (&str, &str),
) -> Result<Answer, Failure> {
    let to = move_to(read, key, column)?["to"].clone();
    let version = card(read, key)?["issue"]["version"]
        .as_i64()
        .ok_or("a card without version")?;
    until_kept(person, run, key, &json!({"status": to}), version).await
}

/// The book of the run judged against the database: nothing may be found.
async fn judged(rig: &Rig, run: Run) -> Result<Book, Failure> {
    let book = run.finish()?;
    let afterwards = Afterwards {
        now: rig.clock_now().as_second(),
        lease_seconds: bb_core::edit::LEASE_SECONDS,
        purged: false,
    };
    let found = check(&rig.database, &book, &afterwards).await?;
    assert!(found.is_empty(), "{found:#?}");
    Ok(book)
}

/// The titles of the boxes of a dashboard's answer, in order.
fn titles(answer: &Value) -> Vec<String> {
    answer["boxes"]
        .as_array()
        .map(|boxes| {
            boxes
                .iter()
                .filter_map(|each| each["title"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn plan_06_ten_people_drag_cards_and_no_status_is_lost() -> TestResult {
    each_database("plan_06_ten_people_drag", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let run = Run::default();
        let keys = issues(&site, &mut ada, &run, ("Card", CARDS + 1), |_| json!({})).await?;
        let mut people = people(&site, "dragger").await?;
        // Two people drop the same card on two columns at the same moment: one is told of the
        // other, and *Use mine* moves it again on the newer version.
        let (first, rest) = people.split_at_mut(1);
        let (one, two) = (&mut first[0], &mut rest[0]);
        let seen_one = board(&mut one.browser, acme_board(&site, &json!({}))).await?;
        let seen_two = board(&mut two.browser, acme_board(&site, &json!({}))).await?;
        let (left, right) = tokio::join!(
            drop_card(one, &run, &seen_one, (&keys[0], "Done")),
            drop_card(two, &run, &seen_two, (&keys[0], "In progress")),
        );
        for answer in [left?, right?] {
            assert!(matches!(answer, Answer::Kept(_)), "both drops land");
        }
        assert_eq!(book(&run.book)?.told.len(), 1, "one of the two was told");
        // Then all ten drop cards at the same moments, two people to a card. Everybody reads the
        // board first, so the two of a card both drop from the version they saw before either
        // drop landed, however the drops are scheduled: one of each two is told of the other.
        let mut seen_by = Vec::with_capacity(people.len());
        for person in &mut people {
            seen_by.push(board(&mut person.browser, acme_board(&site, &json!({}))).await?);
        }
        let mut dropping = JoinSet::new();
        for (number, (mut person, seen)) in people.into_iter().zip(seen_by).enumerate() {
            let key = keys[1 + number % CARDS].clone();
            let column = if number < CARDS {
                "Done"
            } else {
                "In progress"
            };
            let run = run.clone();
            dropping.spawn(async move {
                match drop_card(&mut person, &run, &seen, (&key, column)).await? {
                    Answer::Kept(_) => Ok::<(), Failure>(()),
                    Answer::Refused(code) => Err(format!("{key}: refused with {code}").into()),
                }
            });
        }
        while let Some(done) = dropping.join_next().await {
            done??;
        }
        // The board everybody reads now shows each card once, in its column.
        let after = board(&mut ada, acme_board(&site, &json!({}))).await?;
        for column in column_keys(&after) {
            for key in keys_in(&after, &column)? {
                assert_eq!(
                    card(&after, &key)?["issue"]["status"]["name"],
                    column.as_str()
                );
            }
        }
        book(&run.book)?.board = cards(&after)
            .into_iter()
            .map(|each| OnBoard {
                key: each["issue"]["readable_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                status: each["issue"]["status"]["key"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            })
            .collect();
        let book = judged(&rig, run).await?;
        let moves = book
            .kept
            .iter()
            .filter(|each| each.status.is_some())
            .count();
        assert_eq!(moves, PEOPLE + 2, "every drop landed once");
        assert!(book.told.len() > 1, "{} drops came second", book.told.len());
        Ok(())
    })
    .await
}

/// The statuses of the workflow of ACME's own in the run of the workflow.
fn three_statuses() -> Value {
    json!([
        {"key": "open", "name": "Open", "status_group": "not-started"},
        {"key": "in-progress", "name": "In progress", "status_group": "in-progress"},
        {"key": "done", "name": "Done", "status_group": "done"},
    ])
}

/// The status changes of that workflow, with *Finish* from *Open* straight to *Done* or not.
fn changes(straight_to_done: bool) -> Value {
    let mut changes = vec![
        json!({"from": "open", "to": "in-progress", "button": "Start"}),
        json!({"from": "in-progress", "to": "done", "button": "Finish"}),
        json!({"from": "done", "to": "open", "button": "Reopen"}),
    ];
    if straight_to_done {
        changes.push(json!({"from": "open", "to": "done", "button": "Finish now"}));
    }
    Value::Array(changes)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn plan_06_a_move_while_the_workflow_changes_is_judged_by_the_newer_workflow() -> TestResult {
    each_database("plan_06_moves_and_workflow", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        own_workflow(&mut ada, &site.acme, (three_statuses(), changes(true))).await?;
        let run = Run::default();
        let keys = issues(&site, &mut ada, &run, ("Card", 8), |_| json!({})).await?;
        let mut people = people(&site, "mover").await?;
        // Everybody reads the board while *Open* may go straight to *Done*.
        let mut seen = Vec::new();
        for person in &mut people {
            seen.push(board(&mut person.browser, acme_board(&site, &json!({}))).await?);
        }
        let under = |key: &str, to: &str, allowed, answer: Answer| MovedUnderWorkflow {
            key: key.to_owned(),
            to: to.to_owned(),
            allowed,
            refused: match answer {
                Answer::Kept(_) => None,
                Answer::Refused(code) => Some(code),
            },
        };
        // Two cards go to *Done* before the change.
        for at in 0..2 {
            let answer = drop_card(&mut people[at], &run, &seen[at], (&keys[at], "Done")).await?;
            let moved = under(&keys[at], "done", true, answer);
            book(&run.book)?.under_workflow.push(moved);
        }
        // The administrator takes *Finish now* away while two more cards are dropped on *Done*:
        // either way may come first, so these two are judged only by the rule of the statuses.
        let (racing, rest) = people.split_at_mut(4);
        let (third, fourth) = racing.split_at_mut(3);
        let (published, one, two) = tokio::join!(
            publish_own_workflow(&mut ada, &site.acme, (three_statuses(), changes(false))),
            drop_card(&mut third[2], &run, &seen[2], (&keys[2], "Done")),
            drop_card(&mut fourth[0], &run, &seen[3], (&keys[3], "Done")),
        );
        published?;
        for answer in [one?, two?] {
            if let Answer::Refused(code) = answer {
                assert_eq!(code, "workflow.no-such-change");
            }
        }
        // After it, a drop from a board read before is judged by the newer workflow: *Done* is
        // refused, *In progress* is kept.
        for (at, person) in rest.iter_mut().enumerate().take(4) {
            let (key, column, to, allowed) = if at < 3 {
                (&keys[4 + at], "Done", "done", false)
            } else {
                (&keys[4 + at], "In progress", "in-progress", true)
            };
            let answer = drop_card(person, &run, &seen[4 + at], (key, column)).await?;
            book(&run.book)?
                .under_workflow
                .push(under(key, to, allowed, answer));
        }
        // The board read now fades *Done* for a card in *Open*, with the reason of the workflow.
        let now = board(&mut ada, acme_board(&site, &json!({}))).await?;
        assert_eq!(
            move_to(&now, &keys[4], "Done")?["refused"],
            "no-such-change"
        );
        let book = judged(&rig, run).await?;
        assert_eq!(book.under_workflow.len(), 6);
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn plan_09_a_calendar_drag_and_a_page_edit_of_one_due_date_ask_keep_or_use_mine() -> TestResult
{
    each_database("plan_09_drag_and_page", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let run = Run::default();
        let keys = issues(
            &site,
            &mut ada,
            &run,
            ("Dated", CARDS),
            |number| json!({"due_date": format!("2027-03-0{}", number + 1)}),
        )
        .await?;
        let mut people = people(&site, "planner").await?;
        // Half the people read the calendar, the other half the issue page, before anybody moves.
        let shown = calendar(&mut ada, march(&site, None)).await?;
        let on_calendar = |key: &str| {
            shown["entries"]
                .as_array()
                .and_then(|all| all.iter().find(|each| each["issue"]["readable_id"] == key))
                .and_then(|entry| entry["issue"]["version"].as_i64())
        };
        let mut reads = Vec::new();
        for (number, person) in people.iter_mut().enumerate() {
            let key = &keys[number % CARDS];
            let read = if number < CARDS {
                on_calendar(key).ok_or("an issue that is not on the calendar")?
            } else {
                issue(&mut person.browser, key).await?["version"]
                    .as_i64()
                    .ok_or("no version")?
            };
            reads.push(read);
        }
        // Then they drag the day and type the date at the same moments.
        let mut changing = JoinSet::new();
        for (number, mut person) in people.into_iter().enumerate() {
            let key = keys[number % CARDS].clone();
            let day = format!("2027-03-{}", 10 + number);
            let read = reads[number];
            let run = run.clone();
            changing.spawn(async move {
                let answer =
                    until_kept(&mut person, &run, &key, &json!({"due_date": day}), read).await?;
                match answer {
                    Answer::Kept(_) => Ok::<(), Failure>(()),
                    Answer::Refused(code) => Err(format!("{key}: refused with {code}").into()),
                }
            });
        }
        while let Some(done) = changing.join_next().await {
            done??;
        }
        let book = judged(&rig, run).await?;
        // One of each two was told whose change came first, and kept theirs with *Use mine*.
        assert_eq!(book.told.len(), CARDS, "{:#?}", book.told);
        assert_eq!(book.moved.len(), PEOPLE);
        Ok(())
    })
    .await
}

/// A dashboard as the maker reads it: its version, and its boxes as a change sends them again.
async fn dashboard_read(tab: &mut Browser, path: &str) -> Result<(i64, Vec<Value>), Failure> {
    let read = tab.send("GET", path, None).await?;
    let read = ok(&read)?;
    let boxes = read["boxes"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|each| {
                    let mut body = each.clone();
                    if let Some(members) = body.as_object_mut() {
                        members.retain(|_, value| !value.is_null());
                    }
                    body
                })
                .collect()
        })
        .unwrap_or_default();
    Ok((read["version"].as_i64().ok_or("no version")?, boxes))
}

/// The row below every box: where a box is added, so it never stands on another one.
fn bottom(boxes: &[Value]) -> i64 {
    boxes
        .iter()
        .map(|each| each["row"].as_i64().unwrap_or(0) + each["height"].as_i64().unwrap_or(0))
        .max()
        .unwrap_or(0)
}

/// A tab of the maker adds a box below what it read; told that the other tab came first, it reads
/// the dashboard again and adds the box to that, as the screen asks it to.
async fn add_box(
    tab: &mut Browser,
    run: &Run,
    (id, maker): (&str, &str),
    read: (i64, Vec<Value>),
    title: &str,
) -> Result<(), Failure> {
    let path = format!("{DASHBOARDS}/{id}");
    let (mut version, mut boxes) = read;
    loop {
        let row = u32::try_from(bottom(&boxes))?;
        boxes.push(results(title, "", (0, row, 3, 2)));
        let reply = tab
            .send(
                "PATCH",
                &path,
                Some(json!({"version": version, "boxes": boxes})),
            )
            .await?;
        if reply.status.is_success() {
            run.dashboard_kept(maker, id, &reply.body)?;
            book(&run.book)?.boxes_added.push(BoxAdded {
                dashboard: id.to_owned(),
                title: title.to_owned(),
            });
            return Ok(());
        }
        assert_eq!(reply.code(), "edit.version-changed", "{}", reply.body);
        run.told(id, version, &reply.body["conflict"])?;
        (version, boxes) = dashboard_read(tab, &path).await?;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cfg_03_two_tabs_changing_one_dashboard_lose_nothing() -> TestResult {
    each_database("cfg_03_two_tabs", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut one) = Site::start(&rig, &app).await?;
        let maker = site.org.admin.id.to_string();
        let mut two = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let made = create(
            &mut one,
            "Website this week",
            vec![results("Open bugs", "", (0, 0, 3, 2))],
        )
        .await?;
        let id = id_of(&made)?;
        let path = format!("{DASHBOARDS}/{id}");
        let run = Run::default();
        // Both tabs read the dashboard and add a box at the same moment, five times over.
        for round in 0..CARDS {
            let first = dashboard_read(&mut one, &path).await?;
            let second = dashboard_read(&mut two, &path).await?;
            let titles = (format!("First tab {round}"), format!("Second tab {round}"));
            let (left, right) = tokio::join!(
                add_box(&mut one, &run, (&id, &maker), first, &titles.0),
                add_box(&mut two, &run, (&id, &maker), second, &titles.1),
            );
            left?;
            right?;
        }
        let book = judged(&rig, run).await?;
        assert_eq!(book.told.len(), CARDS, "one tab was told each time");
        assert_eq!(
            titles(ok(&one.send("GET", &path, None).await?)?).len(),
            1 + 2 * CARDS
        );
        Ok(())
    })
    .await
}

/// Chooses (or keeps) the release of an issue as `person`, or changes its title when `release` is
/// none, and writes down what came of it.
async fn plan_or_retitle(
    person: &mut Person,
    run: &Run,
    (key, release): (&str, Option<&str>),
    after_retired: bool,
) -> Result<(), Failure> {
    let when = if after_retired { "after" } else { "while" };
    let members = release.map_or_else(
        || json!({"title": format!("Changed by {} {when} the release was retired", person.id)}),
        |release| json!({"planned_for_release": release}),
    );
    let read = issue(&mut person.browser, key).await?["version"]
        .as_i64()
        .ok_or("no version")?;
    let answer = until_kept(person, run, key, &members, read).await?;
    let (version, refused) = match answer {
        Answer::Kept(version) => (Some(version), None),
        Answer::Refused(code) => (None, Some(code)),
    };
    book(&run.book)?.planned_for.push(PlannedFor {
        key: key.to_owned(),
        release: release.map(str::to_owned),
        after_retired,
        version,
        refused,
    });
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn iss_08_a_retired_release_stays_on_its_issues_under_load() -> TestResult {
    each_database("iss_08_retired_under_load", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let made = ada
            .send(
                "POST",
                &format!("{PROJECTS}/{}/releases", site.acme),
                Some(json!({"name": "2.5", "release_date": "2027-03-31"})),
            )
            .await?;
        let release = text_in(ok(&made)?, "id")?;
        let release_version = made.body["version"].clone();
        let run = Run::default();
        let planned = issues(&site, &mut ada, &run, ("Planned", CARDS), |_| json!({})).await?;
        let free = issues(&site, &mut ada, &run, ("Free", CARDS), |_| json!({})).await?;
        let late = issues(&site, &mut ada, &run, ("Late", 3), |_| json!({})).await?;
        let mut people = people(&site, "releaser").await?;
        for (at, key) in planned.iter().enumerate() {
            plan_or_retitle(&mut people[at], &run, (key, Some(&release)), false).await?;
        }
        // The release is retired while five people plan free issues for it and five change the
        // titles of issues planned for it: these are judged by what was kept, either way.
        let retire_path = format!("{PROJECTS}/{}/releases/{release}", site.acme);
        let retiring = ada.send(
            "PATCH",
            &retire_path,
            Some(json!({"version": release_version, "state": "retired"})),
        );
        let mut working = JoinSet::new();
        for (number, mut person) in people.into_iter().enumerate() {
            let run = run.clone();
            let (key, chosen) = if number < CARDS {
                (free[number].clone(), Some(release.clone()))
            } else {
                (planned[number - CARDS].clone(), None)
            };
            working.spawn(async move {
                plan_or_retitle(&mut person, &run, (&key, chosen.as_deref()), false).await?;
                Ok::<Person, Failure>(person)
            });
        }
        let retired = retiring.await?;
        assert_eq!(ok(&retired)?["state"], "retired");
        let mut people = Vec::new();
        while let Some(done) = working.join_next().await {
            people.push(done??);
        }
        book(&run.book)?.retired = Some(Retired {
            release: release.clone(),
        });
        // After it, a new choice of the release is refused, and the titles of issues that name it
        // still change.
        for (at, key) in late.iter().enumerate() {
            plan_or_retitle(&mut people[at], &run, (key, Some(&release)), true).await?;
        }
        for (at, key) in planned.iter().enumerate() {
            plan_or_retitle(&mut people[CARDS + at], &run, (key, None), true).await?;
        }
        let book = judged(&rig, run).await?;
        assert_eq!(book.planned_for.len(), 4 * CARDS + 3);
        let page = issue(&mut ada, &planned[0]).await?;
        assert_eq!(
            page["planned_for_release"]["id"],
            release.as_str(),
            "{page}"
        );
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn qry_07_an_unshared_search_pauses_its_schedules_while_they_send() -> TestResult {
    each_database("qry_07_unshared_while_sent", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        rig.set_organization_setting("security.session-idle-minutes", 1440)
            .await?;
        rig.set_organization_setting("security.session-absolute-hours", 720)
            .await?;
        start(&rig).await?;
        key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let search = save(&mut ada, "Website", "").await?;
        ok(&ada
            .send(
                "POST",
                &format!("{SEARCHES}/{search}/shares"),
                Some(json!({"kind": "project", "id": site.acme})),
            )
            .await?)?;
        ok(&set(&mut ada, &search, EVERY_DAY, false).await?)?;
        let mut people = people(&site, "reader").await?;
        for person in &mut people {
            ok(&set(&mut person.browser, &search, EVERY_DAY, false).await?)?;
        }
        let mut who: Vec<(String, String, bool)> = people
            .iter()
            .enumerate()
            .map(|(number, person)| {
                (
                    person.id.clone(),
                    format!("reader{number}@example.test"),
                    false,
                )
            })
            .collect();
        who.push((site.org.admin.id.to_string(), ADA_EMAIL.to_owned(), true));
        let count = |rig: &Rig| -> Vec<usize> {
            who.iter()
                .map(|(_, address, _)| mails_to(rig, address).len())
                .collect()
        };
        pass_hours(&rig, DAY).await?;
        let before = count(&rig);
        assert!(before.iter().all(|sent| *sent == 1), "{before:?}");
        // Ada stops sharing the search while the e-mails of the next day go out; the day that
        // passed ended her session.
        ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let stop = format!("{SEARCHES}/{search}/shares/project/{}", site.acme);
        let (sent, stopped) = tokio::join!(pass_hours(&rig, DAY), ada.send("DELETE", &stop, None));
        sent?;
        ok(&stopped?)?;
        let during = count(&rig);
        pass_hours(&rig, 2 * DAY).await?;
        let after = count(&rig);
        let run = Run::default();
        book(&run.book)?.mailed = who
            .iter()
            .enumerate()
            .map(|(at, (person, _, keeps))| Mailed {
                person: person.clone(),
                search: search.clone(),
                keeps: *keeps,
                while_stopped: u64::try_from(during[at] - before[at]).unwrap_or(u64::MAX),
                after: u64::try_from(after[at] - during[at]).unwrap_or(u64::MAX),
            })
            .collect();
        let book = judged(&rig, run).await?;
        // The maker still gets hers.
        let ada_mails = book.mailed.last().ok_or("no maker")?;
        assert_eq!(ada_mails.after, 2, "{ada_mails:?}");
        Ok(())
    })
    .await
}
