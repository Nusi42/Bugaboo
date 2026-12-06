//! Entity tags, `304` and what is never stored (PERF-03), over every route of the API description.
//!
//! The rules for every single request (what may be kept, what never is) are also checked on all
//! requests of all tests that use a `Browser` (`http::assert_cache_rules`).

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use bb_api::openapi::operations;
use bb_app::access::{Permission, StartingRole};
use bb_app::context::SystemIds;
use bb_app::roles::CreateRole;
use bb_core::event::Channel;
use bb_core::id::RunId;
use bb_core::many_changes::{ManyChangeRun, ManyChangeStatus};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;
use tower::ServiceExt as _;

use super::files_http::run_jobs;
use super::http::{ADA_EMAIL, Browser, Reply, called, never_stored_reads, totp};
use super::issues_site::{id_of, text_in};
use super::policy_rig::Org;
use super::rig::{PASSWORD, Rig};
use super::runs_http::store_run;
use super::status::app_with_probe;

/// The download of a file by its signed link: its answer is the bytes of the file, kept apart from
/// the records, and what it may be kept as is proven with the downloads (`files_http`).
const SIGNED_DOWNLOAD: &str = "/api/v1/files/{file}";

/// The download of a file of the documents by its signed link: the same, proven where a file of the
/// documents is downloaded (`documents_http`).
const DOCUMENT_DOWNLOAD: &str = "/api/v1/document-files/{file}";

/// The download of the file of a person's data by its signed address: like the download of a file,
/// its answer is the bytes of the file, and that no cache keeps it is proven where it is downloaded
/// (`data_exports_http`).
const EXPORT_DOWNLOAD: &str = "/api/v1/data-exports/download/{file}";

/// The download of a file of the build (the parts list, the notices): the file exists only in a build
/// that `cargo xtask build` made, so a test run cannot ask for it (`about_http`).
const BUILD_FILE_DOWNLOAD: &str = "/api/v1/about/files/{kind}";

/// The addresses of every `GET` route in the API description, except the signed download, the files
/// of the build and the style sheets of own themes: those are no API answers, their address names their version, and
/// what they may be kept as is proven with the sheets (`themes_http`).
fn get_routes() -> Vec<String> {
    operations()
        .iter()
        .filter(|operation| {
            operation.method == Method::GET
                && operation.path != SIGNED_DOWNLOAD
                && operation.path != DOCUMENT_DOWNLOAD
                && operation.path != EXPORT_DOWNLOAD
                && operation.path != BUILD_FILE_DOWNLOAD
                && operation.path.starts_with(bb_api::VERSION_PATH)
        })
        .map(|operation| operation.path.clone())
        .collect()
}

/// A run of a change to many issues that the person asked for and that is done, for the route that
/// names one: its ID. A run exists only after more than a thousand issues were changed at once, so
/// the row is written as the first request of such a change writes it.
async fn a_run_of(rig: &Rig, person: &str) -> Result<String, Failure> {
    let mut ids = SystemIds;
    let run = ManyChangeRun {
        id: RunId::generate(&mut ids)?,
        kind: bb_core::run::RunKind::ManyChanges,
        app: None,
        agent: None,
        person: person.parse().map_err(|_| "no person")?,
        action: json!({"kind": "delete"}),
        items: Vec::new(),
        status: ManyChangeStatus::Done,
        done: 0,
        changed: 0,
        skipped: Vec::new(),
        created_at: rig.clock_now(),
        finished_at: Some(rig.clock_now()),
    };
    store_run(rig, &run, Channel::Ui).await?;
    Ok(run.id.to_string())
}

/// An upload that was started on the issue, for the route that names one: its ID.
async fn an_upload_on(ada: &mut Browser, readable_id: &str) -> Result<String, Failure> {
    let started = ada
        .send(
            "POST",
            &format!("/api/v1/issues/{readable_id}/uploads"),
            Some(json!({"name": "notes.txt", "size": 10})),
        )
        .await?;
    assert_eq!(started.status, StatusCode::OK);
    Ok(started.body["id"].as_str().ok_or("no upload")?.to_owned())
}

/// The ID of a role, for the routes that name one.
async fn a_role(rig: &Rig) -> Result<String, Failure> {
    let admin = rig.sign_in(ADA_EMAIL, PASSWORD).await?.session_token;
    let role = rig
        .api()
        .create_role(
            Rig::info(),
            CreateRole {
                session_token: admin,
                name: "Checker".to_owned(),
                permissions: vec![Permission::SeeProjects],
                two_step: false,
            },
        )
        .await?
        .into_value();
    Ok(role.id.to_string())
}

/// The ID of a comment written on the issue, for the routes that name a comment.
async fn a_comment_on(ada: &mut Browser, readable_id: &str) -> Result<String, Failure> {
    let written = ada
        .send(
            "POST",
            &format!("/api/v1/issues/{readable_id}/comments"),
            Some(json!({"text": "A comment to read the versions of."})),
        )
        .await?;
    assert_eq!(written.status, StatusCode::OK);
    Ok(written.body["id"].as_str().ok_or("no comment")?.to_owned())
}

/// An issue in the project EXAMPLE, for the route that names one: its readable ID.
async fn an_issue_in_example(ada: &mut Browser) -> Result<String, Failure> {
    let types = ada.send("GET", "/api/v1/issue-types", None).await?;
    let issue = ada
        .send(
            "POST",
            "/api/v1/projects/EXAMPLE/issues",
            Some(json!({
                "issue_type": types.body["items"][0]["id"],
                "title": "An issue to ask for"
            })),
        )
        .await?;
    assert_eq!(issue.status, StatusCode::OK, "{}", issue.body);
    Ok(issue.body["readable_id"]
        .as_str()
        .ok_or("no issue")?
        .to_owned())
}

/// An own field, for the route that names one: its ID.
async fn a_field(ada: &mut Browser) -> Result<String, Failure> {
    let field = ada
        .send(
            "POST",
            "/api/v1/fields",
            Some(json!({"name": "Customer", "kind": "text", "applies_to": "issues"})),
        )
        .await?;
    assert_eq!(field.status, StatusCode::OK, "{}", field.body);
    Ok(field.body["id"].as_str().ok_or("no field")?.to_owned())
}

/// The IDs of a comment on the issue and of an own field.
async fn a_comment_and_a_field(
    ada: &mut Browser,
    readable_id: &str,
) -> Result<(String, String), Failure> {
    Ok((a_comment_on(ada, readable_id).await?, a_field(ada).await?))
}

/// An issue type and a group of labels, for the routes that name one: their IDs.
async fn a_type_and_a_label_group(ada: &mut Browser) -> Result<(String, String), Failure> {
    let types = ada.send("GET", "/api/v1/issue-types", None).await?;
    let group = ada
        .send(
            "POST",
            "/api/v1/label-groups",
            Some(json!({"name": "Area", "pick_one": false})),
        )
        .await?;
    assert_eq!(group.status, StatusCode::OK, "{}", group.body);
    Ok((
        types.body["items"][0]["id"]
            .as_str()
            .ok_or("no issue type")?
            .to_owned(),
        group.body["id"].as_str().ok_or("no group")?.to_owned(),
    ))
}

/// The address of a route that is about something named in its query: the draft and lock routes
/// name a record (the example project), the layout routes the project and a kind of form.
fn with_query(template: &str, filled: &str, ids: (&str, &str), app_query: &str) -> String {
    let (project, project_id) = ids;
    match template {
        "/api/v1/oauth/authorization" => format!("{filled}?{app_query}"),
        "/api/v1/drafts" | "/api/v1/edit-locks" => {
            format!("{filled}?record_kind=project&record_id={project_id}&part=description")
        }
        "/api/v1/layouts/form" | "/api/v1/layouts/editor" => {
            format!("{filled}?project={project}&kind=new-issue")
        }
        "/api/v1/workflows" | "/api/v1/workflows/editor" => format!("{filled}?project={project}"),
        _ => format!(
            "{filled}{}",
            super::http::required_query(template).unwrap_or_default()
        ),
    }
}

/// Ada signed in, with *HR* given: an administrator holds no permission of working hours until
/// given it, and the routes of the working hours of others are asked as a person who may see them.
async fn ada_with_hr(rig: &Rig, app: &axum::Router) -> Result<Browser, Failure> {
    let org = Org::start(rig).await?;
    let hr = org.starting_roles().await?[StartingRole::Hr.code()];
    org.give_everywhere(&org.admin, hr).await?;
    Browser::signed_in_as(app, ADA_EMAIL).await
}

/// A work day of the person on the date the routes that name one are asked about.
async fn a_work_day(ada: &mut Browser) -> Result<(), Failure> {
    let made = ada
        .send(
            "PATCH",
            "/api/v1/me/work-days/2027-01-14",
            Some(json!({
                "version": 0,
                "periods": [{"start": "2027-01-14T08:00:00Z", "end": "2027-01-14T16:00:00Z"}],
                "breaks": [],
                "reason": "Typed in afterwards",
            })),
        )
        .await?;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    Ok(())
}

/// A saved search of the person, for the routes that name one: its ID.
async fn a_saved_search(ada: &mut Browser) -> Result<String, Failure> {
    id_of(
        &ada.send(
            "POST",
            "/api/v1/saved-searches",
            Some(json!({"name": "Open bugs", "search_text": ""})),
        )
        .await?,
    )
}

/// A personal theme of the person, saved (an upload is saved at once).
async fn a_theme(ada: &mut Browser) -> Result<String, Failure> {
    let uploaded = ada
        .send(
            "POST",
            "/api/v1/themes/upload?kind=personal",
            Some(json!({"name": "Evening", "extends": "dusk", "values": {}})),
        )
        .await?;
    Ok(uploaded.body["theme"]["id"]
        .as_str()
        .ok_or("no theme")?
        .to_owned())
}

/// An upload on the issue, a run, a saved search, an agent, a theme and a written file of the data
/// of the person, for the routes that name one.
async fn own_records(
    rig: &Rig,
    ada: &mut Browser,
    (issue, person): (&str, &str),
) -> Result<[String; 8], Failure> {
    let (dashboard, its_box) = a_dashboard_with_a_box(ada).await?;
    Ok([
        an_upload_on(ada, issue).await?,
        a_run_of(rig, person).await?,
        a_saved_search(ada).await?,
        an_agent(ada).await?,
        a_theme(ada).await?,
        an_export(rig, ada).await?,
        dashboard,
        its_box,
    ])
}

/// A project for the routes that name one (EXAMPLE), a group and the person themselves, for the
/// routes of people and groups: their IDs.
async fn a_group_a_project_and_the_person(
    ada: &mut Browser,
) -> Result<(String, String, String), Failure> {
    let made = ada
        .send(
            "POST",
            "/api/v1/projects",
            Some(json!({"short_name": "EXAMPLE", "name": "Example"})),
        )
        .await?;
    assert_eq!(made.status, StatusCode::OK);
    let group = ada
        .send("POST", "/api/v1/groups", Some(json!({"name": "Checkers"})))
        .await?;
    assert_eq!(group.status, StatusCode::OK);
    Ok((
        group.body["id"].as_str().ok_or("no group")?.to_owned(),
        made.body["id"].as_str().ok_or("no project")?.to_owned(),
        ada.send("GET", "/api/v1/auth/me", None).await?.body["id"]
            .as_str()
            .ok_or("no person")?
            .to_owned(),
    ))
}

/// A page of the documents of the project EXAMPLE, for the routes that name a document: its
/// address.
async fn a_page_in_example(ada: &mut Browser) -> Result<String, Failure> {
    id_of(
        &ada.send(
            "POST",
            "/api/v1/projects/EXAMPLE/documents",
            Some(json!({"kind": "page", "name": "Runbook", "text": "Restart it."})),
        )
        .await?,
    )
}

/// A dashboard of the person with one box: its ID and the ID of the box.
async fn a_dashboard_with_a_box(ada: &mut Browser) -> Result<(String, String), Failure> {
    let timer = json!({"kind": "my-timer", "title": "Timer", "column": 0, "row": 0, "width": 3, "height": 2});
    let board = ada
        .send(
            "POST",
            "/api/v1/dashboards",
            Some(json!({"name": "Checks", "boxes": [timer]})),
        )
        .await?;
    Ok((
        id_of(&board)?,
        board.body["boxes"][0]["id"]
            .as_str()
            .ok_or("no box")?
            .to_owned(),
    ))
}

/// A read that is kept privately: it gives a weak tag, answers 304 with the same tag and no body
/// for that tag, and in full for another.
async fn assert_kept(ada: &mut Browser, path: &str, first: &Reply) -> Result<(), Failure> {
    let tag = first.header("etag").to_owned();
    assert!(tag.starts_with("W/\""), "{path}: {tag}");
    assert_eq!(first.header("cache-control"), "private, no-cache", "{path}");
    ada.set_header("if-none-match", &tag);
    let again = ada.send("GET", path, None).await?;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED, "{path}");
    assert_eq!(again.header("etag"), tag, "{path}");
    assert!(again.body.is_null(), "{path}");
    ada.set_header("if-none-match", "W/\"another\"");
    let other = ada.send("GET", path, None).await?;
    assert_eq!(other.status, StatusCode::OK, "{path}");
    Ok(())
}

async fn an_agent(ada: &mut Browser) -> Result<String, Failure> {
    id_of(
        &ada.send("POST", "/api/v1/agents", Some(json!({"name": "Fixer"})))
            .await?,
    )
}

/// The file of the person's own data, written: the address of its download names it.
async fn an_export(rig: &Rig, ada: &mut Browser) -> Result<String, Failure> {
    let asked = ada.send("POST", "/api/v1/me/data-export", None).await?;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
    run_jobs(rig).await?;
    let mine = ada.send("GET", "/api/v1/me/data-export", None).await?;
    Ok(mine.body["export"]["id"]
        .as_str()
        .ok_or("no export")?
        .to_owned())
}

/// A work day and an app that registered: what the routes that name a date or ask the consent step
/// need. The answer is the query of the consent step.
async fn a_work_day_and_an_app(rig: &Rig, ada: &mut Browser) -> Result<String, Failure> {
    a_work_day(ada).await?;
    a_registered_app_query(rig, ada).await
}

/// The query of the consent step for an app that registered itself (AI is on, so apps may).
async fn a_registered_app_query(rig: &Rig, ada: &mut Browser) -> Result<String, Failure> {
    rig.set_organization_switch("ai.enabled", true).await?;
    let registered = ada
        .send(
            "POST",
            "/oauth/register",
            Some(json!({"client_name": "Claude Code", "redirect_uris": ["http://127.0.0.1/callback"]})),
        )
        .await?;
    let client = registered.body["client_id"]
        .as_str()
        .ok_or("no client ID")?
        .to_owned();
    Ok(format!(
        "client={client}&response_type=code&redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fcallback&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256&scope=see-only&state=s1"
    ))
}

#[tokio::test]
async fn perf_03_every_get_answers_an_etag_and_304_on_a_match() -> TestResult {
    each_database("perf_03_http_etags", async |db| {
        let rig = Rig::start_with_ai_apps_and_agents(db).await?;
        let app = app_with_probe(&rig, None);
        let mut ada = ada_with_hr(&rig, &app).await?;

        let role = a_role(&rig).await?;
        let (group_id, project_id, person_id) = a_group_a_project_and_the_person(&mut ada).await?;
        let readable_id = an_issue_in_example(&mut ada).await?;
        let document_id = a_page_in_example(&mut ada).await?;
        let ready_made_id = text_in(
            &ada.send("GET", "/api/v1/ready-made-pages", None)
                .await?
                .body["items"][0],
            "id",
        )?;
        // A comment and an own field, for the routes that name one.
        let (comment_id, field_id) = a_comment_and_a_field(&mut ada, &readable_id).await?;
        let (issue_type_id, label_group_id) = a_type_and_a_label_group(&mut ada).await?;
        let [
            upload_id,
            run_id,
            search_id,
            agent_id,
            theme_id,
            export_id,
            dashboard_id,
            box_id,
        ] = own_records(&rig, &mut ada, (&readable_id, &person_id)).await?;
        // A work day of the person, for the routes that name a date, and an app.
        let app_query = a_work_day_and_an_app(&rig, &mut ada).await?;
        let routes = get_routes();
        assert!(routes.len() >= 9, "{routes:?}");
        let (mut kept, mut never_stored) = (0, 0);
        for template in &routes {
            // A route with a part to fill in needs an example address here; fail loudly so a
            // new route is never left out of this test.
            // The routes of *Who has which role* take the ID of a project, not a short name.
            let project = if template.contains("assignment") {
                &project_id
            } else {
                "EXAMPLE"
            };
            let filled = template
                .replace("{role}", &role)
                .replace("{label_group}", &label_group_id)
                .replace("{person}", &person_id)
                .replace("{issue}", &readable_id)
                .replace("{comment}", &comment_id)
                .replace("{field}", &field_id)
                .replace("{issue_type}", &issue_type_id)
                .replace("{group}", &group_id)
                .replace("{run}", &run_id)
                .replace("{upload}", &upload_id)
                .replace("{search}", &search_id)
                .replace("{agent}", &agent_id)
                .replace("{theme}", &theme_id)
                .replace("{export}", &export_id)
                .replace("{dashboard}", &dashboard_id)
                .replace("{box}", &box_id)
                .replace("{document}", &document_id)
                .replace("{page}", &ready_made_id)
                .replace("{date}", "2027-01-14")
                .replace("{kind}", "time-entries")
                .replace("{project}", project);
            let filled = with_query(template, &filled, (project, &project_id), &app_query);
            let path = &if template.ends_with("/status-changes") {
                format!("{filled}?person={person_id}")
            } else {
                filled
            };
            assert!(
                !path.contains('{'),
                "{path} has a part to fill in: add an example address to this test"
            );
            ada.clear_headers();
            let first = ada.send("GET", path, None).await?;
            assert_eq!(first.status, StatusCode::OK, "{path}");

            if never_stored_reads().contains(template) {
                // Personal data: no tag to ask with, and a tag or `*` changes nothing.
                never_stored += 1;
                assert_eq!(first.header("cache-control"), "no-store", "{path}");
                assert_eq!(first.header("etag"), "", "{path}");
                ada.set_header("if-none-match", "*");
                let asked = ada.send("GET", path, None).await?;
                assert_eq!(asked.status, StatusCode::OK, "{path}");
                continue;
            }

            kept += 1;
            assert_kept(&mut ada, path, &first).await?;
        }
        assert!(
            kept >= 4 && never_stored >= 5,
            "{kept} kept, {never_stored} never stored"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_03_a_read_asked_about_again_is_not_modified_when_nothing_changed() -> TestResult {
    each_database("perf_03_http_not_modified", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let mut ada = Browser::signed_in(&app, &rig).await?;
        let path = "/api/v1/auth/sign-up-policy";
        let first = ada.send("GET", path, None).await?;
        let tag = first.header("etag").to_owned();
        ada.set_header("if-none-match", &tag);
        let same = ada.send("GET", path, None).await?;
        assert_eq!(same.status, StatusCode::NOT_MODIFIED);
        assert!(same.body.is_null());

        // The answer changes: the old tag no longer matches, and the new answer has a new one.
        let changed = ada
            .send(
                "PUT",
                path,
                Some(json!({"enabled": true, "domains": ["example.test"], "version": 0})),
            )
            .await?;
        assert_eq!(changed.status, StatusCode::OK);
        let after = ada.send("GET", path, None).await?;
        assert_eq!(after.status, StatusCode::OK);
        assert_ne!(after.header("etag"), tag);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_03_answers_with_personal_data_are_never_stored_for_anybody() -> TestResult {
    each_database("perf_03_http_personal_data", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let mut ada = Browser::signed_in(&app, &rig).await?;
        let mut bob = ada.invite("bob@example.test", "Bob").await?;
        for person in [&mut ada, &mut bob] {
            for path in [
                "/api/v1/auth/me",
                "/api/v1/auth/sessions",
                "/api/v1/auth/two-step",
            ] {
                let reply = person.send("GET", path, None).await?;
                assert_eq!(reply.status, StatusCode::OK, "{path}");
                assert_eq!(reply.header("cache-control"), "no-store", "{path}");
                assert_eq!(reply.header("etag"), "", "{path}");
            }
        }
        // Different people, different answers, and neither is kept for the next person at the
        // same computer.
        let ada_me = ada.send("GET", "/api/v1/auth/me", None).await?;
        let bob_me = bob.send("GET", "/api/v1/auth/me", None).await?;
        assert_ne!(ada_me.body["email"], bob_me.body["email"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_03_answers_with_a_secret_are_not_stored_or_compressed() -> TestResult {
    each_database("perf_03_http_secret_answers", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let mut ada = Browser::new(&app, &called());
        // The browser accepts every kind of compression it knows.
        ada.set_header("accept-encoding", "br, gzip, deflate, zstd");

        let secret_answers = [
            ada.set_up(&rig).await?,
            ada.send(
                "POST",
                "/api/v1/auth/invitations",
                Some(json!({"email": "bob@example.test"})),
            )
            .await?,
            ada.send(
                "POST",
                "/api/v1/auth/two-step/code-app",
                Some(json!({"password": PASSWORD})),
            )
            .await?,
            ada.send(
                "POST",
                "/api/v1/auth/two-step/code-app/confirm",
                Some(json!({
                    "code": totp(&rig, ADA_EMAIL).await?,
                    "password": PASSWORD,
                })),
            )
            .await?,
            ada.send(
                "POST",
                "/api/v1/auth/two-step/backup-codes",
                Some(json!({"password": PASSWORD})),
            )
            .await?,
        ];
        for reply in &secret_answers {
            assert_eq!(reply.status, StatusCode::OK);
            assert_eq!(reply.header("cache-control"), "no-store");
            assert_eq!(reply.header("etag"), "");
            assert_eq!(reply.header("content-encoding"), "");
        }
        // An answer that sets a cookie is never compressed either (signing in has no secret
        // field, but the session it starts is one).
        let mut again = Browser::new(&app, &called());
        again.set_header("accept-encoding", "br, gzip, deflate, zstd");
        let signed_in = again.sign_in(ADA_EMAIL, PASSWORD).await?;
        assert!(!signed_in.cookies().is_empty());
        assert_eq!(signed_in.header("content-encoding"), "");
        // The control: this very server does compress a big answer that holds no secret (the API
        // description), so the plain answers above are plain by the rule and not by chance.
        let request = Request::get("/api/v1/openapi.json")
            .header("accept-encoding", "br, gzip")
            .body(Body::empty())?;
        let big = app.clone().oneshot(request).await?;
        assert_eq!(big.headers()["content-encoding"], "br");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_12_signing_out_clears_what_the_browser_cached() -> TestResult {
    each_database("sec_12_http_clear_cache", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let mut ada = Browser::new(&app, &called());
        let signed_in = ada.set_up(&rig).await?;
        // Signing in does not clear anything.
        assert_eq!(signed_in.header("clear-site-data"), "");

        // Signing out ends the session, forgets the cookies and clears the cache.
        let out = ada.send("POST", "/api/v1/auth/sign-out", None).await?;
        assert_eq!(out.status, StatusCode::NO_CONTENT);
        assert_eq!(out.header("clear-site-data"), "\"cache\"");
        assert_eq!(out.header("cache-control"), "no-store");

        // The same for signing out everywhere.
        let mut again = Browser::new(&app, &called());
        again.sign_in(ADA_EMAIL, PASSWORD).await?;
        let everywhere = again.send("DELETE", "/api/v1/auth/sessions", None).await?;
        assert_eq!(everywhere.status, StatusCode::NO_CONTENT);
        assert_eq!(everywhere.header("clear-site-data"), "\"cache\"");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_12_ending_the_own_session_is_signing_out_but_ending_another_is_not() -> TestResult {
    each_database("sec_12_http_end_own_session", async |db| {
        let rig = Rig::start(db).await?;
        let app = app_with_probe(&rig, None);
        let mut laptop = Browser::signed_in(&app, &rig).await?;
        let mut phone = Browser::new(&app, &called());
        phone.sign_in(ADA_EMAIL, PASSWORD).await?;
        let listed = laptop.send("GET", "/api/v1/auth/sessions", None).await?;
        let sessions = listed.body["sessions"].as_array().ok_or("no sessions")?;
        let id_of = |current: bool| {
            sessions
                .iter()
                .find(|session| session["current"] == current)
                .and_then(|session| session["id"].as_str())
                .map(str::to_owned)
        };
        let own = id_of(true).ok_or("no current session")?;
        let other = id_of(false).ok_or("no other session")?;

        // Another session: ended, and this browser keeps its cookies and its cache.
        let ended = laptop
            .send("DELETE", &format!("/api/v1/auth/sessions/{other}"), None)
            .await?;
        assert_eq!(ended.status, StatusCode::NO_CONTENT);
        assert_eq!(ended.header("clear-site-data"), "");
        assert_eq!(
            laptop.send("GET", "/api/v1/auth/me", None).await?.status,
            StatusCode::OK
        );

        // The own session: the same as signing out, cookies and cache.
        let own_end = laptop
            .send("DELETE", &format!("/api/v1/auth/sessions/{own}"), None)
            .await?;
        assert_eq!(own_end.status, StatusCode::NO_CONTENT);
        assert_eq!(own_end.header("clear-site-data"), "\"cache\"");
        let after = laptop.send("GET", "/api/v1/auth/me", None).await?;
        assert_eq!(after.status, StatusCode::UNAUTHORIZED);
        Ok(())
    })
    .await
}
