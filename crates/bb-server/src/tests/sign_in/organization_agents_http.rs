//! Agents of the organization over HTTP and over `/mcp`, on both databases (AUTH-08, ADR-0029,
//! ADR-0025): what one holds is the evaluation of its role in its projects less what no agent
//! holds; it outlives the administrator who made it; a restriction lets it in only through a group;
//! the administrators hear before its key runs out. And several agent keys with one password
//! (AI-37).

use std::collections::BTreeSet;

use axum::Router;
use axum::http::StatusCode;
use bb_api::cookies::WRITTEN_WITH_AI_HEADER;
use bb_app::access::{Permission, StartingRole};
use bb_app::roles::{Given, Subject};
use bb_core::access::AppliesTo;
use bb_core::agent::{AgentOwner, KEY_NOTICE_DAYS};
use bb_core::id::{GroupId, RoleId};
use bb_core::run::RunKind;
use bb_core::settings::{AGENTS_ENABLED, AGENTS_OF_THE_ORGANIZATION_ENABLED, AI_APPS_ENABLED};
use bb_core::sign_in::SecurityAction;
use bb_testing::{Failure, TestDatabase, TestResult, each_database};
use serde_json::{Value, json};

use super::ai_mcp_agents::{call, failed};
use super::ai_mcp_rig::Mcp;
use super::documents_http::{created, documents};
use super::documents_restricted_http::restricted;
use super::http::{ADA_EMAIL, Browser, Reply, called, rig_and_app};
use super::issues_site::{ISSUES, PROJECTS, Site, key_of, ok, text_in, version_of};
use super::removal_http::{remove, switch_off};
use super::rig::{PASSWORD, Rig};

const ORGANIZATION_AGENTS: &str = "/api/v1/organization/agents";

/// A server where agents of the organization may work, and nothing else of agents is on.
pub(super) async fn start(db: &TestDatabase) -> Result<(Rig, Router), Failure> {
    let (rig, app) = rig_and_app(db).await?;
    rig.set_organization_switch(AGENTS_OF_THE_ORGANIZATION_ENABLED.definition().key(), true)
        .await?;
    Ok((rig, app))
}

/// What an administrator asks: an agent with this role in these projects.
pub(super) fn asked(name: &str, role: &str, projects: &[&str]) -> Value {
    json!({
        "name": name,
        "purpose": "Brings issues over from the old tracker",
        "role": role,
        "projects": projects,
    })
}

/// An agent of the organization made by `browser`, which has to be made: its answer.
pub(super) async fn made(browser: &mut Browser, body: Value) -> Result<Value, Failure> {
    Ok(ok(&browser
        .send("POST", ORGANIZATION_AGENTS, Some(body))
        .await?)?
    .clone())
}

/// A key of the agent: the answer.
async fn key(
    browser: &mut Browser,
    agent: &str,
    expires_at: Option<&str>,
) -> Result<Reply, Failure> {
    browser
        .send(
            "POST",
            &format!("/api/v1/agents/{agent}/keys"),
            Some(json!({"password": PASSWORD, "name": "Nightly", "expires_at": expires_at})),
        )
        .await
}

/// An agent called *Importer* with the role in these projects and its key: its ID and the secret.
pub(super) async fn importer(
    browser: &mut Browser,
    role: &str,
    projects: &[&str],
) -> Result<(String, String), Failure> {
    let agent = text_in(
        &made(browser, asked("Importer", role, projects)).await?,
        "id",
    )?;
    let secret = text_in(ok(&key(browser, &agent, None).await?)?, "secret")?;
    Ok((agent, secret))
}

/// A project below `parent` (none: at the top), made by `browser`: its ID.
async fn project(
    browser: &mut Browser,
    short_name: &str,
    parent: Option<&str>,
) -> Result<String, Failure> {
    let body = json!({"short_name": short_name, "name": short_name});
    let path = parent.map_or_else(
        || PROJECTS.to_owned(),
        |parent| format!("{PROJECTS}/{parent}/sub-projects"),
    );
    text_in(ok(&browser.send("POST", &path, Some(body)).await?)?, "id")
}

/// Creates an issue in the project with the key; the answer.
async fn issue_by(
    script: &mut Browser,
    site: &Site<'_>,
    project: &str,
    secret: &str,
) -> Result<Reply, Failure> {
    let path = format!("{PROJECTS}/{project}/issues");
    script
        .script("POST", &path, Some(site.new_issue("Brought over")), secret)
        .await
}

#[tokio::test]
async fn auth_08_an_agent_of_the_organization_never_holds_what_no_agent_holds() -> TestResult {
    each_database("auth_08_never_holds", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        // With the role of an administrator, the page says what it does not get.
        let role = site.role_id(StartingRole::Administrator);
        let agent = made(&mut ada, asked("Importer", &role, &[&site.acme])).await?;
        let not_given: Vec<&str> = agent["organization"]["not_given"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let wanted: Vec<&str> = StartingRole::Administrator
            .permissions()
            .iter()
            .filter(|permission| {
                !permission.agents_may_hold(AgentOwner::Organization) || !permission.keys_may_hold()
            })
            .map(|permission| permission.code())
            .collect();
        assert_eq!(
            not_given.iter().collect::<BTreeSet<_>>(),
            wanted.iter().collect::<BTreeSet<_>>()
        );
        assert!(not_given.contains(&Permission::ManageGroups.code()));
        assert!(agent["person"].is_null(), "nobody answers for it: {agent}");
        let id = text_in(&agent, "id")?;
        let secret = text_in(ok(&key(&mut ada, &id, None).await?)?, "secret")?;
        let mut script = Browser::new(&app, &called());
        // It creates and changes issues by its role.
        let mine = issue_by(&mut script, &site, &site.acme, &secret).await?;
        let mine = key_of(&mine)?;
        // Every act that takes a permission no agent holds is refused.
        let acme = format!("{PROJECTS}/{}", site.acme);
        let refused = [
            ("PATCH", acme.clone(), json!({"version": 1, "name": "Mine"})),
            ("POST", "/api/v1/groups".to_owned(), json!({"name": "Mine"})),
            (
                "POST",
                PROJECTS.to_owned(),
                json!({"short_name": "NEW", "name": "New"}),
            ),
            (
                "POST",
                "/api/v1/agents".to_owned(),
                json!({"name": "Child"}),
            ),
            (
                "POST",
                ORGANIZATION_AGENTS.to_owned(),
                asked("Child", &role, &[&site.acme]),
            ),
        ];
        for (method, path, body) in refused {
            let answer = script.script(method, &path, Some(body), &secret).await?;
            assert_eq!(
                answer.status,
                StatusCode::FORBIDDEN,
                "{method} {path}: {}",
                answer.body
            );
        }
        // It never changes a field that holds people.
        let path = format!("{ISSUES}/{mine}");
        let version = version_of(&mut ada, &mine).await?;
        let ada_id = rig.person_id(ADA_EMAIL).await?.to_string();
        let assigned = script
            .script(
                "PATCH",
                &path,
                Some(json!({"version": version, "assigned_to": [ada_id]})),
                &secret,
            )
            .await?;
        assert_eq!(assigned.status, StatusCode::FORBIDDEN, "{}", assigned.body);
        // Nobody hands it an issue: it has no person whose work it does.
        rig.turn_ai_apps_and_agents_on().await?;
        let handed = ada
            .send(
                "POST",
                "/api/v1/hand-overs",
                Some(json!({"agent": id, "issues": [mine], "note": "Please"})),
            )
            .await?;
        assert_eq!(handed.status, StatusCode::NOT_FOUND, "{}", handed.body);
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_it_counts_only_in_its_projects() -> TestResult {
    each_database("auth_08_only_its_projects", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let below = project(&mut ada, "BELOW", Some(&site.acme)).await?;
        let other = project(&mut ada, "OTHER", None).await?;
        let role = site.role_id(StartingRole::TeamMember);
        let (agent, secret) = importer(&mut ada, &role, &[&site.acme]).await?;
        let mut script = Browser::new(&app, &called());
        for (place, status) in [
            (&site.acme, StatusCode::OK),
            (&below, StatusCode::OK),
            (&other, StatusCode::NOT_FOUND),
        ] {
            let answer = issue_by(&mut script, &site, place, &secret).await?;
            assert_eq!(answer.status, status, "{}", answer.body);
        }
        // The top of the tree it sees holds its project and not the other one.
        let listed = script.script("GET", PROJECTS, None, &secret).await?;
        assert_eq!(ok(&listed)?["items"].as_array().map(Vec::len), Some(1));
        // The administrator moves it: from its next request it counts there and nowhere else.
        let mut moved = asked("Importer", &role, &[&other]);
        moved["version"] = json!(1);
        let path = format!("{ORGANIZATION_AGENTS}/{agent}");
        let changed = ada.send("PUT", &path, Some(moved.clone())).await?;
        assert_eq!(ok(&changed)?["version"], 2, "{}", changed.body);
        let gone = issue_by(&mut script, &site, &site.acme, &secret).await?;
        assert_eq!(gone.status, StatusCode::NOT_FOUND, "{}", gone.body);
        ok(&issue_by(&mut script, &site, &other, &secret).await?)?;
        // A change on the version before it is refused.
        let late = ada.send("PUT", &path, Some(moved)).await?;
        assert_eq!(late.code(), "edit.version-changed", "{}", late.body);
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_it_keeps_working_when_its_maker_leaves() -> TestResult {
    each_database("auth_08_maker_leaves", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut max, max_id) = site
            .person_called(StartingRole::Administrator, "max", "Max Maker")
            .await?;
        let role = site.role_id(StartingRole::TeamMember);
        let (agent, secret) = importer(&mut max, &role, &[&site.acme]).await?;
        let mut script = Browser::new(&app, &called());
        let before = key_of(&issue_by(&mut script, &site, &site.acme, &secret).await?)?;
        switch_off(&mut ada, max_id).await?;
        ok(&issue_by(&mut script, &site, &site.acme, &secret).await?)?;
        let done = remove(&mut ada, max_id, json!({})).await?;
        assert_eq!(done["status"], 204, "{done}");
        rig.run_jobs().await?;
        ok(&issue_by(&mut script, &site, &site.acme, &secret).await?)?;
        // The page says who made it as it says it of every removed person.
        let page = ada
            .send("GET", &format!("/api/v1/agents/{agent}"), None)
            .await?;
        let organization = &ok(&page)?["organization"];
        assert_eq!(organization["maker"]["shown"], "former", "{organization}");
        assert!(
            !page.body.to_string().contains("Max Maker"),
            "{}",
            page.body
        );
        // The history names the agent of the organization and no person.
        let history = ada
            .send("GET", &format!("{ISSUES}/{before}/history"), None)
            .await?;
        let row = &ok(&history)?["items"][0];
        assert_eq!(row["agent"]["name"], "Importer", "{row}");
        assert!(row["by"].is_null(), "{row}");
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_nobody_gives_it_a_role_they_could_not_give_a_person() -> TestResult {
    each_database("auth_08_no_escalation", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (_, importer_key) = {
            let role = site.role_id(StartingRole::TeamMember);
            importer(&mut ada, &role, &[&site.acme]).await?
        };
        // Sam may change the settings of the organization, and is a viewer in ACME.
        let settings = site
            .org
            .role(
                "Settings",
                &[
                    Permission::ChangeOrganizationSettings,
                    Permission::SeeProjects,
                ],
            )
            .await?;
        let (mut sam, sam_id) = site.person_in_acme(StartingRole::Viewer, "sam").await?;
        let sam_member = super::policy_rig::Member {
            id: sam_id,
            session: String::new(),
        };
        site.org.give_everywhere(&sam_member, settings.id).await?;
        let lead = site.role_id(StartingRole::ProjectLead);
        let viewer = settings.id.to_string();
        let too_much = sam
            .send(
                "POST",
                ORGANIZATION_AGENTS,
                Some(asked("Helper", &lead, &[&site.acme])),
            )
            .await?;
        assert_eq!(too_much.code(), "access.too-much", "{}", too_much.body);
        // What Sam holds, Sam gives.
        let helper = made(&mut sam, asked("Helper", &viewer, &[&site.acme])).await?;
        let helper = text_in(&helper, "id")?;
        ok(&key(&mut sam, &helper, None).await?)?;
        // Nor by changing one, nor by making a key of one that does more than Sam could give.
        let mut more = asked("Helper", &lead, &[&site.acme]);
        more["version"] = json!(1);
        let path = format!("{ORGANIZATION_AGENTS}/{helper}");
        let more = sam.send("PUT", &path, Some(more)).await?;
        assert_eq!(more.code(), "access.too-much", "{}", more.body);
        let listed = sam.send("GET", ORGANIZATION_AGENTS, None).await?;
        let strong = ok(&listed)?["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["name"] == "Importer"))
            .and_then(|item| item["id"].as_str())
            .ok_or("no Importer")?
            .to_owned();
        let stolen = key(&mut sam, &strong, None).await?;
        assert_eq!(stolen.code(), "access.too-much", "{}", stolen.body);
        // A group is given like to a person: it needs *Manage groups*.
        let design = site.org.group("Design").await?;
        let mut grouped = asked("Third", &viewer, &[&site.acme]);
        grouped["groups"] = json!([design.to_string()]);
        let grouped = sam.send("POST", ORGANIZATION_AGENTS, Some(grouped)).await?;
        assert_eq!(grouped.status, StatusCode::FORBIDDEN, "{}", grouped.body);
        // An agent in a group gives that group to whoever holds its key, and a wider role or more
        // projects let it do more there: both need *Manage groups* and the right to give the
        // group's rows, which Sam, who is not in Design, does not have.
        let mut in_design = asked("Designer", &viewer, &[&site.acme]);
        in_design["groups"] = json!([design.to_string()]);
        let in_design = text_in(&made(&mut ada, in_design).await?, "id")?;
        let keyed = key(&mut sam, &in_design, None).await?;
        assert_eq!(keyed.code(), "access.too-much", "{}", keyed.body);
        let mut wider = asked(
            "Designer",
            &site.role_id(StartingRole::Viewer),
            &[&site.acme],
        );
        wider["groups"] = json!([design.to_string()]);
        wider["version"] = json!(1);
        let wider = sam
            .send(
                "PUT",
                &format!("{ORGANIZATION_AGENTS}/{in_design}"),
                Some(wider),
            )
            .await?;
        assert_eq!(wider.status, StatusCode::FORBIDDEN, "{}", wider.body);
        let designer = Designer {
            id: &in_design,
            design,
            role: settings.id,
        };
        manage_groups_alone_does_not_do(&site, &mut ada, &designer).await?;
        // Without the settings of the organization, nobody makes one, not even a project lead.
        let (mut lea, _) = site
            .person_in_acme(StartingRole::ProjectLead, "lea")
            .await?;
        let none = lea
            .send(
                "POST",
                ORGANIZATION_AGENTS,
                Some(asked("Fourth", &viewer, &[&site.acme])),
            )
            .await?;
        assert_eq!(none.status, StatusCode::FORBIDDEN, "{}", none.body);
        // The agent itself still works.
        let mut script = Browser::new(&app, &called());
        ok(&issue_by(&mut script, &site, &site.acme, &importer_key).await?)?;
        Ok::<(), Failure>(())
    })
    .await
}

/// An agent of the organization in a group, made by the administrator.
struct Designer<'a> {
    id: &'a str,
    design: GroupId,
    role: RoleId,
}

/// *Manage groups* alone does not do: whoever also cannot give a row of the agent's group makes no
/// key of it, does not let it work again and gives it no more projects.
async fn manage_groups_alone_does_not_do(
    site: &Site<'_>,
    ada: &mut Browser,
    designer: &Designer<'_>,
) -> Result<(), Failure> {
    // Design now gives the project lead's role in ACME, which Gus, who holds the agent's role
    // everywhere and *Manage groups*, cannot give.
    let design_lead = site
        .org
        .assign(
            &site.org.admin,
            Subject::Group(designer.design),
            Given::Role(site.role_id(StartingRole::ProjectLead).parse()?),
            Some(site.acme.parse()?),
            AppliesTo::ProjectAndSubProjects,
        )
        .await;
    design_lead.map_err(|error| error.to_string())?;
    let grouper = site
        .org
        .role("Grouper", &[Permission::ManageGroups])
        .await?;
    let (mut gus, gus_id) = site.person_in_acme(StartingRole::Viewer, "gus").await?;
    let gus_member = super::policy_rig::Member {
        id: gus_id,
        session: String::new(),
    };
    site.org.give_everywhere(&gus_member, designer.role).await?;
    site.org.give_everywhere(&gus_member, grouper.id).await?;
    let keyed = key(&mut gus, designer.id, None).await?;
    assert_eq!(keyed.code(), "access.too-much", "{}", keyed.body);
    let agent_path = format!("/api/v1/agents/{}", designer.id);
    let paused = json!({"action": "pause", "version": 1});
    ok(&ada.send("PATCH", &agent_path, Some(paused)).await?)?;
    let resumed = json!({"action": "resume", "version": 2});
    let resumed = gus.send("PATCH", &agent_path, Some(resumed)).await?;
    assert_eq!(resumed.code(), "access.too-much", "{}", resumed.body);
    let elsewhere = project(ada, "ELSE", None).await?;
    let mut wider = asked(
        "Designer",
        &designer.role.to_string(),
        &[&site.acme, &elsewhere],
    );
    wider["groups"] = json!([designer.design.to_string()]);
    wider["version"] = json!(2);
    let path = format!("{ORGANIZATION_AGENTS}/{}", designer.id);
    let refused = gus.send("PUT", &path, Some(wider)).await?;
    assert_eq!(refused.code(), "access.too-much", "{}", refused.body);
    Ok(())
}

/// The kinds of the notifications `browser` has.
async fn kinds(browser: &mut Browser) -> Result<Vec<String>, Failure> {
    let listed = browser.send("GET", "/api/v1/notifications", None).await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["kind"].as_str().map(str::to_owned))
        .collect())
}

#[tokio::test]
async fn auth_08_administrators_hear_before_a_key_runs_out() -> TestResult {
    const NOTICE: &str = "agent-key-runs-out-soon";
    const DAY: i64 = 24 * 3600;
    each_database("auth_08_key_notice", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut tess, _) = site.person(StartingRole::TeamMember, "tess").await?;
        let role = site.role_id(StartingRole::TeamMember);
        let agent = made(&mut ada, asked("Importer", &role, &[&site.acme])).await?;
        let agent = text_in(&agent, "id")?;
        let end = rig.clock_now() + bb_core::time::days(KEY_NOTICE_DAYS + 10);
        let created = key(&mut ada, &agent, Some(&end.to_string())).await?;
        ok(&created)?;
        // A key that is deleted before its notice says nothing.
        let spare = key(&mut ada, &agent, Some(&end.to_string())).await?;
        let spare = text_in(&ok(&spare)?["key"], "id")?;
        let deleted = ada
            .send(
                "DELETE",
                &format!("/api/v1/agents/{agent}/keys/{spare}"),
                None,
            )
            .await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        rig.clock.advance(9 * DAY);
        rig.run_jobs().await?;
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        assert!(!kinds(&mut ada).await?.contains(&NOTICE.to_owned()));
        rig.clock.advance(DAY + 60);
        rig.run_jobs().await?;
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let heard = kinds(&mut ada).await?;
        assert_eq!(
            heard.iter().filter(|kind| *kind == NOTICE).count(),
            1,
            "{heard:?}"
        );
        // Nobody but the administrators hears it.
        drop(tess.send("GET", "/api/v1/notifications", None).await?);
        let mut tess = Browser::signed_in_as(&app, "tess@example.test").await?;
        assert!(!kinds(&mut tess).await?.contains(&NOTICE.to_owned()));
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_a_restricted_document_is_seen_only_through_its_group() -> TestResult {
    each_database("auth_08_restricted_document", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        // The role of the group never counts for an agent, whatever it gives.
        let role = site.role_id(StartingRole::TeamMember);
        let (agent, secret) = importer(&mut ada, &role, &[&site.acme]).await?;
        let page = created(&mut ada, &site.acme, "page", "Salaries", None).await?;
        let page = text_in(&page, "id")?;
        restricted(&mut ada, &site.acme, &page, &[design]).await?;
        let mut script = Browser::new(&app, &called());
        let path = format!("{}/{page}", documents(&site.acme));
        let hidden = script.script("GET", &path, None, &secret).await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        let mut grouped = asked("Importer", &role, &[&site.acme]);
        grouped["groups"] = json!([design.to_string()]);
        grouped["version"] = json!(1);
        let put = format!("{ORGANIZATION_AGENTS}/{agent}");
        let changed = ada.send("PUT", &put, Some(grouped.clone())).await?;
        assert_eq!(
            ok(&changed)?["organization"]["groups"][0]["name"],
            "Design",
            "{}",
            changed.body
        );
        ok(&script.script("GET", &path, None, &secret).await?)?;
        grouped["groups"] = json!([]);
        grouped["version"] = json!(2);
        ok(&ada.send("PUT", &put, Some(grouped)).await?)?;
        let hidden = script.script("GET", &path, None, &secret).await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_each_act_is_recorded_without_a_person_and_a_text_is_marked_only_when_told()
-> TestResult {
    each_database("auth_08_recorded", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let role = site.role_id(StartingRole::TeamMember);
        let before = rig.database.security_log_entries(0, 1000).await?.len();
        let (agent, secret) = importer(&mut ada, &role, &[&site.acme]).await?;
        let mut script = Browser::new(&app, &called());
        let issue = key_of(&issue_by(&mut script, &site, &site.acme, &secret).await?)?;
        let comments = format!("{ISSUES}/{issue}/comments");
        let body = json!({"text": "From the old tracker."});
        let plain = script
            .script("POST", &comments, Some(body.clone()), &secret)
            .await?;
        assert!(ok(&plain)?["written_by"].is_null(), "{}", plain.body);
        assert_eq!(plain.body["author"]["name"], "Importer", "{}", plain.body);
        script.set_header(WRITTEN_WITH_AI_HEADER, "1");
        let marked = script
            .script("POST", &comments, Some(body), &secret)
            .await?;
        assert_eq!(
            ok(&marked)?["written_by"]["kind"],
            "agent",
            "{}",
            marked.body
        );
        // The same word of a person changes nothing.
        ada.set_header(WRITTEN_WITH_AI_HEADER, "1");
        let person = ada
            .send("POST", &comments, Some(json!({"text": "Mine."})))
            .await?;
        assert!(ok(&person)?["written_by"].is_null(), "{}", person.body);
        // It follows nothing, also what it reported and commented on.
        let followers = ada
            .send("GET", &format!("{ISSUES}/{issue}/followers"), None)
            .await?;
        assert!(
            !followers.body.to_string().contains(&agent),
            "{}",
            followers.body
        );
        // The security log names the administrator for what they did.
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let ada_id = rig.person_id(ADA_EMAIL).await?;
        for action in [
            SecurityAction::OrganizationAgentCreated,
            SecurityAction::AccessKeyCreated,
        ] {
            let found: Vec<_> = entries[before..]
                .iter()
                .filter(|entry| entry.action.as_str() == action.code())
                .collect();
            assert_eq!(found.len(), 1, "{action:?}");
            assert_eq!(found[0].person, Some(ada_id), "{action:?}");
        }
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_a_session_of_its_program_is_one_run_that_an_administrator_undoes() -> TestResult {
    each_database("auth_08_one_run", async |db| {
        let (rig, app) = Mcp::start(db).await?;
        rig.set_organization_switch(AGENTS_OF_THE_ORGANIZATION_ENABLED.definition().key(), true)
            .await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let role = site.role_id(StartingRole::TeamMember);
        let (_, secret) = importer(&mut ada, &role, &[&site.acme]).await?;
        let issue = key_of(&site.create(&mut ada, "Old title").await?)?;
        let mcp = Mcp::new(&app);
        for (version, title) in [(1, "Second title"), (2, "Third title")] {
            let answer = call(
                &mcp,
                &secret,
                "update_issue",
                json!({"issue": issue, "version": version, "title": title}),
            )
            .await?;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.json);
            assert!(!failed(&answer), "{}", answer.json);
        }
        // It is offered nothing that belongs to handed over work or to the time of a person.
        let listed = mcp
            .post(
                Some(&secret),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            )
            .await?;
        let names = listed.json["result"]["tools"].to_string();
        for tool in ["\"take\"", "\"report\"", "\"ask\"", "\"log_time\""] {
            assert!(!names.contains(tool), "{tool} is offered");
        }
        let runs = rig.database.runs_with_events(RunKind::AppSession).await?;
        assert_eq!(runs.len(), 1, "one run for the session");
        let run = runs[0].0;
        let path = format!("/api/v1/runs/{run}/undo");
        // Another person does not know the run.
        let (mut tess, _) = site.person(StartingRole::TeamMember, "tess").await?;
        let unknown = tess.send("GET", &path, None).await?;
        assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.body);
        let preview = ada.send("GET", &path, None).await?;
        let version = text_in(ok(&preview)?, "preview_version")?;
        let undone = ada
            .send("POST", &path, Some(json!({"preview_version": version})))
            .await?;
        ok(&undone)?;
        let after = ada.send("GET", &format!("{ISSUES}/{issue}"), None).await?;
        assert_eq!(ok(&after)?["issue"]["title"], "Old title", "{}", after.body);
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_the_limit_of_changes_a_minute_pauses_it_and_the_administrators_hear() -> TestResult
{
    each_database("auth_08_limit", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let role = site.role_id(StartingRole::TeamMember);
        let mut slow = asked("Importer", &role, &[&site.acme]);
        slow["changes_a_minute"] = json!(2);
        let agent = text_in(&made(&mut ada, slow).await?, "id")?;
        let secret = text_in(ok(&key(&mut ada, &agent, None).await?)?, "secret")?;
        let mut script = Browser::new(&app, &called());
        for _ in 0..2 {
            ok(&issue_by(&mut script, &site, &site.acme, &secret).await?)?;
        }
        let third = issue_by(&mut script, &site, &site.acme, &secret).await?;
        assert_eq!(third.code(), "agent.limit-reached", "{}", third.body);
        let page = ada
            .send("GET", &format!("/api/v1/agents/{agent}"), None)
            .await?;
        assert_eq!(ok(&page)?["state"], "paused", "{}", page.body);
        rig.run_jobs().await?;
        let heard = kinds(&mut ada).await?;
        assert!(
            heard.contains(&"organization-agent-paused".to_owned()),
            "{heard:?}"
        );
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn ai_37_several_agent_keys_are_approved_with_one_password_and_logged_one_by_one()
-> TestResult {
    each_database("ai_37_several_keys", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let switches: [&str; 2] = [
            AI_APPS_ENABLED.definition().key(),
            AGENTS_ENABLED.definition().key(),
        ];
        for switch in switches {
            rig.set_organization_switch(switch, true).await?;
        }
        let (site, _ada) = Site::start(&rig, &app).await?;
        let (mut tess, tess_id) = site.person(StartingRole::TeamMember, "tess").await?;
        let (mut olga, _) = site.person(StartingRole::TeamMember, "olga").await?;
        let mut agents = Vec::new();
        for name in ["Planner", "Builder", "Checker"] {
            let made = tess
                .send("POST", "/api/v1/agents", Some(json!({"name": name})))
                .await?;
            agents.push(text_in(ok(&made)?, "id")?);
        }
        let foreign = olga
            .send("POST", "/api/v1/agents", Some(json!({"name": "Hers"})))
            .await?;
        let foreign = text_in(ok(&foreign)?, "id")?;
        let before = rig.database.security_log_entries(0, 1000).await?.len();
        let body = |password: &str, agents: &[&str]| {
            let rows: Vec<Value> = agents.iter().map(|id| json!({"agent": id})).collect();
            json!({"password": password, "agents": rows})
        };
        let all: Vec<&str> = agents.iter().map(String::as_str).collect();
        let path = "/api/v1/agents/keys";
        let wrong = tess.send("POST", path, Some(body("wrong", &all))).await?;
        assert_eq!(wrong.code(), "auth.wrong-credentials", "{}", wrong.body);
        // One that is not the person's, and none is made.
        let mixed = tess
            .send("POST", path, Some(body(PASSWORD, &[all[0], &foreign])))
            .await?;
        assert_eq!(mixed.status, StatusCode::NOT_FOUND, "{}", mixed.body);
        let made = tess.send("POST", path, Some(body(PASSWORD, &all))).await?;
        let items = ok(&made)?["items"].as_array().ok_or("no items")?.clone();
        assert_eq!(items.len(), 3, "{}", made.body);
        let mut script = Browser::new(&app, &called());
        for (item, agent) in items.iter().zip(&agents) {
            assert_eq!(item["agent"], json!(agent));
            let secret = text_in(&item["key"], "secret")?;
            let own = script
                .script("GET", &format!("/api/v1/agents/{agent}"), None, &secret)
                .await?;
            assert_eq!(ok(&own)?["id"], json!(agent));
        }
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let mut subjects: Vec<String> = entries[before..]
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::AccessKeyCreated.code())
            .inspect(|entry| assert_eq!(entry.person, Some(tess_id)))
            .filter_map(|entry| entry.subject.as_ref().map(|subject| subject.id.to_string()))
            .collect();
        subjects.sort();
        subjects.dedup();
        assert_eq!(subjects.len(), 3, "each key has an entry of its own");
        Ok::<(), Failure>(())
    })
    .await
}
