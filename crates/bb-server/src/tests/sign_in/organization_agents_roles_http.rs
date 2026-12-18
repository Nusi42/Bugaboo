//! A role that an agent of the organization holds, edited, on both databases (AUTH-08, ADR-0029,
//! ADR-0025 decision 6): an edit that lets the agent do more is a giving of the role, so whoever
//! makes it must be able to give the agent all it then holds, in its projects and its groups. An
//! edit that lets it do less, and any edit of the role of a stopped agent, needs nothing more.

use bb_app::access::{Permission, StartingRole};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::http::{Browser, Reply};
use super::issues_site::{Site, ok, text_in};
use super::organization_agents_http::{asked, made, start};
use super::policy_rig::Member;

const ROLES: &str = "/api/v1/roles";
const FIELD_LEVELS: &str = "/api/v1/field-permissions";
const PEOPLE_LEVELS: &str = "/api/v1/people-visibility";

/// The role as it is stored: its permissions and its version.
async fn stored(browser: &mut Browser, role: &str) -> Result<(Vec<String>, i64), Failure> {
    let answer = ok(&browser
        .send("GET", &format!("{ROLES}/{role}"), None)
        .await?)?
    .clone();
    let permissions = answer["role"]["permissions"]
        .as_array()
        .ok_or("no permissions")?
        .iter()
        .filter_map(|permission| permission.as_str().map(str::to_owned))
        .collect();
    let version = answer["role"]["version"].as_i64().ok_or("no version")?;
    Ok((permissions, version))
}

/// Gives the role these permissions, by `browser`: the answer.
async fn with_permissions(
    browser: &mut Browser,
    role: &str,
    permissions: &[String],
) -> Result<Reply, Failure> {
    let version = stored(browser, role).await?.1;
    let body = json!({
        "name": "Team member",
        "permissions": permissions,
        "two_step": false,
        "version": version,
    });
    browser
        .send("PATCH", &format!("{ROLES}/{role}"), Some(body))
        .await
}

/// Resets the role to its starting permissions and levels, by `browser`: the answer.
async fn reset(browser: &mut Browser, role: &str) -> Result<Reply, Failure> {
    let version = stored(browser, role).await?.1;
    browser
        .send(
            "POST",
            &format!("{ROLES}/{role}/reset"),
            Some(json!({"version": version})),
        )
        .await
}

/// Sets the role's own level of a field (`table` is [`FIELD_LEVELS`]) or of a kind of people (
/// [`PEOPLE_LEVELS`]), by `browser`: the answer.
async fn level(
    browser: &mut Browser,
    table: &str,
    (role, subject, level): (&str, &str, &str),
) -> Result<Reply, Failure> {
    level_at(browser, (table, ""), (role, subject, Some(level))).await
}

/// Sets the role's level of a field in a place (`place` is the query: a project, an issue type or
/// both; empty for its own level), or takes the project's setting away (`None`), by `browser`.
async fn level_at(
    browser: &mut Browser,
    (table, place): (&str, &str),
    (role, subject, level): (&str, &str, Option<&str>),
) -> Result<Reply, Failure> {
    browser
        .send(
            "PUT",
            &format!("{table}/{role}/{subject}?{place}"),
            Some(json!({ "level": level })),
        )
        .await
}

/// The role's level of the subject in the table (with the query of a place, or its own), as the
/// administrator reads it.
async fn level_now(
    browser: &mut Browser,
    table: &str,
    role: &str,
    subject: &str,
) -> Result<String, Failure> {
    let answer = ok(&browser.send("GET", table, None).await?)?.clone();
    let row = answer["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["subject"] == subject))
        .ok_or("no row")?;
    let cell = row["cells"]
        .as_array()
        .and_then(|cells| cells.iter().find(|cell| cell["role"] == role))
        .ok_or("no cell")?;
    Ok(cell["level"].as_str().ok_or("no level")?.to_owned())
}

/// Asserts that the edit was made.
fn done(reply: &Reply) {
    assert!(reply.status.is_success(), "{} {}", reply.status, reply.body);
}

/// Asserts that the answer refuses the edit as giving too much.
fn too_much(reply: &Reply) {
    assert_eq!(reply.code(), "access.too-much", "{}", reply.body);
}

/// The permissions without one.
fn without(permissions: &[String], left_out: Permission) -> Vec<String> {
    permissions
        .iter()
        .filter(|permission| *permission != left_out.code())
        .cloned()
        .collect()
}

#[tokio::test]
async fn auth_08_a_role_of_an_agent_does_more_only_by_who_could_give_it() -> TestResult {
    each_database("auth_08_role_does_more", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let team = site.role_id(StartingRole::TeamMember);
        // The agent holds *Team member* in ACME and is in the group Design.
        let design = site.org.group("Design").await?;
        let mut in_design = asked("Designer", &team, &[&site.acme]);
        in_design["groups"] = json!([design.to_string()]);
        let agent = text_in(&made(&mut ada, in_design).await?, "id")?;
        // Room to widen: the administrator takes a permission and two levels from the role.
        let all = stored(&mut ada, &team).await?.0;
        let fewer = without(&all, Permission::Comment);
        ok(&with_permissions(&mut ada, &team, &fewer).await?)?;
        done(&level(&mut ada, FIELD_LEVELS, (&team, "title", "hidden")).await?);
        done(&level(&mut ada, PEOPLE_LEVELS, (&team, "followers", "hidden")).await?);
        // Rita leads every project and edits roles and what they see, but may not put anybody
        // into a group: she could give a person each of these edits, not the agent in Design.
        let (mut rita, rita_id) = site.person(StartingRole::ProjectLead, "rita").await?;
        let editor = site
            .org
            .role(
                "Role editor",
                &[Permission::ManageRoles, Permission::DecideWhatRolesSee],
            )
            .await?;
        let rita_member = Member {
            id: rita_id,
            session: String::new(),
        };
        site.org.give_everywhere(&rita_member, editor.id).await?;
        let before = stored(&mut ada, &team).await?;
        too_much(&with_permissions(&mut rita, &team, &all).await?);
        // Taking one away does not buy adding another.
        let mut swapped = without(&fewer, Permission::BookTime);
        swapped.push(Permission::Comment.code().to_owned());
        too_much(&with_permissions(&mut rita, &team, &swapped).await?);
        too_much(&reset(&mut rita, &team).await?);
        assert_eq!(
            stored(&mut ada, &team).await?,
            before,
            "a refused edit changes nothing"
        );
        too_much(&level(&mut rita, FIELD_LEVELS, (&team, "title", "can-see")).await?);
        too_much(&level(&mut rita, PEOPLE_LEVELS, (&team, "followers", "names")).await?);
        assert_eq!(
            level_now(&mut ada, FIELD_LEVELS, &team, "title").await?,
            "hidden"
        );
        assert_eq!(
            level_now(&mut ada, PEOPLE_LEVELS, &team, "followers").await?,
            "hidden"
        );
        // Less needs nothing more.
        let narrower = without(&fewer, Permission::BookTime);
        ok(&with_permissions(&mut rita, &team, &narrower).await?)?;
        done(&level(&mut rita, FIELD_LEVELS, (&team, "priority", "can-see")).await?);
        done(&level(&mut rita, PEOPLE_LEVELS, (&team, "authors", "role-only")).await?);
        // The administrator may give it all.
        ok(&with_permissions(&mut ada, &team, &fewer).await?)?;
        done(&level(&mut ada, FIELD_LEVELS, (&team, "title", "can-see")).await?);
        // A stopped agent never works again: its role is the people's alone.
        let stop = json!({"action": "stop", "version": 1});
        ok(&ada
            .send("PATCH", &format!("/api/v1/agents/{agent}"), Some(stop))
            .await?)?;
        ok(&with_permissions(&mut rita, &team, &all).await?)?;
        done(&level(&mut rita, PEOPLE_LEVELS, (&team, "followers", "names")).await?);
        ok(&reset(&mut rita, &team).await?)?;
        Ok::<(), Failure>(())
    })
    .await
}

#[tokio::test]
async fn auth_08_a_level_for_all_issue_types_widens_a_typed_one_only_by_who_could_give_it()
-> TestResult {
    each_database("auth_08_level_widens_typed", async |db| {
        let (rig, app) = start(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let team = site.role_id(StartingRole::TeamMember);
        let design = site.org.group("Design").await?;
        let mut in_design = asked("Designer", &team, &[&site.acme]);
        in_design["groups"] = json!([design.to_string()]);
        made(&mut ada, in_design).await?;
        let (acme, task) = (
            format!("project={}", site.acme),
            format!("issue_type={}", site.kind),
        );
        let acme_task = format!("{acme}&{task}");
        // The role may change titles, but not on tasks.
        done(
            &level_at(
                &mut ada,
                (FIELD_LEVELS, ""),
                (&team, "title", Some("can-change")),
            )
            .await?,
        );
        done(
            &level_at(
                &mut ada,
                (FIELD_LEVELS, &task),
                (&team, "title", Some("hidden")),
            )
            .await?,
        );
        // Rita decides what roles see in ACME, and could give a person there what she sets, but
        // not the agent in Design.
        let (mut rita, rita_id) = site.person(StartingRole::ProjectLead, "rita").await?;
        let editor = site
            .org
            .role("Level editor", &[Permission::DecideWhatRolesSee])
            .await?;
        let rita_member = Member {
            id: rita_id,
            session: String::new(),
        };
        site.org.give_everywhere(&rita_member, editor.id).await?;
        let tasks_in_acme = format!("{FIELD_LEVELS}?{acme_task}");
        // A level for all issue types in ACME outranks the one for tasks above it: tasks there
        // would go from hidden to seen.
        let all_types = (team.as_str(), "title", Some("can-see"));
        too_much(&level_at(&mut rita, (FIELD_LEVELS, &acme), all_types).await?);
        assert_eq!(
            level_now(&mut ada, &tasks_in_acme, &team, "title").await?,
            "hidden"
        );
        // Taking away a level for all issue types lets a wider one for tasks above show through.
        done(
            &level_at(
                &mut ada,
                (FIELD_LEVELS, ""),
                (&team, "title", Some("hidden")),
            )
            .await?,
        );
        done(
            &level_at(
                &mut ada,
                (FIELD_LEVELS, &task),
                (&team, "title", Some("can-see")),
            )
            .await?,
        );
        done(
            &level_at(
                &mut ada,
                (FIELD_LEVELS, &acme),
                (&team, "title", Some("hidden")),
            )
            .await?,
        );
        assert_eq!(
            level_now(&mut ada, &tasks_in_acme, &team, "title").await?,
            "hidden"
        );
        too_much(&level_at(&mut rita, (FIELD_LEVELS, &acme), (&team, "title", None)).await?);
        assert_eq!(
            level_now(&mut ada, &tasks_in_acme, &team, "title").await?,
            "hidden"
        );
        // The administrator may.
        done(&level_at(&mut ada, (FIELD_LEVELS, &acme), (&team, "title", None)).await?);
        assert_eq!(
            level_now(&mut ada, &tasks_in_acme, &team, "title").await?,
            "can-see"
        );
        Ok::<(), Failure>(())
    })
    .await
}
