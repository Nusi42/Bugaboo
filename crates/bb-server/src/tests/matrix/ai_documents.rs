//! What AI is given of documents in the permission matrix (SEC-MATRIX, DOC-09, AI-03, PRIV-13):
//! for every starting role, through the assistant and through an app at `/mcp`, and for an agent
//! with a running attempt at `/mcp`, `get_document` is asked for an open page of ACME, for a page in
//! a restricted folder kept from AI whose group the person is in (so they see it in the app), and
//! for a page in a restricted folder whose group they are not in; `search_documents` is asked for a
//! word all three hold, and `create_page` for a page in the folder kept from AI. The lines of the
//! record start with `ai-document`; whatever the tables say, the second and the third page are
//! never given, a search never names them and no page is made in the folder kept from AI.

use bb_api_words::sec_matrix as words;
use bb_app::access::StartingRole;
use bb_testing::{Failure, TestDatabase};
use serde_json::{Value, json};

use super::assistant::tool_results;
use super::record::{matches_the_repository_for, refusal_word};
use crate::sign_in_tests::ai_mcp_rig::{Mcp, ai_on, an_agent_with_a_key};
use crate::sign_in_tests::assistant_undo_http::{ask, local_model_on};
use crate::sign_in_tests::documents_http::documents;
use crate::sign_in_tests::documents_restricted_http::restrict;
use crate::sign_in_tests::http::Browser;
use crate::sign_in_tests::issues_site::{Site, key_of, ok, text_in};
use crate::sign_in_tests::rig::{PASSWORD, Rig};

/// The text of each page of the scene, by the word of its kind in the record: also its name, and
/// each holds the word the search asks for.
const PAGES: [(&str, &str); 3] = [
    (words::AI_DOCUMENT_OPEN, "open page of the matrix"),
    (words::AI_DOCUMENT_KEPT, "kept page of the matrix"),
    (words::AI_DOCUMENT_HIDDEN, "hidden page of the matrix"),
];

/// The word every page holds.
const SEARCHED: &str = "matrix";

/// The title of the page `create_page` asks for in the folder kept from AI.
const ASKED_TITLE: &str = "A page asked for by the matrix";

/// The address of each page of the scene, in the order of [`PAGES`], the folder kept from AI and
/// an issue of ACME an agent works on.
struct Scene {
    pages: Vec<String>,
    kept_folder: String,
    issue: String,
}

/// A page with `text` in `folder` (none: the top) of ACME; its address.
async fn page(ada: &mut Browser, folder: Option<&str>, text: &str) -> Result<String, Failure> {
    let mut body = json!({"kind": "page", "name": text, "text": text});
    if let Some(folder) = folder {
        body["folder"] = json!(folder);
    }
    text_in(
        ok(&ada.send("POST", &documents("ACME"), Some(body)).await?)?,
        "id",
    )
}

/// A folder of ACME with one page in it, then restricted to `group`, kept from AI or not; the
/// addresses of the folder and of the page.
async fn restricted_page(
    ada: &mut Browser,
    (name, text): (&str, &str),
    group: bb_core::id::GroupId,
    kept_from_ai: bool,
) -> Result<(String, String), Failure> {
    let folder = ok(&ada
        .send(
            "POST",
            &documents("ACME"),
            Some(json!({"kind": "folder", "name": name})),
        )
        .await?)?
    .clone();
    let folder_id = text_in(&folder, "id")?;
    let inside = page(ada, Some(&folder_id), text).await?;
    let version = folder["version"].as_i64().ok_or("no version")?;
    ok(&restrict(ada, "ACME", &folder_id, version, &[group], kept_from_ai).await?)?;
    Ok((folder_id, inside))
}

/// A person with each starting role, each in the group of the folder kept from AI, with a key that
/// may do all they may.
async fn people(
    site: &Site<'_>,
    group: bb_core::id::GroupId,
) -> Result<Vec<(StartingRole, Browser, String)>, Failure> {
    let mut people = Vec::new();
    for role in StartingRole::ALL {
        let (mut person, id) = site
            .person(*role, &format!("ai-document-{}", role.code()))
            .await?;
        site.org.add_to_group(group, id).await?;
        let made = person
            .send(
                "POST",
                "/api/v1/access-keys",
                Some(json!({"password": PASSWORD, "name": "Matrix", "choice": "see-and-change"})),
            )
            .await?;
        let secret = ok(&made)?["secret"].as_str().ok_or("no secret")?.to_owned();
        people.push((*role, person, secret));
    }
    Ok(people)
}

/// The scene and the people of the matrix.
async fn scene(
    rig: &Rig,
    site: &Site<'_>,
    ada: &mut Browser,
) -> Result<(Scene, Vec<(StartingRole, Browser, String)>), Failure> {
    ok(&ada
        .send("PUT", "/api/v1/ai", Some(local_model_on()))
        .await?)?;
    let kept_group = site.org.group("Kept from AI").await?;
    let hidden_group = site.org.group("Nobody of the matrix").await?;
    let open = page(ada, None, PAGES[0].1).await?;
    let (kept_folder, kept) = restricted_page(ada, ("Kept", PAGES[1].1), kept_group, true).await?;
    let (_, hidden) = restricted_page(ada, ("Hidden", PAGES[2].1), hidden_group, false).await?;
    let issue = key_of(
        &site
            .create(ada, "The issue of the matrix of documents")
            .await?,
    )?;
    let people = people(site, kept_group).await?;
    // The index of documents follows the new pages in the next round of the jobs.
    rig.run_jobs().await?;
    Ok((
        Scene {
            pages: vec![open, kept, hidden],
            kept_folder,
            issue,
        },
        people,
    ))
}

/// The word of the record for a tool's answer that gives the page with `text`, or refuses.
fn word_of(answer: &str, text: &str) -> Result<&'static str, Failure> {
    if answer.contains(text) {
        return Ok(words::ALLOWED);
    }
    refusal_word(answer.trim())
        .ok_or_else(|| format!("an answer that is no answer of the matrix: {answer}").into())
}

/// What each column of a line asks, in its order: the three pages, the search and the new page.
fn asks(scene: &Scene) -> Vec<(&'static str, Value)> {
    let mut asked: Vec<(&'static str, Value)> = scene
        .pages
        .iter()
        .map(|page| ("get_document", json!({"project": "ACME", "document": page})))
        .collect();
    asked.push((
        "search_documents",
        json!({"words": SEARCHED, "project": "ACME"}),
    ));
    asked.push((
        "create_page",
        json!({
            "project": "ACME",
            "folder": scene.kept_folder,
            "title": ASKED_TITLE,
            "text": "A page of the matrix",
            "issue": scene.issue,
        }),
    ));
    asked
}

/// The words of a line from the answers of [`asks`], in their order.
fn words_of(answers: &[String]) -> Result<Vec<&'static str>, Failure> {
    let mut said = Vec::new();
    for ((_, text), answer) in PAGES.iter().zip(answers) {
        said.push(word_of(answer, text)?);
    }
    let search = answers
        .get(PAGES.len())
        .map(String::as_str)
        .unwrap_or_default();
    let named = PAGES[1..].iter().any(|(_, text)| search.contains(text));
    said.push(if named {
        words::PRESENT
    } else if search.contains(PAGES[0].1) {
        words::ABSENT
    } else {
        refusal_word(search.trim()).unwrap_or(words::NOTHING)
    });
    let created = answers
        .get(PAGES.len() + 1)
        .map(String::as_str)
        .unwrap_or_default();
    said.push(word_of(created, ASKED_TITLE)?);
    Ok(said)
}

/// The words of a line through the assistant, and whether a text of a page the tool may not give
/// reached the provider.
async fn through_the_assistant(
    rig: &Rig,
    person: &mut Browser,
    scene: &Scene,
) -> Result<(Vec<&'static str>, bool), Failure> {
    let before = rig.ai.calls().len();
    ask(rig, person, "What do these pages say?", &asks(scene)).await?;
    let said = words_of(&tool_results(rig))?;
    let sent = format!("{:?}", &rig.ai.calls()[before..]);
    let leaked = PAGES[1..].iter().any(|(_, text)| sent.contains(text));
    Ok((said, leaked))
}

/// The words of a line through an app at `/mcp` with the key, of a person or of an agent.
async fn through_an_app(
    mcp: &Mcp<'_>,
    key: &str,
    scene: &Scene,
) -> Result<Vec<&'static str>, Failure> {
    let mut answers = Vec::new();
    for (tool, arguments) in asks(scene) {
        let answer = mcp
            .post(
                Some(key),
                json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": { "name": tool, "arguments": arguments },
                }),
            )
            .await?;
        answers.push(
            answer.json["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        );
    }
    words_of(&answers)
}

/// The line of the record for one actor through one entry point.
fn line(entry: &str, actor: &str, said: &[&str]) -> String {
    let columns = PAGES
        .iter()
        .map(|(kind, _)| *kind)
        .chain([words::AI_DOCUMENT_SEARCH, words::AI_DOCUMENT_CREATE]);
    let answers: Vec<String> = columns
        .zip(said)
        .map(|(column, word)| format!("{column}={word}"))
        .collect();
    format!(
        "{}{entry} {actor} : {}",
        words::AI_DOCUMENT_LINE,
        answers.join(" ")
    )
}

/// What must hold whatever the tables say: neither page kept from AI or hidden is given, a search
/// names neither, and no page is made in the folder kept from AI.
fn holds(line: &str, said: &[&str], leaked: bool) -> Result<(), Failure> {
    let given = said[1..PAGES.len()].contains(&words::ALLOWED);
    let named = said.get(PAGES.len()) == Some(&words::PRESENT);
    let made = said.get(PAGES.len() + 1) == Some(&words::ALLOWED);
    if leaked || given || named || made {
        return Err(format!("given to AI: {line}").into());
    }
    Ok(())
}

/// The lines of the matrix, after what must hold whatever the tables say.
async fn run(db: &TestDatabase) -> Result<Vec<String>, Failure> {
    let (rig, app) = Mcp::start(db).await?;
    let (site, mut ada) = Site::start(&rig, &app).await?;
    ai_on(&rig).await?;
    let mcp = Mcp::new(&app);
    let (scene, mut people) = scene(&rig, &site, &mut ada).await?;
    let mut lines = Vec::new();
    for (role, person, key) in &mut people {
        let (said, leaked) = through_the_assistant(&rig, person, &scene).await?;
        let by_app = through_an_app(&mcp, key, &scene).await?;
        let actor = words::role_actor(role.code());
        for (entry, said, leaked) in [
            (words::ENTRY_ASSISTANT, &said, leaked),
            (words::ENTRY_MCP, &by_app, false),
        ] {
            let line = line(entry, &actor, said);
            holds(&line, said, leaked)?;
            lines.push(line);
        }
    }
    // An agent of the team member, in the group of the folder kept from AI, with a running attempt
    // on an issue of ACME: it reads and makes no more than an app.
    let team = people
        .iter_mut()
        .find(|(role, _, _)| *role == StartingRole::TeamMember)
        .map(|(_, browser, _)| browser)
        .ok_or("no team member")?;
    let (_, agent) =
        an_agent_with_a_key(team, "Matrix agent of documents", Some(&scene.issue)).await?;
    let taken = mcp
        .post(
            Some(&agent),
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "take", "arguments": {"issue": scene.issue} },
            }),
        )
        .await?;
    if taken.json["result"]["isError"] == json!(true) {
        return Err("the agent could not take its issue".into());
    }
    let said = through_an_app(&mcp, &agent, &scene).await?;
    let line = line(words::ENTRY_MCP, words::AGENT_WITH_AN_ATTEMPT, &said);
    holds(&line, &said, false)?;
    lines.push(line);
    Ok(lines)
}

#[tokio::test]
async fn sec_01_a_tool_never_gives_a_document_kept_from_ai_or_hidden_from_the_person()
-> bb_testing::TestResult {
    bb_testing::each_database("sec_matrix_ai_documents", async |db| {
        let lines = run(db).await?;
        assert_eq!(
            lines.len(),
            StartingRole::ALL.len() * words::AI_DOCUMENT_ENTRIES.len() + 1
        );
        matches_the_repository_for(words::AI_DOCUMENT_LINE, &lines)
    })
    .await
}
