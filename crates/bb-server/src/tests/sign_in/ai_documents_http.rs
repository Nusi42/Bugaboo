//! The assistant over documents, over HTTP on SQLite and PostgreSQL (DOC-09, AI-03, AI-05): it
//! searches and reads documents with the person's rights through the tools, never a document of a
//! project kept from AI or of a restricted folder kept from AI, and its answer names the pages it
//! read. The fake provider records everything it was sent, so a test sees what left.

use axum::http::StatusCode;
use bb_app::ai::{AiAnswer, AiToolCall};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::assistant_undo_http::{AI, local_model_on};
use super::documents_http::documents;
use super::documents_restricted_http::restrict;
use super::files_http::run_jobs;
use super::http::{Browser, rig_and_app};
use super::issues_site::{PROJECTS, Site, ok, text_in};
use super::rig::Rig;

/// The words of the page the assistant may read.
const CHECKLIST: &str = "Tag the release and publish the notes.";
/// The words of a page in a project kept from AI.
const KEPT_TEXT: &str = "The release keys sit in the safe.";
/// The words of a page in a restricted folder kept from AI.
const RESTRICTED_TEXT: &str = "The release bonus is paid in March.";
/// The name of the restricted folder kept from AI.
const KEPT_FOLDER: &str = "Payroll";
/// The words of a page the question does not need.
const OTHER_TEXT: &str = "The summer party is at the lake.";

/// Makes a page with `text` in `folder` (none: the top) of `project`; its address.
async fn page(
    browser: &mut Browser,
    project: &str,
    folder: Option<&str>,
    (name, text): (&str, &str),
) -> Result<String, Failure> {
    let mut body = json!({"kind": "page", "name": name, "text": text});
    if let Some(folder) = folder {
        body["folder"] = json!(folder);
    }
    let made = browser
        .send("POST", &documents(project), Some(body))
        .await?;
    text_in(ok(&made)?, "id")
}

/// The documents of the scene: *Release checklist* and a page nobody asks about in ACME, a page in a
/// folder of ACME restricted to a group Ada is in and kept from AI, and a page in KEPT, a project
/// kept from AI. Ada sees all four herself. The address of *Release checklist*.
async fn scene(rig: &Rig, site: &Site<'_>, ada: &mut Browser) -> Result<String, Failure> {
    let set = ada.send("PUT", AI, Some(local_model_on())).await?;
    assert_eq!(set.status, StatusCode::OK, "{}", set.body);
    ok(&ada
        .send(
            "POST",
            PROJECTS,
            Some(json!({"short_name": "KEPT", "name": "Kept"})),
        )
        .await?)?;
    let checklist = page(ada, "ACME", None, ("Release checklist", CHECKLIST)).await?;
    page(ada, "ACME", None, ("Summer party", OTHER_TEXT)).await?;
    page(ada, "KEPT", None, ("Release keys", KEPT_TEXT)).await?;
    let folder = ok(&ada
        .send(
            "POST",
            &documents("ACME"),
            Some(json!({"kind": "folder", "name": KEPT_FOLDER})),
        )
        .await?)?
    .clone();
    let folder_id = text_in(&folder, "id")?;
    let group = site.org.group("People team").await?;
    site.org.add_to_group(group, site.org.admin.id).await?;
    let version = folder["version"].as_i64().ok_or("no version")?;
    ok(&restrict(ada, "ACME", &folder_id, version, &[group], true).await?)?;
    page(
        ada,
        "ACME",
        Some(&folder_id),
        ("Release bonus", RESTRICTED_TEXT),
    )
    .await?;
    ok(&ada
        .send(
            "PUT",
            "/api/v1/never-sent-to-ai/projects/KEPT",
            Some(json!({"marked": true, "version": 0})),
        )
        .await?)?;
    // The index of documents follows a new page in the next round of the jobs (ADR-0016).
    run_jobs(rig).await?;
    // Ada herself finds all three pages about releases.
    let found = ok(&ada
        .send("GET", "/api/v1/search/documents?q=release", None)
        .await?)?
    .clone();
    let names: Vec<&str> = found["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|hit| hit["name"].as_str())
        .collect();
    for name in ["Release checklist", "Release keys", "Release bonus"] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    Ok(checklist)
}

/// The model asks for one tool in each of its next answers, then answers with `text`.
fn will_call_in_turn(rig: &Rig, calls: &[(&str, Value)], text: &str) {
    for (at, (name, arguments)) in calls.iter().enumerate() {
        rig.ai.will_answer(AiAnswer {
            tool_calls: vec![AiToolCall {
                id: format!("call-{}", at + 1),
                name: (*name).to_owned(),
                arguments: arguments.clone(),
            }],
            ..AiAnswer::default()
        });
    }
    rig.ai.will_answer(AiAnswer {
        text: text.to_owned(),
        ..AiAnswer::default()
    });
}

/// Everything the fake provider was sent, as one text.
fn all_sent(rig: &Rig) -> String {
    format!("{:?}", rig.ai.calls())
}

#[tokio::test]
async fn doc_09_search_documents_answers_as_the_person_and_leaves_out_projects_kept_from_ai()
-> TestResult {
    each_database("doc_09_search_documents_http", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        scene(&rig, &site, &mut ada).await?;
        will_call_in_turn(
            &rig,
            &[("search_documents", json!({"words": "release"}))],
            "Found it.",
        );
        let asked = ada
            .send(
                "POST",
                "/api/v1/assistant/questions",
                Some(json!({"text": "Which pages talk about releases?"})),
            )
            .await?;
        assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
        let sent = all_sent(&rig);
        assert!(sent.contains("Release checklist"), "{sent}");
        for hidden in [
            "Release keys",
            "Release bonus",
            KEPT_TEXT,
            RESTRICTED_TEXT,
            KEPT_FOLDER,
        ] {
            assert!(!sent.contains(hidden), "{hidden} was sent");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_09_the_assistant_names_the_release_checklist_it_read_and_was_given_nothing_else()
-> TestResult {
    each_database("doc_09_names_what_it_read_http", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let checklist = scene(&rig, &site, &mut ada).await?;
        will_call_in_turn(
            &rig,
            &[
                (
                    "search_documents",
                    json!({"words": "release", "project": "ACME"}),
                ),
                (
                    "get_document",
                    json!({"project": "ACME", "document": checklist}),
                ),
            ],
            "Tag the release, then publish the notes.",
        );
        let asked = ada
            .send(
                "POST",
                "/api/v1/assistant/questions",
                Some(json!({"text": "How is a release made?"})),
            )
            .await?;
        let answer = ok(&asked)?;
        let read = answer["read"].as_array().cloned().unwrap_or_default();
        assert_eq!(read.len(), 1, "{answer}");
        assert_eq!(read[0]["name"], "Release checklist", "{answer}");
        let address = read[0]["address"].as_str().unwrap_or_default();
        assert!(
            address.ends_with(&format!("/p/ACME/docs/{checklist}")),
            "{address}"
        );
        let sent = all_sent(&rig);
        assert!(sent.contains(CHECKLIST), "the page was not read");
        for other in [KEPT_TEXT, RESTRICTED_TEXT, OTHER_TEXT, "Summer party"] {
            assert!(!sent.contains(other), "{other} was sent");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_09_a_file_waiting_for_its_check_and_a_page_in_the_trash_give_ai_no_text() -> TestResult
{
    use super::documents_http::upload;
    use super::files_http_check::check_on;
    use bb_testing::clamd::{Behaviour, FakeClamd};

    each_database("doc_09_waiting_and_trashed_http", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (_site, mut ada) = Site::start(&rig, &app).await?;
        let model = ada.send("PUT", AI, Some(local_model_on())).await?;
        assert_eq!(model.status, StatusCode::OK, "{}", model.body);
        // A file that waits for its check: its facts, and no text.
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        fake.behave(Behaviour::Hang);
        let file = upload(
            &mut ada,
            "ACME",
            ("folder", None),
            "wait.txt",
            b"pangolin",
            None,
        )
        .await?;
        let file = text_in(ok(&file)?, "id")?;
        run_jobs(&rig).await?;
        // A page with release words, in the trash.
        let old = page(
            &mut ada,
            "ACME",
            None,
            ("Old release plan", "release of the past"),
        )
        .await?;
        ok(&ada
            .send("DELETE", &format!("{}/{old}", documents("ACME")), None)
            .await?)?;
        run_jobs(&rig).await?;
        will_call_in_turn(
            &rig,
            &[
                ("get_document", json!({"project": "ACME", "document": file})),
                ("search_documents", json!({"words": "release past"})),
                ("get_document", json!({"project": "ACME", "document": old})),
            ],
            "Nothing to read.",
        );
        let asked = ada
            .send(
                "POST",
                "/api/v1/assistant/questions",
                Some(json!({"text": "What do these say?"})),
            )
            .await?;
        assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
        let sent = all_sent(&rig);
        assert!(sent.contains("text_read: false"), "{sent}");
        for hidden in ["pangolin", "Old release plan", "release of the past"] {
            assert!(!sent.contains(hidden), "{hidden} was sent");
        }
        Ok(())
    })
    .await
}
