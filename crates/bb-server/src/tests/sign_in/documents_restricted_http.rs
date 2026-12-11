//! Restricted folders and documents over HTTP on SQLite and PostgreSQL (DOC-03, ADR-0051, decisions
//! 6 and 7): a restriction narrows the people who see the project's documents to those in one of
//! its groups, holds for everything inside a folder, may be narrowed and never widened below, is
//! set only by a person who decides roles and is in the security log, and a hidden folder or
//! document answers on every route as one that does not exist.
//!
//! A folder's read with restrictions runs as many statements as one without (PERF-N1).
//!
//! An accepted edge (architecture §12, *Documents*): names are unique among all siblings, so a
//! person who may change documents and sees a folder learns that a hidden document of a name
//! exists there when they type exactly that name (`document.name-taken`); the limits of a folder
//! and of a project count hidden documents too.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_core::id::GroupId;
use bb_core::settings::AGENTS_ENABLED;
use bb_core::sign_in::SecurityAction;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::ai_mcp_rig::an_agent_with_a_key;
use super::documents_http::{BOB_EDITOR, created, documents, get, names_in, upload};
use super::http::{Browser, Reply, called, rig_and_app};
use super::issues_site::{Site, ok, text_in};
use super::perf_queries::{LIST_AT_MOST, assert_as_many_statements, five_and_forty};

/// An address no folder or document has.
const NOWHERE: &str = "ZZZZZZZZ";
/// The ID of a record that does not exist.
const NOBODYS_RECORD: &str = "0190e6b2-0000-7000-8000-000000000000";

/// Restricts a folder or document to `groups` (none: takes the restriction away); the answer.
pub(super) async fn restrict(
    browser: &mut Browser,
    project: &str,
    id: &str,
    version: i64,
    groups: &[GroupId],
    kept_from_ai: bool,
) -> Result<Reply, Failure> {
    let groups: Vec<String> = groups.iter().map(ToString::to_string).collect();
    browser
        .send(
            "PUT",
            &format!("{}/{id}/restriction", documents(project)),
            Some(json!({"version": version, "groups": groups, "kept_from_ai": kept_from_ai})),
        )
        .await
}

/// The version of a folder or document as `browser` sees it.
async fn version_of(browser: &mut Browser, project: &str, id: &str) -> Result<i64, Failure> {
    ok(&get(browser, project, id).await?)?["version"]
        .as_i64()
        .ok_or_else(|| "no version".into())
}

/// Restricts and wants it done; the answer.
pub(super) async fn restricted(
    browser: &mut Browser,
    project: &str,
    id: &str,
    groups: &[GroupId],
) -> Result<Value, Failure> {
    let version = version_of(browser, project, id).await?;
    Ok(ok(&restrict(browser, project, id, version, groups, false).await?)?.clone())
}

#[tokio::test]
async fn doc_03_a_restriction_narrows_and_never_gives_more_than_the_project() -> TestResult {
    each_database("doc_03_narrows", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let (mut cleo, _) = site
            .person_in_acme(StartingRole::TeamMember, "cleo")
            .await?;
        // HR is in the group and holds no *See documents*: the group gives it nothing.
        let (mut hal, hal_id) = site.person_in_acme(StartingRole::Hr, "hal").await?;
        site.org.add_to_group(design, bob_id).await?;
        site.org.add_to_group(design, hal_id).await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let inner = text_in(
            &created(&mut ada, acme, "folder", "Inner", Some(&specs)).await?,
            "id",
        )?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Login flow", Some(&inner)).await?,
            "id",
        )?;
        created(&mut ada, acme, "page", "Handbook", None).await?;
        let answer = restricted(&mut ada, acme, &specs, &[design]).await?;
        assert_eq!(
            answer["restriction"]["own"]["groups"][0]["id"],
            design.to_string()
        );
        assert_eq!(answer["restriction"]["may_restrict"], true);
        // Bob is in the group: he sees the folder and what is inside, and that it comes from above.
        assert_eq!(names_in(&mut bob, acme, None).await?, ["Specs", "Handbook"]);
        let seen = ok(&get(&mut bob, acme, &page).await?)?.clone();
        assert_eq!(seen["restriction"]["restricted_above"], true, "{seen}");
        assert_eq!(seen["restriction"]["may_restrict"], false, "{seen}");
        // A reader who may not restrict is told that the folder is restricted, not by which groups.
        let folder = ok(&get(&mut bob, acme, &specs).await?)?.clone();
        assert!(folder["restriction"]["own"].is_object(), "{folder}");
        assert_eq!(
            folder["restriction"]["own"]["groups"],
            Value::Null,
            "{folder}"
        );
        // Cleo is not: no name, no count, and every address answers as one that does not exist.
        assert_eq!(names_in(&mut cleo, acme, None).await?, ["Handbook"]);
        for id in [&specs, &inner, &page] {
            let hidden = get(&mut cleo, acme, id).await?;
            assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        }
        // HR in the group still sees no document: the project decides first.
        let listed = hal.send("GET", &documents(acme), None).await?;
        assert!(!listed.status.is_success(), "{}", listed.body);
        // Taking the last group away takes the restriction away.
        let version = version_of(&mut ada, acme, &specs).await?;
        let open = restrict(&mut ada, acme, &specs, version, &[], false).await?;
        assert_eq!(ok(&open)?["restriction"]["own"], Value::Null);
        assert_eq!(
            names_in(&mut cleo, acme, None).await?,
            ["Specs", "Handbook"]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_a_sub_folder_may_narrow_its_folders_groups_and_not_widen_them() -> TestResult {
    each_database("doc_03_sub_folder", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (design, legal, sales) = (
            site.org.group("Design").await?,
            site.org.group("Legal").await?,
            site.org.group("Sales").await?,
        );
        for group in [design, legal, sales] {
            site.org.add_to_group(group, site.org.admin.id).await?;
        }
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let inner = text_in(
            &created(&mut ada, acme, "folder", "Inner", Some(&specs)).await?,
            "id",
        )?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Contract", Some(&inner)).await?,
            "id",
        )?;
        restricted(&mut ada, acme, &specs, &[design, legal]).await?;
        // A group the folder above does not have is refused, with the reason.
        let version = version_of(&mut ada, acme, &inner).await?;
        let wider = restrict(&mut ada, acme, &inner, version, &[legal, sales], false).await?;
        assert_eq!(wider.status, StatusCode::CONFLICT, "{}", wider.body);
        assert_eq!(wider.code(), "document.restriction-too-wide");
        // The window offers the groups of the folder above and no others.
        let shown = ok(&get(&mut ada, acme, &inner).await?)?.clone();
        let names: Vec<&str> = shown["restriction"]["allowed_groups"]
            .as_array()
            .map_or_else(Vec::new, |groups| {
                groups
                    .iter()
                    .filter_map(|group| group["name"].as_str())
                    .collect()
            });
        assert_eq!(names, ["Design", "Legal"], "{shown}");
        let top = ok(&get(&mut ada, acme, &specs).await?)?.clone();
        assert!(top["restriction"].get("allowed_groups").is_none(), "{top}");
        restricted(&mut ada, acme, &inner, &[legal]).await?;
        // Below the two, only what both have: legal.
        let version = version_of(&mut ada, acme, &page).await?;
        let wider = restrict(&mut ada, acme, &page, version, &[design], false).await?;
        assert_eq!(
            wider.code(),
            "document.restriction-too-wide",
            "{}",
            wider.body
        );
        restricted(&mut ada, acme, &page, &[legal]).await?;
        // A document is never kept from AI on its own: that is a choice of a folder.
        let version = version_of(&mut ada, acme, &page).await?;
        let kept = restrict(&mut ada, acme, &page, version, &[legal], true).await?;
        assert_eq!(kept.status, StatusCode::BAD_REQUEST, "{}", kept.body);
        let version = version_of(&mut ada, acme, &specs).await?;
        let kept = restrict(&mut ada, acme, &specs, version, &[design, legal], true).await?;
        assert_eq!(ok(&kept)?["restriction"]["own"]["kept_from_ai"], true);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_a_folder_kept_from_ai_without_a_group_is_refused_with_its_own_reason() -> TestResult
{
    each_database("doc_03_kept_from_ai_no_group", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let version = version_of(&mut ada, acme, &specs).await?;
        let refused = restrict(&mut ada, acme, &specs, version, &[], true).await?;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.body
        );
        assert_eq!(refused.code(), "document.kept-from-ai-needs-group");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_moving_a_document_into_a_restricted_folder_restricts_it() -> TestResult {
    each_database("doc_03_moving", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (design, legal) = (
            site.org.group("Design").await?,
            site.org.group("Legal").await?,
        );
        site.org.add_to_group(design, site.org.admin.id).await?;
        site.org.add_to_group(legal, site.org.admin.id).await?;
        let (mut dee, dee_id) = site.person_in_acme(StartingRole::Viewer, "dee").await?;
        let (mut lou, lou_id) = site.person_in_acme(StartingRole::Viewer, "lou").await?;
        let (mut bea, bea_id) = site.person_in_acme(StartingRole::Viewer, "bea").await?;
        let (mut out, _) = site.person_in_acme(StartingRole::Viewer, "out").await?;
        site.org.add_to_group(design, dee_id).await?;
        site.org.add_to_group(legal, lou_id).await?;
        site.org.add_to_group(design, bea_id).await?;
        site.org.add_to_group(legal, bea_id).await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        restricted(&mut ada, acme, &specs, &[design]).await?;
        let page = text_in(&created(&mut ada, acme, "page", "Notes", None).await?, "id")?;
        assert_eq!(get(&mut out, acme, &page).await?.status, StatusCode::OK);
        let move_to = async |ada: &mut Browser, folder: Option<&str>| -> Result<(), Failure> {
            let version = version_of(ada, acme, &page).await?;
            let moved = ada
                .send(
                    "PATCH",
                    &format!("{}/{page}", documents(acme)),
                    Some(json!({"version": version, "folder": folder})),
                )
                .await?;
            ok(&moved)?;
            Ok(())
        };
        move_to(&mut ada, Some(&specs)).await?;
        assert_eq!(
            get(&mut out, acme, &page).await?.status,
            StatusCode::NOT_FOUND
        );
        assert_eq!(get(&mut dee, acme, &page).await?.status, StatusCode::OK);
        // Out again, it keeps only its own restriction: none.
        move_to(&mut ada, None).await?;
        assert_eq!(get(&mut out, acme, &page).await?.status, StatusCode::OK);
        // Restricted to legal and moved into the folder of design: only who is in both sees it.
        restricted(&mut ada, acme, &page, &[legal]).await?;
        move_to(&mut ada, Some(&specs)).await?;
        assert_eq!(get(&mut bea, acme, &page).await?.status, StatusCode::OK);
        for browser in [&mut dee, &mut lou, &mut out] {
            let hidden = get(browser, acme, &page).await?;
            assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        }
        // Moved out, it keeps its own restriction.
        move_to(&mut ada, None).await?;
        assert_eq!(get(&mut lou, acme, &page).await?.status, StatusCode::OK);
        assert_eq!(
            get(&mut dee, acme, &page).await?.status,
            StatusCode::NOT_FOUND
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_only_a_person_who_decides_roles_sets_a_restriction_and_the_log_records_it()
-> TestResult {
    each_database("doc_03_who_sets", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        let (mut bob, _) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let (mut pat, pat_id) = site
            .person_in_acme(StartingRole::ProjectLead, "pat")
            .await?;
        let (mut lee, _) = site
            .person_in_acme(StartingRole::ProjectLead, "lee")
            .await?;
        site.org.add_to_group(design, pat_id).await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        // A team member does not decide roles.
        let refused = restrict(&mut bob, acme, &specs, 1, &[design], false).await?;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        let before = rig.database.security_log_entries(0, 1000).await?.len();
        let set = ok(&restrict(&mut pat, acme, &specs, 1, &[design], false).await?)?.clone();
        assert_eq!(set["version"], 2, "{set}");
        // A stale version is refused like every change.
        let stale = restrict(&mut pat, acme, &specs, 1, &[design], false).await?;
        assert_eq!(stale.code(), "edit.version-changed", "{}", stale.body);
        // Lee decides roles too, but does not see the folder now: it is not there for Lee.
        let unseen = restrict(&mut lee, acme, &specs, 2, &[], false).await?;
        assert_eq!(unseen.status, StatusCode::NOT_FOUND, "{}", unseen.body);
        // A group that does not exist (any more) is no group.
        let gone = site.org.group("Gone").await?;
        let deleted = ada
            .send("DELETE", &format!("/api/v1/groups/{gone}"), None)
            .await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        let nobody = restrict(&mut pat, acme, &specs, 2, &[gone], false).await?;
        assert_eq!(nobody.status, StatusCode::NOT_FOUND, "{}", nobody.body);
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let logged: Vec<_> = entries[before..]
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::DocumentRestricted.code())
            .collect();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].person, Some(pat_id));
        assert!(logged[0].subject.is_some());
        // The change is an event of the folder (ARCH-EVENTS).
        let history = pat
            .send("GET", &format!("{}/{specs}", documents(acme)), None)
            .await?;
        assert_eq!(ok(&history)?["version"], 2);
        Ok(())
    })
    .await
}

/// Every route of documents that names a folder or a document, for the address `id` (the folder
/// `folder` and the file `file` for the routes that need one): the status and the code of each.
async fn every_answer(
    browser: &mut Browser,
    project: &str,
    (folder, page, file): (&str, &str, &str),
) -> Result<Vec<(String, StatusCode, String)>, Failure> {
    let base = documents(project);
    let calls: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", format!("{base}/{folder}"), None),
        ("GET", format!("{base}?folder={folder}"), None),
        ("GET", format!("{base}/{page}"), None),
        ("GET", format!("{base}/{page}/versions"), None),
        (
            "PATCH",
            format!("{base}/{page}"),
            Some(json!({"version": 1, "name": "Renamed"})),
        ),
        (
            "PUT",
            format!("{base}/{page}/page"),
            Some(json!({"version": 1, "lock_token": BOB_EDITOR, "text": "Text"})),
        ),
        ("DELETE", format!("{base}/{page}"), None),
        ("POST", format!("{base}/{page}/restore"), None),
        (
            "PUT",
            format!("{base}/{page}/restriction"),
            Some(json!({"version": 1, "groups": []})),
        ),
        ("GET", format!("{base}/{page}/compare?from=1&to=1"), None),
        (
            "POST",
            format!("{base}/{page}/versions/1/restore"),
            Some(json!({"version": 1, "lock_token": BOB_EDITOR})),
        ),
        ("DELETE", format!("{base}/{page}/versions/1"), None),
        (
            "POST",
            format!("{base}/{file}/lock"),
            Some(json!({"version": 1})),
        ),
        ("DELETE", format!("{base}/{file}/lock"), None),
        ("POST", format!("{base}/{file}/lock/ask-to-finish"), None),
        (
            "POST",
            base.clone(),
            Some(json!({"kind": "page", "name": "New", "folder": folder})),
        ),
        (
            "POST",
            format!("{base}/uploads"),
            Some(json!({"name": "a.txt", "size": 3, "folder": folder})),
        ),
        (
            "POST",
            format!("{base}/uploads"),
            Some(json!({"name": "a.txt", "size": 3, "document": file})),
        ),
    ];
    let mut answers = Vec::new();
    for (method, address, body) in calls {
        let reply = browser.send(method, &address, body).await?;
        answers.push((
            format!("{method} {}", address.replace(folder, "{folder}")),
            reply.status,
            reply.code().to_owned(),
        ));
    }
    Ok(answers)
}

/// Every route of the editing code that names the record of a page (`record`): its edit lock and
/// its renewal, *Ask … to finish*, *Edit anyway*, the drafts and the check of versions. The status
/// and the code of each, and the body of the check of versions with the record named as `{record}`.
async fn every_record_answer(
    browser: &mut Browser,
    record: &str,
) -> Result<Vec<(String, StatusCode, String)>, Failure> {
    let target = json!({"record": {"kind": "document", "id": record}, "part": "page"});
    let draft = json!({"text": "Typed", "base_version": 1});
    let calls: Vec<(&str, String, Option<Value>)> = vec![
        (
            "POST",
            "/api/v1/edit-locks".to_owned(),
            Some(json!({"target": target, "editor_id": BOB_EDITOR})),
        ),
        (
            "POST",
            "/api/v1/edit-locks/renew".to_owned(),
            Some(json!({"target": target, "lock_token": BOB_EDITOR, "draft": draft})),
        ),
        (
            "POST",
            "/api/v1/edit-locks/ask-to-finish".to_owned(),
            Some(json!({"target": target})),
        ),
        (
            "POST",
            "/api/v1/edit-locks/edit-anyway".to_owned(),
            Some(json!({"target": target, "editor_id": BOB_EDITOR})),
        ),
        (
            "PUT",
            "/api/v1/drafts".to_owned(),
            Some(json!({"target": target, "draft": draft})),
        ),
        (
            "GET",
            format!("/api/v1/drafts?record_kind=document&record_id={record}&part=page"),
            None,
        ),
        (
            "POST",
            "/api/v1/drafts/throw-away".to_owned(),
            Some(json!({"record": {"kind": "document", "id": record}, "part": "page"})),
        ),
        (
            "POST",
            "/api/v1/versions/check".to_owned(),
            Some(json!({"records": [{"kind": "document", "id": record}]})),
        ),
    ];
    let mut answers = Vec::new();
    for (method, address, body) in calls {
        let reply = browser.send(method, &address, body).await?;
        let said = if address.ends_with("/versions/check") {
            reply.body.to_string().replace(record, "{record}")
        } else {
            reply.code().to_owned()
        };
        answers.push((
            format!("{method} {}", address.replace(record, "{record}")),
            reply.status,
            said,
        ));
    }
    Ok(answers)
}

#[tokio::test]
async fn doc_03_a_hidden_document_answers_not_found_as_one_that_does_not_exist() -> TestResult {
    each_database("doc_03_hidden_not_found", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        site.org.add_to_group(design, bob_id).await?;
        // Cleo may do everything in the project, decide roles too, and is in no group.
        let (mut cleo, _) = site
            .person_in_acme(StartingRole::ProjectLead, "cleo")
            .await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let page_reply = created(&mut ada, acme, "page", "Plan", Some(&specs)).await?;
        let page = text_in(&page_reply, "id")?;
        let file = upload(
            &mut ada,
            acme,
            ("folder", Some(&specs)),
            "notes.txt",
            b"Notes.",
            None,
        )
        .await?;
        let file = text_in(ok(&file)?, "id")?;
        restricted(&mut ada, acme, &specs, &[design]).await?;
        let hidden = every_answer(&mut cleo, acme, (&specs, &page, &file)).await?;
        let missing = every_answer(&mut cleo, acme, (NOWHERE, NOWHERE, NOWHERE)).await?;
        for ((route, status, code), (_, missing_status, missing_code)) in
            hidden.iter().zip(&missing)
        {
            assert_eq!(
                (status, code),
                (missing_status, missing_code),
                "{route}: a hidden one answers as a missing one"
            );
        }
        // The editing code answers for a hidden page as for a page that does not exist.
        let record = text_in(&page_reply, "record_id")?;
        let hidden = every_record_answer(&mut cleo, &record).await?;
        let missing = every_record_answer(&mut cleo, NOBODYS_RECORD).await?;
        for (hidden, missing) in hidden.iter().zip(&missing) {
            assert_eq!(hidden, missing, "a hidden page answers as a missing one");
        }
        // A move into a hidden folder is refused as a move into one that does not exist.
        let open = text_in(&created(&mut ada, acme, "page", "Open", None).await?, "id")?;
        let into =
            async |cleo: &mut Browser, folder: &str| -> Result<(StatusCode, String), Failure> {
                let reply = cleo
                    .send(
                        "PATCH",
                        &format!("{}/{open}", documents(acme)),
                        Some(json!({"version": 1, "folder": folder})),
                    )
                    .await?;
                Ok((reply.status, reply.code().to_owned()))
            };
        assert_eq!(
            into(&mut cleo, &specs).await?,
            into(&mut cleo, NOWHERE).await?
        );
        // A signed link judges the reader again: Bob's link opens nothing once he left the group.
        let seen = ok(&get(&mut bob, acme, &file).await?)?.clone();
        let link = seen["file"]["download_url"].as_str().ok_or("no link")?;
        assert_eq!(bob.fetch(link).await?.status, StatusCode::OK);
        site.org.remove_from_group(design, bob_id).await?;
        assert_eq!(bob.fetch(link).await?.status, StatusCode::NOT_FOUND);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_a_group_that_restricts_a_document_is_not_deleted() -> TestResult {
    each_database("doc_03_group_in_use", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        restricted(&mut ada, acme, &specs, &[design]).await?;
        let refused = ada
            .send("DELETE", &format!("/api/v1/groups/{design}"), None)
            .await?;
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert_eq!(refused.code(), "group.restricts-documents");
        // With the restriction taken away, the group goes.
        let version = version_of(&mut ada, acme, &specs).await?;
        ok(&restrict(&mut ada, acme, &specs, version, &[], false).await?)?;
        let deleted = ada
            .send("DELETE", &format!("/api/v1/groups/{design}"), None)
            .await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_n1_a_folder_with_restrictions_runs_a_fixed_number_of_statements() -> TestResult {
    each_database("perf_n1_restricted_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut cleo, _) = site
            .person_in_acme(StartingRole::TeamMember, "cleo")
            .await?;
        let folder = text_in(
            &created(&mut ada, acme, "folder", "Many", None).await?,
            "id",
        )?;
        // Fifty entries, every fifth restricted to a group Cleo is not in: she sees forty.
        for number in 0..50 {
            let kind = if number % 2 == 0 { "page" } else { "folder" };
            let name = format!("Entry {number:02}");
            let id = text_in(
                &created(&mut ada, acme, kind, &name, Some(&folder)).await?,
                "id",
            )?;
            if number % 5 == 0 {
                restricted(&mut ada, acme, &id, &[design]).await?;
            }
        }
        let of_the_folder =
            |limit: u32| format!("{}?folder={folder}&limit={limit}", documents(acme));
        let (on_five, on_forty) = five_and_forty(&mut cleo, &rig.database, of_the_folder).await?;
        assert_as_many_statements(
            on_five,
            on_forty,
            LIST_AT_MOST,
            "a folder of forty with restrictions",
        );
        let all = names_in(&mut cleo, acme, Some(&folder)).await?;
        assert_eq!(all.len(), 40, "{all:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_a_move_out_of_a_restricted_folder_needs_a_person_who_decides_roles() -> TestResult {
    each_database("doc_03_move_out", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut tom, tom_id) = site.person_in_acme(StartingRole::TeamMember, "tom").await?;
        let (mut pat, pat_id) = site
            .person_in_acme(StartingRole::ProjectLead, "pat")
            .await?;
        site.org.add_to_group(design, tom_id).await?;
        site.org.add_to_group(design, pat_id).await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let inner = text_in(
            &created(&mut ada, acme, "folder", "Inner", Some(&specs)).await?,
            "id",
        )?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Plan", Some(&specs)).await?,
            "id",
        )?;
        restricted(&mut ada, acme, &specs, &[design]).await?;
        let move_to = async |who: &mut Browser, id: &str, to: Value| -> Result<Reply, Failure> {
            let version = version_of(who, acme, id).await?;
            who.send(
                "PATCH",
                &format!("{}/{id}", documents(acme)),
                Some(json!({"version": version, "folder": to})),
            )
            .await
        };
        // Tom may change documents, not decide roles: out of the folder is refused, for a page and a
        // folder; inside it is fine.
        let out = move_to(&mut tom, &page, Value::Null).await?;
        assert_eq!(out.status, StatusCode::FORBIDDEN, "{}", out.body);
        assert_eq!(out.code(), "document.restriction-would-lift");
        let out = move_to(&mut tom, &inner, Value::Null).await?;
        assert_eq!(
            out.code(),
            "document.restriction-would-lift",
            "{}",
            out.body
        );
        ok(&move_to(&mut tom, &page, json!(inner)).await?)?;
        // Pat decides roles: the move is made and the security log says so.
        let before = rig.database.security_log_entries(0, 1000).await?.len();
        ok(&move_to(&mut pat, &page, Value::Null).await?)?;
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let lifted: Vec<_> = entries[before..]
            .iter()
            .filter(|entry| {
                entry.action.as_str() == SecurityAction::DocumentRestrictionLifted.code()
            })
            .collect();
        assert_eq!(lifted.len(), 1);
        assert_eq!(lifted[0].person, Some(pat_id));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_an_agent_reads_no_restricted_folder_kept_from_ai_and_a_persons_key_does()
-> TestResult {
    each_database("doc_03_kept_from_ai_agent", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        rig.set_organization_switch(AGENTS_ENABLED.definition().key(), true)
            .await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let handbook = text_in(
            &created(&mut ada, acme, "folder", "Handbook", None).await?,
            "id",
        )?;
        created(&mut ada, acme, "folder", "Open", None).await?;
        let version = version_of(&mut ada, acme, &handbook).await?;
        ok(&restrict(&mut ada, acme, &handbook, version, &[design], true).await?)?;
        // Ada sees both; an agent of hers, with her rights, never the folder kept from AI.
        assert_eq!(names_in(&mut ada, acme, None).await?, ["Handbook", "Open"]);
        // The agent has work in the project, so it reads there with her rights (AI-30).
        let issue =
            super::issues_site::key_of(&site.create(&mut ada, "Write the handbook").await?)?;
        let (_, secret) = an_agent_with_a_key(&mut ada, "Reader", Some(&issue)).await?;
        let mut agent = Browser::new(&app, &called());
        agent.set_header("authorization", &format!("Bearer {secret}"));
        let listed = agent.send("GET", &documents(acme), None).await?;
        let names: Vec<&str> = listed.body["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["name"].as_str())
            .collect();
        assert_eq!(names, ["Open"], "{}", listed.body);
        let hidden = agent
            .send("GET", &format!("{}/{handbook}", documents(acme)), None)
            .await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        assert_eq!(hidden.code(), "resource.not-found");
        // Ada's own access key reads as Ada, not as AI: it sees the folder.
        let made = ada
            .send(
                "POST",
                "/api/v1/access-keys",
                Some(json!({"password": super::rig::PASSWORD, "name": "Script", "choice": "see-only"})),
            )
            .await?;
        let secret = text_in(ok(&made)?, "secret")?;
        let mut script = Browser::new(&app, &called());
        script.set_header("authorization", &format!("Bearer {secret}"));
        assert_eq!(names_in(&mut script, acme, None).await?, ["Handbook", "Open"]);
        let seen = script
            .send("GET", &format!("{}/{handbook}", documents(acme)), None)
            .await?;
        assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
        Ok(())
    })
    .await
}
