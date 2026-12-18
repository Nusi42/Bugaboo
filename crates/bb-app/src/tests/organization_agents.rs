//! Agents of the organization (AUTH-08, ADR-0029): an administrator makes one with a role in some
//! projects; it acts in no person's name, holds never what no agent holds, and nobody gives it more
//! than they could give to a person. The flows over HTTP on both databases are in `bb-server`.

use std::collections::BTreeMap;

use bb_core::ErrorCode;
use bb_core::access::AppliesTo;
use bb_core::agent::{AgentState, MOST_PROJECTS_OF_AN_AGENT};
use bb_core::event::{Actor, Channel, RecordKind};
use bb_core::id::{AgentId, IssueId, ProjectId, RoleId, UserId};
use bb_core::settings::{AGENTS_OF_THE_ORGANIZATION_ENABLED, Scope, SettingValue};
use bb_core::sign_in::SecurityAction;
use bb_policy::{Permission, StartingRole};
use serde_json::json;

use super::agents::{an_agent, key_of, list, refused};
use super::scenarios::{Added, a_project, measured, text, token};
use super::scenarios_issues::an_issue;
use super::several_agents::{row, several};
use super::workflows_rules::{member, starting_role};
use super::world::{Outcome, PASSWORD, World};
use crate::agents::{
    AgentAction, AgentKeyWanted, AgentView, ChangeAgent, ChangeAgentOfTheOrganization,
    CreateAgentOfTheOrganization, CreateKeysOfAgents, WantedAgent, change_agent,
    change_agent_of_the_organization, create_agent_of_the_organization, create_keys_of_agents,
    create_several_agents,
};
use crate::auth::{AppError, RequestInfo, Started, entity};
use crate::issues::{ChangeIssue, ChangedIssue, change_issue};
use crate::people::{CreateGroup, create_group};
use crate::projects::projects;
use crate::roles::{
    AssignRole, CreateRole, DeleteRole, Given, Subject, assign_role, create_role, delete_role,
};

/// Lets agents of the organization work: the switch starts off.
fn switch_on(world: &World) {
    super::fake_settings::put(
        &mut world.store.lock().state,
        Scope::Organization,
        AGENTS_OF_THE_ORGANIZATION_ENABLED.definition().key(),
        &SettingValue::Bool(true),
    );
}

/// What an administrator asks: an agent of this name with the role in these projects.
fn wanted(name: &str, role: RoleId, projects: &[ProjectId]) -> WantedAgent {
    WantedAgent {
        name: name.to_owned(),
        purpose: "Brings issues over from the old tracker".to_owned(),
        role,
        projects: projects.to_vec(),
        groups: Vec::new(),
        changes_a_minute: None,
        changes_of_an_import: None,
    }
}

async fn made(world: &World, session: &str, wanted: WantedAgent) -> Result<AgentView, AppError> {
    Ok(create_agent_of_the_organization(
        &world.ctx(),
        CreateAgentOfTheOrganization {
            session_token: session.to_owned(),
            wanted,
        },
    )
    .await?
    .into_value())
}

async fn changed(
    world: &World,
    session: &str,
    agent: &AgentView,
    wanted: WantedAgent,
) -> Result<AgentView, AppError> {
    Ok(change_agent_of_the_organization(
        &world.ctx(),
        ChangeAgentOfTheOrganization {
            session_token: session.to_owned(),
            id: agent.id,
            wanted,
            version: agent.version,
        },
    )
    .await?
    .into_value())
}

/// A world with the project WEB and the agent *Importer*, a team member there, with its key.
struct Importing {
    world: World,
    web: ProjectId,
    importer: AgentView,
    key: String,
}

async fn an_importer() -> Result<Importing, String> {
    let world = World::new().await?;
    switch_on(&world);
    let web = a_project(&world, "WEB").await?;
    let role = starting_role(&world, StartingRole::TeamMember).await?;
    let importer = made(&world, &token(&world), wanted("Importer", role, &[web]))
        .await
        .map_err(text)?;
    let key = key_of(&world, &token(&world), importer.id)
        .await
        .map_err(text)?;
    Ok(Importing {
        world,
        web,
        importer,
        key,
    })
}

/// Gives the issue a new title as whoever comes with the secret.
async fn retitled(
    world: &World,
    info: RequestInfo,
    secret: &str,
    issue: IssueId,
    (title, version): (&str, i64),
) -> Result<(), AppError> {
    change_issue::<_, ChangedIssue>(
        &world.services.ctx(info),
        ChangeIssue {
            session_token: secret.to_owned(),
            issue: issue.to_string(),
            version,
            issue_type: None,
            title: Some(title.to_owned()),
            status: None,
            priority: None,
            start_date: None,
            due_date: None,
            estimated_time: None,
            time_left: None,
            assigned_to: None,
            fields: BTreeMap::default(),
            found_in_release: None,
            planned_for_release: None,
            asked_by: crate::issues::AskedBy::Person,
        },
    )
    .await
    .map(|_| ())
}

/// A person who may change the settings of the organization and see projects, and nothing more.
async fn a_settings_person(world: &World) -> Result<Started, AppError> {
    let person = world.person("settings@example.test").await?;
    let settings = [
        Permission::ChangeOrganizationSettings,
        Permission::SeeProjects,
    ];
    given_everywhere(
        world,
        Subject::Person(person.person.id),
        "Settings",
        &settings,
    )
    .await?;
    Ok(person)
}

/// A new role with these permissions, given by the administrator to the subject for the whole
/// organization.
async fn given_everywhere(
    world: &World,
    subject: Subject,
    name: &str,
    permissions: &[Permission],
) -> Result<RoleId, AppError> {
    let role = create_role(
        &world.ctx(),
        CreateRole {
            session_token: token(world),
            name: name.to_owned(),
            permissions: permissions.to_vec(),
            two_step: false,
        },
    )
    .await?
    .into_value()
    .id;
    assign_role(
        &world.ctx(),
        AssignRole {
            session_token: token(world),
            subject,
            given: Given::Role(role),
            project: None,
            applies_to: AppliesTo::Organization,
        },
    )
    .await?;
    Ok(role)
}

#[tokio::test]
async fn auth_08_it_works_by_its_role_and_its_events_name_no_person() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let other = a_project(world, "OTHER").await?;
    let (here, there) = (
        an_issue(world, given.web).await?,
        an_issue(world, other).await?,
    );
    let info = RequestInfo::default;
    retitled(world, info(), &given.key, here, ("Brought over", 1)).await?;
    let last = world
        .store
        .lock()
        .events
        .last()
        .cloned()
        .ok_or("no event")?;
    assert_eq!(
        last.actor,
        Actor::Agent {
            agent: given.importer.id,
            person: None
        }
    );
    assert_eq!(last.channel, Channel::Api, "nobody said that AI wrote it");
    // The program says that AI wrote it, and only then is it marked.
    let told = RequestInfo {
        ai_wrote: true,
        ..info()
    };
    retitled(world, told, &given.key, here, ("Better", 2)).await?;
    let last = world
        .store
        .lock()
        .events
        .last()
        .cloned()
        .ok_or("no event")?;
    assert_eq!(last.channel, Channel::AiProgram);
    // The role does not count in another project: the issue is not there.
    let error = retitled(world, info(), &given.key, there, ("No", 1)).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::NotFound));
    let seen = projects(&world.ctx(), list(&given.key)).await?.into_value();
    let names: Vec<&str> = seen.items.iter().map(|p| p.short_name.as_str()).collect();
    assert_eq!(names, ["WEB"]);
    Ok(())
}

#[tokio::test]
async fn auth_08_its_own_switch_lets_it_work_and_the_switch_agents_does_not_count() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    // *Agents* is off in this world, and the agent works.
    assert!(projects(&world.ctx(), list(&given.key)).await.is_ok());
    super::fake_settings::put(
        &mut world.store.lock().state,
        Scope::Organization,
        AGENTS_OF_THE_ORGANIZATION_ENABLED.definition().key(),
        &SettingValue::Bool(false),
    );
    let error = projects(&world.ctx(), list(&given.key)).await.err();
    assert!(error.is_some_and(|error| refused(&error, ErrorCode::NotSignedIn)));
    Ok(())
}

#[tokio::test]
async fn auth_08_an_administrator_pauses_resumes_and_stops_it() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let to = |action, version| ChangeAgent {
        session_token: token(world),
        id: given.importer.id,
        action,
        version,
    };
    change_agent(&world.ctx(), to(AgentAction::Pause, 1)).await?;
    assert!(projects(&world.ctx(), list(&given.key)).await.is_err());
    change_agent(&world.ctx(), to(AgentAction::Resume, 2)).await?;
    assert!(projects(&world.ctx(), list(&given.key)).await.is_ok());
    // Pausing and resuming are written with who did it, and neither is a stop.
    let logged: Vec<(SecurityAction, Option<UserId>)> = world
        .store
        .lock()
        .log
        .iter()
        .filter(|entry| {
            entry.subject.as_ref().map(|subject| subject.id) == Some(given.importer.id.into())
        })
        .map(|entry| (entry.action, entry.person))
        .collect();
    let admin = Some(world.admin.person.id);
    assert_eq!(
        logged,
        vec![
            (SecurityAction::OrganizationAgentCreated, admin),
            (SecurityAction::OrganizationAgentPaused, admin),
            (SecurityAction::OrganizationAgentResumed, admin),
        ]
    );
    // A team member may do none of it: the agent is not there for them.
    let team = member(
        world,
        "team@example.test",
        StartingRole::TeamMember,
        given.web,
    )
    .await?;
    let error = change_agent(
        &world.ctx(),
        ChangeAgent {
            session_token: team.session_token.clone(),
            ..to(AgentAction::Pause, 3)
        },
    )
    .await;
    assert!(refused(&error.unwrap_err(), ErrorCode::NotFound));
    // Whoever may pause it, but could not give its role, does not let it work again.
    let settings = a_settings_person(world).await?;
    let by_settings = |action, version| ChangeAgent {
        session_token: settings.session_token.clone(),
        ..to(action, version)
    };
    change_agent(&world.ctx(), by_settings(AgentAction::Pause, 3)).await?;
    let error = change_agent(&world.ctx(), by_settings(AgentAction::Resume, 4)).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    let stopped = change_agent(&world.ctx(), to(AgentAction::Stop, 4))
        .await?
        .into_value();
    assert_eq!(stopped.state, AgentState::Stopped);
    assert!(projects(&world.ctx(), list(&given.key)).await.is_err());
    // Nothing of a stopped agent is changed any more.
    let role = starting_role(world, StartingRole::Viewer).await?;
    let error = changed(
        world,
        &token(world),
        &stopped,
        wanted("Importer", role, &[given.web]),
    )
    .await;
    assert!(refused(&error.unwrap_err(), ErrorCode::InvalidRequest));
    Ok(())
}

#[tokio::test]
async fn auth_08_whoever_may_not_give_the_role_makes_neither_the_agent_nor_a_key() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let settings = a_settings_person(world).await?;
    let session = &settings.session_token;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let error = made(world, session, wanted("Second", role, &[given.web])).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    // The key of an agent with that role would let its holder do what they may not give.
    let error = key_of(world, session, given.importer.id).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    // Changing only its name needs no right to give its role: nothing is given.
    let renamed = changed(
        world,
        session,
        &given.importer,
        wanted("Importer 2", role, &[given.web]),
    )
    .await?;
    assert_eq!(renamed.name, "Importer 2");
    // One more project is.
    let other = a_project(world, "OTHER").await?;
    let error = changed(
        world,
        session,
        &renamed,
        wanted("Importer 2", role, &[given.web, other]),
    )
    .await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    Ok(())
}

#[tokio::test]
async fn auth_08_what_it_is_asked_to_be_is_checked() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let admin = token(world);
    let role = starting_role(world, StartingRole::Viewer).await?;
    let nowhere = made(world, &admin, wanted("Second", role, &[])).await;
    assert!(refused(&nowhere.unwrap_err(), ErrorCode::InvalidRequest));
    let many: Vec<ProjectId> = (0..=MOST_PROJECTS_OF_AN_AGENT)
        .map(|_| ProjectId::generate(&mut world.ctx().ids()))
        .collect::<Result<_, _>>()?;
    let too_many = made(world, &admin, wanted("Second", role, &many)).await;
    assert!(refused(&too_many.unwrap_err(), ErrorCode::InvalidRequest));
    let unknown = made(world, &admin, wanted("Second", role, &many[..1])).await;
    assert!(refused(&unknown.unwrap_err(), ErrorCode::NotFound));
    let taken = made(world, &admin, wanted("Importer", role, &[given.web])).await;
    assert!(refused(&taken.unwrap_err(), ErrorCode::NameTaken));
    let mut never = wanted("Second", role, &[given.web]);
    never.changes_of_an_import = Some(0);
    let never = made(world, &admin, never).await;
    assert!(refused(&never.unwrap_err(), ErrorCode::InvalidRequest));
    // A team member makes none.
    let team = member(
        world,
        "team@example.test",
        StartingRole::TeamMember,
        given.web,
    )
    .await?;
    let error = made(
        world,
        &team.session_token,
        wanted("Second", role, &[given.web]),
    )
    .await;
    assert!(refused(&error.unwrap_err(), ErrorCode::Forbidden));
    Ok(())
}

#[tokio::test]
async fn auth_08_a_role_an_agent_has_is_deleted_only_with_one_in_its_place() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let viewer = starting_role(world, StartingRole::Viewer).await?;
    let delete = |replacement| DeleteRole {
        session_token: token(world),
        role,
        replacement,
    };
    let error = delete_role(&world.ctx(), delete(None)).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::RoleInUse));
    delete_role(&world.ctx(), delete(Some(viewer))).await?;
    let held = world.store.lock().state.agents[0].role;
    assert_eq!(held, Some(viewer));
    Ok(())
}

/// The replacement of a deleted role is what an agent in a group holds there afterwards: only
/// somebody who could put it into its groups deletes the role, as for a key or a resume.
#[tokio::test]
async fn auth_08_a_role_is_deleted_only_by_who_could_put_its_agents_into_their_groups() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let viewer = starting_role(world, StartingRole::Viewer).await?;
    let design = create_group(
        &world.ctx(),
        CreateGroup {
            session_token: token(world),
            name: "Design".to_owned(),
        },
    )
    .await?
    .into_value()
    .id;
    // Design gives its people a role that nobody but the administrator may give here.
    given_everywhere(
        world,
        Subject::Group(design),
        "Design work",
        &[Permission::ChangeOrganizationSettings],
    )
    .await?;
    let mut in_design = wanted("Designer", role, &[given.web]);
    in_design.groups = vec![design];
    made(world, &token(world), in_design).await?;
    // Rita manages the roles and may give the replacement in WEB, but not Design's row.
    let rita = member(world, "rita@example.test", StartingRole::Viewer, given.web).await?;
    let rita_id = Subject::Person(rita.person.id);
    given_everywhere(world, rita_id, "Roles", &[Permission::ManageRoles]).await?;
    let delete = |session_token: &str| DeleteRole {
        session_token: session_token.to_owned(),
        role,
        replacement: Some(viewer),
    };
    let error = delete_role(&world.ctx(), delete(&rita.session_token)).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    // *Manage groups* alone does not do: Design's row is still out of her reach.
    let rita_id = Subject::Person(rita.person.id);
    given_everywhere(world, rita_id, "Groups", &[Permission::ManageGroups]).await?;
    let error = delete_role(&world.ctx(), delete(&rita.session_token)).await;
    assert!(refused(&error.unwrap_err(), ErrorCode::TooMuch));
    delete_role(&world.ctx(), delete(&token(world))).await?;
    Ok(())
}

/// A deleted role is taken from its agents as every change of an agent is made: the version of
/// each counts up and its history says what its role was and is. A working agent holds the
/// replacement; a stopped one, which never works again, holds none.
#[tokio::test]
async fn auth_08_a_deleted_role_is_taken_from_its_agents_as_every_change_of_an_agent() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let viewer = starting_role(world, StartingRole::Viewer).await?;
    let old = made(world, &token(world), wanted("Old", role, &[given.web])).await?;
    let stop = ChangeAgent {
        session_token: token(world),
        id: old.id,
        action: AgentAction::Stop,
        version: old.version,
    };
    change_agent(&world.ctx(), stop).await?;
    let version_of = |id: AgentId| {
        let state = &world.store.lock().state;
        let found = state.agents.iter().find(|agent| agent.id == id).cloned();
        found.map(|agent| (agent.role, agent.version))
    };
    let (importer_was, old_was) = (version_of(given.importer.id), version_of(old.id));
    let deleting = DeleteRole {
        session_token: token(world),
        role,
        replacement: Some(viewer),
    };
    delete_role(&world.ctx(), deleting).await?;
    let counted = |was: Option<(Option<RoleId>, i64)>| was.map_or(0, |(_, version)| version + 1);
    assert_eq!(
        version_of(given.importer.id),
        Some((Some(viewer), counted(importer_was)))
    );
    assert_eq!(version_of(old.id), Some((None, counted(old_was))));
    // Each says so in its history: the role it had and has, and the version it is at.
    for (agent, now) in [(given.importer.id, Some(viewer)), (old.id, None)] {
        let told = world.store.lock().events.iter().any(|event| {
            event.entity == entity(RecordKind::Agent, agent)
                && event.changes.iter().any(|change| {
                    change.field == crate::member::agent::ROLE
                        && change.before == Some(json!(role.to_string()))
                        && change.after == Some(json!(now.map(|role| role.to_string())))
                })
        });
        assert!(told, "the history of {agent} does not tell");
    }
    Ok(())
}

#[tokio::test]
async fn ai_37_keys_of_several_agents_are_made_together_or_not_at_all() -> Outcome {
    let given = an_importer().await?;
    let world = &given.world;
    world.switch_on_ai_apps_and_agents();
    let admin = token(world);
    let (one, two) = (
        an_agent(world, &admin, "Planner").await?,
        an_agent(world, &admin, "Builder").await?,
    );
    let before = world.store.lock().state.access_keys.len();
    let ask = |agents: &[AgentId], password: &str| keys_of(&admin, agents, password);
    let failed = [
        (ask(&[one, two], "wrong"), ErrorCode::WrongCredentials),
        (ask(&[], PASSWORD), ErrorCode::InvalidRequest),
        (ask(&[one, one], PASSWORD), ErrorCode::InvalidRequest),
        // The key of an agent of the organization is made by itself.
        (
            ask(&[one, given.importer.id], PASSWORD),
            ErrorCode::NotFound,
        ),
    ];
    for (asked, code) in failed {
        let error = create_keys_of_agents(&world.ctx(), asked).await.err();
        assert!(error.is_some_and(|error| refused(&error, code)), "{code:?}");
    }
    assert_eq!(world.store.lock().state.access_keys.len(), before);
    let keys = create_keys_of_agents(&world.ctx(), ask(&[two, one], PASSWORD))
        .await?
        .into_value();
    let made: Vec<_> = keys
        .items
        .iter()
        .map(|item| (item.agent, item.key.key.name.as_str()))
        .collect();
    assert_eq!(made, [(two, "Builder"), (one, "Planner")]);
    Ok(())
}

/// The request for one more key for each of these agents.
fn keys_of(session: &str, agents: &[AgentId], password: &str) -> CreateKeysOfAgents {
    CreateKeysOfAgents {
        session_token: session.to_owned(),
        password: password.to_owned(),
        agents: agents
            .iter()
            .map(|agent| AgentKeyWanted {
                agent: *agent,
                expires_at: None,
            })
            .collect(),
    }
}

pub(crate) async fn create_agent_of_the_organization_scenario(world: &World) -> Added {
    let project = a_project(world, "WEB").await?;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let wanted = wanted("Importer", role, &[project]);
    measured(&world.store, made(world, &token(world), wanted)).await
}

pub(crate) async fn change_agent_of_the_organization_scenario(world: &World) -> Added {
    let project = a_project(world, "WEB").await?;
    let role = starting_role(world, StartingRole::TeamMember).await?;
    let importer = made(world, &token(world), wanted("Importer", role, &[project]))
        .await
        .map_err(text)?;
    let viewer = starting_role(world, StartingRole::Viewer).await?;
    let wanted = wanted("Reader", viewer, &[project]);
    measured(
        &world.store,
        changed(world, &token(world), &importer, wanted),
    )
    .await
}

/// Two keys: one event for each.
pub(crate) async fn create_keys_of_agents_scenario(world: &World) -> Added {
    a_project(world, "WEB").await?;
    let made = create_several_agents(
        &world.ctx(),
        several(&token(world), vec![row("Planner"), row("Builder")]),
    )
    .await
    .map_err(text)?
    .into_value();
    let agents: Vec<AgentId> = made.items.iter().map(|item| item.agent.id).collect();
    measured(
        &world.store,
        create_keys_of_agents(&world.ctx(), keys_of(&token(world), &agents, PASSWORD)),
    )
    .await
}

#[test]
fn auth_08_the_account_of_an_agent_is_no_person() {
    let agent = AgentId::from_random([7; 16]);
    assert_eq!(UserId::of_agent(agent).person(), None);
    assert_eq!(UserId::of_agent(agent).agent(), Some(agent));
}
