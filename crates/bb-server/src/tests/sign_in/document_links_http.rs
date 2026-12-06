//! The links between documents and issues over HTTP on SQLite and PostgreSQL (DOC-04, ADR-0051,
//! decision 8): *Mentioned in* worked out from the newest version of a page, links by hand that
//! need the right to change one end and sight of both, an issue's *Documents* and a page's
//! *Related issues* that list only what the reader sees and count nothing, the trash that hides the
//! links, the chips of a page resolved for each reader, and the statements of a page with forty
//! chips and of an issue with forty documents (PERF-N1).

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::documents_http::{ADA_EDITOR, created, documents, get, lock, save, token_of};
use super::documents_restricted_http::restrict;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{PROJECTS, Site, key_in, key_of, ok, text_in};
use super::perf_queries::{Counter, assert_same_statements};

/// Makes a page called `name` with `text` in the project; its answer.
pub(super) async fn page_with(
    browser: &mut Browser,
    project: &str,
    name: &str,
    text: &str,
) -> Result<Value, Failure> {
    let made = browser
        .send(
            "POST",
            &documents(project),
            Some(json!({"kind": "page", "name": name, "text": text})),
        )
        .await?;
    Ok(ok(&made)?.clone())
}

/// The *Documents* of an issue as `browser` sees them: the answer.
pub(super) async fn documents_of(browser: &mut Browser, issue: &str) -> Result<Reply, Failure> {
    browser
        .send("GET", &format!("/api/v1/issues/{issue}/documents"), None)
        .await
}

/// The addresses of the *Documents* of an issue as `browser` sees them, with how each is linked.
pub(super) async fn linked_documents(
    browser: &mut Browser,
    issue: &str,
) -> Result<Vec<(String, Value)>, Failure> {
    let answer = documents_of(browser, issue).await?;
    Ok(ok(&answer)?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| Some((item["id"].as_str()?.to_owned(), item["kinds"].clone())))
        .collect())
}

/// The readable IDs of the *Related issues* of a document as `browser` sees them.
async fn related(browser: &mut Browser, project: &str, page: &str) -> Result<Vec<String>, Failure> {
    let answer = browser
        .send(
            "GET",
            &format!("{}/{page}/issues", documents(project)),
            None,
        )
        .await?;
    Ok(ok(&answer)?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["issue"]["readable_id"].as_str().map(str::to_owned))
        .collect())
}

/// Links (`PUT`) or unlinks (`DELETE`) a document and an issue by hand; the answer.
async fn link(
    browser: &mut Browser,
    method: &str,
    project: &str,
    page: &str,
    issue: &str,
) -> Result<Reply, Failure> {
    browser
        .send(
            method,
            &format!("{}/{page}/issues/{issue}", documents(project)),
            None,
        )
        .await
}

/// Saves a new text of a page as Ada, under its edit lock.
pub(super) async fn save_as_ada(
    ada: &mut Browser,
    project: &str,
    page: &Value,
    text: &str,
) -> Result<Value, Failure> {
    let (id, record) = (text_in(page, "id")?, text_in(page, "record_id")?);
    let now = ok(&get(ada, project, &id).await?)?.clone();
    let version = now["version"].as_i64().ok_or("no version")?;
    let token = token_of(&lock(ada, &record, ADA_EDITOR).await?)?;
    Ok(ok(&save(ada, project, &id, (version, &token), text, None).await?)?.clone())
}

/// A second project with an issue in it, made by Ada: the project's ID and the issue's key.
async fn another_project_with_an_issue(
    site: &Site<'_>,
    ada: &mut Browser,
) -> Result<(String, String), Failure> {
    let made = ada
        .send(
            "POST",
            PROJECTS,
            Some(json!({"short_name": "OTHER", "name": "Other"})),
        )
        .await?;
    let other = text_in(ok(&made)?, "id")?;
    let issue = ada
        .send(
            "POST",
            &format!("{PROJECTS}/{other}/issues"),
            Some(site.new_issue("Elsewhere")),
        )
        .await?;
    Ok((other, key_of(&issue)?))
}

#[tokio::test]
async fn doc_04_a_page_that_names_an_issue_is_linked_to_it_and_unlinked_when_it_stops() -> TestResult
{
    each_database("doc_04_mentioned_in", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let issue = key_of(&site.create(&mut ada, "Login fails").await?)?;
        let page = page_with(&mut ada, &acme, "Notes", &format!("Fix {issue} first.")).await?;
        let id = text_in(&page, "id")?;
        assert_eq!(
            linked_documents(&mut ada, &issue).await?,
            vec![(id.clone(), json!(["mentioned-in"]))]
        );
        assert_eq!(related(&mut ada, &acme, &id).await?, vec![issue.clone()]);
        // The chip is the issue, with its title, for whoever sees it.
        assert_eq!(page["page"]["issues"][0]["readable_id"], json!(issue));
        assert_eq!(page["page"]["issues"][0]["title"], json!("Login fails"));
        save_as_ada(&mut ada, &acme, &page, "Nothing named any more.").await?;
        assert_eq!(linked_documents(&mut ada, &issue).await?, Vec::new());
        assert_eq!(related(&mut ada, &acme, &id).await?, Vec::<String>::new());
        save_as_ada(&mut ada, &acme, &page, &format!("{issue} again")).await?;
        assert_eq!(linked_documents(&mut ada, &issue).await?.len(), 1);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_a_link_by_hand_needs_the_right_to_change_one_end_and_sight_of_both() -> TestResult {
    each_database("doc_04_by_hand", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let issue = key_of(&site.create(&mut ada, "Login fails").await?)?;
        let page = text_in(&page_with(&mut ada, &acme, "Spec", "").await?, "id")?;
        // A viewer sees both and may change neither.
        let (mut viewer, _) = site.person_in_acme(StartingRole::Viewer, "vera").await?;
        let refused = link(&mut viewer, "PUT", &acme, &page, &issue).await?;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        // A contributor may change the issue they reported, not the documents.
        let (mut contributor, _) = site
            .person_in_acme(StartingRole::Contributor, "cora")
            .await?;
        let own = key_of(&site.create(&mut contributor, "Mine").await?)?;
        let done = link(&mut contributor, "PUT", &acme, &page, &own).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        // A team member changes the documents.
        let (mut member, _) = site.person_in_acme(StartingRole::TeamMember, "tom").await?;
        let done = link(&mut member, "PUT", &acme, &page, &issue).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        let again = link(&mut member, "PUT", &acme, &page, &issue).await?;
        assert_eq!(again.status, StatusCode::NO_CONTENT, "{}", again.body);
        assert_eq!(
            linked_documents(&mut ada, &issue).await?,
            vec![(page.clone(), json!(["by-hand"]))]
        );
        // An issue the team member does not see cannot be linked: it is not there for them.
        let (other, hidden) = another_project_with_an_issue(&site, &mut ada).await?;
        let unseen = link(&mut member, "PUT", &acme, &page, &hidden).await?;
        assert_eq!(unseen.status, StatusCode::NOT_FOUND, "{}", unseen.body);
        let gone = link(&mut member, "DELETE", &acme, &page, &issue).await?;
        assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
        assert_eq!(linked_documents(&mut ada, &issue).await?, Vec::new());
        // Who may change the issue but does not see the documents of the page's project finds no
        // such page.
        let elsewhere = hidden;
        let (mut olga, _) = site
            .person_in(StartingRole::TeamMember, "olga", &other)
            .await?;
        let unseen = link(&mut olga, "PUT", &acme, &page, &elsewhere).await?;
        assert_eq!(unseen.status, StatusCode::NOT_FOUND, "{}", unseen.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_unlinking_by_hand_keeps_the_link_of_a_page_that_names_the_issue() -> TestResult {
    each_database("doc_04_unlink_keeps_mention", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let issue = key_of(&site.create(&mut ada, "Login fails").await?)?;
        let page = text_in(
            &page_with(&mut ada, &acme, "Notes", &format!("See {issue}")).await?,
            "id",
        )?;
        let done = link(&mut ada, "PUT", &acme, &page, &issue).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        assert_eq!(
            linked_documents(&mut ada, &issue).await?,
            vec![(page.clone(), json!(["by-hand", "mentioned-in"]))]
        );
        let gone = link(&mut ada, "DELETE", &acme, &page, &issue).await?;
        assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
        assert_eq!(
            linked_documents(&mut ada, &issue).await?,
            vec![(page, json!(["mentioned-in"]))]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_an_issues_documents_list_only_documents_the_reader_may_see_and_count_nothing()
-> TestResult {
    each_database("doc_04_issue_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (other, issue) = another_project_with_an_issue(&site, &mut ada).await?;
        let seen = page_with(&mut ada, &other, "Here", &format!("See {issue}")).await?;
        page_with(&mut ada, &site.acme, "There", &format!("See {issue}")).await?;
        assert_eq!(linked_documents(&mut ada, &issue).await?.len(), 2);
        // A team member of the other project sees the issue and its page, not the page of ACME.
        let (mut member, _) = site
            .person_in(StartingRole::TeamMember, "olga", &other)
            .await?;
        let answer = documents_of(&mut member, &issue).await?;
        let body = ok(&answer)?;
        assert_eq!(
            body.as_object()
                .map(|members| members.keys().cloned().collect::<Vec<_>>()),
            Some(vec!["items".to_owned(), "next_cursor".to_owned()]),
            "nothing but the items and the cursor: no count of what is left out"
        );
        assert_eq!(
            linked_documents(&mut member, &issue).await?,
            vec![(text_in(&seen, "id")?, json!(["mentioned-in"]))]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_an_issues_documents_go_past_hidden_ones_and_never_name_one() -> TestResult {
    each_database("doc_04_issue_documents_hidden", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let folder = text_in(
            &created(&mut ada, &site.acme, "folder", "Restricted", None).await?,
            "id",
        )?;
        ok(&restrict(&mut ada, &site.acme, &folder, 1, &[design], false).await?)?;
        let issue = key_of(&site.create(&mut ada, "Named by hidden pages").await?)?;
        // One page everybody in ACME sees, older than the hidden ones, so it comes after them.
        let seen = page_with(&mut ada, &site.acme, "Seen", &format!("See {issue}")).await?;
        let seen = text_in(&seen, "id")?;
        let mut hidden = Vec::new();
        for number in 0..3 {
            let body = json!({
                "kind": "page",
                "name": format!("Hidden {number}"),
                "folder": folder,
                "text": format!("See {issue}"),
            });
            let made = ada.send("POST", &documents(&site.acme), Some(body)).await?;
            hidden.push(text_in(ok(&made)?, "id")?);
        }
        // A project lead in no group of the folder sees the issue and the older page, not the
        // hidden pages: more of them than one page holds.
        let (mut lead, _) = site
            .person_in_acme(StartingRole::ProjectLead, "outsider")
            .await?;
        let answer = lead
            .send(
                "GET",
                &format!("/api/v1/issues/{issue}/documents?limit=2"),
                None,
            )
            .await?;
        let body = ok(&answer)?;
        let items: Vec<&str> = body["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert_eq!(
            items,
            [seen.as_str()],
            "the walk goes past the hidden pages"
        );
        assert_eq!(body["next_cursor"], Value::Null, "no cursor: {body}");
        let text = body.to_string();
        for page in &hidden {
            assert!(!text.contains(page.as_str()), "{page} is named");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_a_document_in_the_trash_shows_its_links_to_nobody() -> TestResult {
    each_database("doc_04_trash", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let issue = key_of(&site.create(&mut ada, "Login fails").await?)?;
        let id = text_in(&page_with(&mut ada, &acme, "Notes", &issue).await?, "id")?;
        let path = format!("{}/{id}", documents(&acme));
        ok(&ada.send("DELETE", &path, None).await?)?;
        assert_eq!(linked_documents(&mut ada, &issue).await?, Vec::new());
        assert_eq!(related(&mut ada, &acme, &id).await?, Vec::<String>::new());
        ok(&ada.send("POST", &format!("{path}/restore"), None).await?)?;
        assert_eq!(linked_documents(&mut ada, &issue).await?.len(), 1);
        assert_eq!(related(&mut ada, &acme, &id).await?, vec![issue]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_n1_a_page_with_forty_chips_and_an_issue_with_forty_documents_run_a_fixed_number_of_statements()
-> TestResult {
    each_database("perf_n1_document_links", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let mut keys = Vec::new();
        for number in 0..40 {
            keys.push(key_of(
                &site.create(&mut ada, &format!("Issue {number}")).await?,
            )?);
        }
        let few = text_in(
            &page_with(&mut ada, &acme, "Few", &keys[..5].join(" ")).await?,
            "id",
        )?;
        let many = text_in(
            &page_with(&mut ada, &acme, "Many", &keys.join(" ")).await?,
            "id",
        )?;
        let mut counter = Counter::on(&rig.database);
        ok(&get(&mut ada, &acme, &few).await?)?;
        counter.take();
        ok(&get(&mut ada, &acme, &few).await?)?;
        let (on_few, few_log) = counter.take_logged();
        ok(&get(&mut ada, &acme, &many).await?)?;
        let (on_many, many_log) = counter.take_logged();
        assert_same_statements(&few_log, &many_log);
        assert_eq!(on_few, on_many, "a page with forty chips");
        // An issue named by a few pages and one named by forty, in the same four projects.
        let mut places = vec![acme.clone()];
        for short in ["TWO", "THREE", "FOUR"] {
            let made = ada
                .send(
                    "POST",
                    PROJECTS,
                    Some(json!({"short_name": short, "name": short})),
                )
                .await?;
            places.push(text_in(ok(&made)?, "id")?);
        }
        let (busy, quiet) = (keys[0].clone(), keys[1].clone());
        for number in 0..39 {
            let text = if number < places.len() {
                format!("{busy} {quiet}")
            } else {
                busy.clone()
            };
            let place = &places[number % places.len()];
            page_with(&mut ada, place, &format!("Page {number}"), &text).await?;
        }
        ok(&documents_of(&mut ada, &quiet).await?)?;
        counter.take();
        ok(&documents_of(&mut ada, &quiet).await?)?;
        let (on_five, five_log) = counter.take_logged();
        ok(&documents_of(&mut ada, &busy).await?)?;
        let (on_forty, forty_log) = counter.take_logged();
        assert_same_statements(&five_log, &forty_log);
        assert_eq!(on_five, on_forty, "an issue with forty documents");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_links_and_follows_go_when_a_document_or_an_issue_is_deleted_for_good() -> TestResult
{
    each_database("doc_04_purged_ends", async |db| {
        use bb_app::context::Clock as _;
        use bb_app::documents::{DocumentLinkStore as _, DocumentStore as _};
        use bb_app::issues::IssueStore as _;
        use bb_core::id::{DocumentId, IssueId};

        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let kept = ok(&site.create(&mut ada, "Stays").await?)?.clone();
        let gone = ok(&site.create(&mut ada, "Goes").await?)?.clone();
        let issue = |answer: &Value| -> Result<IssueId, Failure> {
            Ok(text_in(answer, "id")?.parse().map_err(|_| "an issue ID")?)
        };
        let document = |page: &Value| -> Result<DocumentId, Failure> {
            Ok(text_in(page, "record_id")?
                .parse()
                .map_err(|_| "a document ID")?)
        };
        let doomed_page = page_with(&mut ada, &acme, "Goes", &key_in(&kept)?).await?;
        let kept_page = page_with(&mut ada, &acme, "Stays", &key_in(&gone)?).await?;
        // The page that goes is followed by its maker.
        let page = format!("{}/{}", documents(&acme), text_in(&doomed_page, "id")?);
        ok(&ada.send("DELETE", &page, None).await?)?;
        let deleted = ada
            .send(
                "DELETE",
                &format!(
                    "/api/v1/issues/{}?version={}",
                    key_in(&gone)?,
                    gone["version"]
                ),
                None,
            )
            .await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        rig.clock.advance(5);
        let now = rig.clock.now();
        let trashed: Vec<_> = rig
            .storage
            .projects_with_trashed_documents(now)
            .await?
            .into_iter()
            .map(|project| (project, None))
            .collect();
        rig.storage
            .purge_trashed_documents(now, &trashed, 100)
            .await?;
        rig.storage.purge_trashed_issues(now, 100).await?;
        assert_eq!(
            rig.storage
                .links_between(issue(&kept)?, vec![document(&doomed_page)?])
                .await?,
            Vec::new()
        );
        assert_eq!(
            rig.storage
                .document_followers(document(&doomed_page)?)
                .await?,
            Vec::new()
        );
        assert_eq!(
            rig.storage
                .links_between(issue(&gone)?, vec![document(&kept_page)?])
                .await?,
            Vec::new()
        );
        Ok(())
    })
    .await
}
