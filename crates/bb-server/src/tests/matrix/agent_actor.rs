//! The agents as actors of the matrix (AI-30, AUTH-08, ADR-0029): an agent with no work, whose
//! person is an *Administrator*, is refused on every route the way a person with nothing is, except
//! that it reads its own record. It runs apart from the record of the matrix: it adds nothing to
//! the file, and one more actor in that run would use up the room for fields and issue types that
//! the examples make.

use bb_app::agents::{CreateAgent, CreateAgentOfTheOrganization, WantedAgent};
use bb_app::auth::CreateAccessKey;
use bb_core::access_key::KeyChoice;
use bb_core::id::{AgentId, ProjectId, RoleId};
use bb_core::settings::{AGENTS_MAXIMUM_CHANGES_A_MINUTE, AGENTS_OF_THE_ORGANIZATION_ENABLED};
use bb_testing::{Failure, TestResult, each_database};

use super::actors::Actor;
use super::routes::run;
use crate::sign_in_tests::policy_rig::Member;
use crate::sign_in_tests::rig::{PASSWORD, Rig, Tries};

/// The key of a new agent of the person, which has no work: the secret.
pub(super) async fn an_agents_key(rig: &Rig, member: &Member) -> Result<String, Failure> {
    let agent = rig
        .api()
        .create_agent(
            Rig::info(),
            CreateAgent {
                session_token: member.session.clone(),
                name: "Agent of the matrix".to_owned(),
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id;
    key_of(rig, member, agent).await
}

/// The key of a new agent of the organization with the role in the project, made by the
/// administrator: the secret.
pub(super) async fn organization_agents_key(
    rig: &Rig,
    administrator: &Member,
    role: RoleId,
    project: ProjectId,
) -> Result<String, Failure> {
    let agent =
        an_organization_agent(rig, administrator, "Importer of the matrix", role, project).await?;
    key_of(rig, administrator, agent).await
}

/// A new agent of the organization with the name and with the role in the project, made by the
/// administrator.
pub(super) async fn an_organization_agent(
    rig: &Rig,
    administrator: &Member,
    name: &str,
    role: RoleId,
    project: ProjectId,
) -> Result<AgentId, Failure> {
    const MOST_CHANGES: i64 = 10_000;
    let maximum = AGENTS_MAXIMUM_CHANGES_A_MINUTE.definition().key();
    rig.set_organization_setting(maximum, MOST_CHANGES).await?;
    Ok(rig
        .api()
        .create_agent_of_the_organization(
            Rig::info(),
            CreateAgentOfTheOrganization {
                session_token: administrator.session.clone(),
                wanted: WantedAgent {
                    name: name.to_owned(),
                    purpose: "Shows what such an agent may do".to_owned(),
                    role,
                    projects: vec![project],
                    groups: Vec::new(),
                    // The matrix asks about permissions, not about limits.
                    changes_a_minute: Some(MOST_CHANGES),
                    changes_of_an_import: None,
                },
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id)
}

/// A key of the agent, made by `member`: the secret.
async fn key_of(rig: &Rig, member: &Member, agent: AgentId) -> Result<String, Failure> {
    let made = rig
        .api()
        .create_access_key(
            Rig::info(),
            CreateAccessKey {
                session_token: member.session.clone(),
                password: PASSWORD.to_owned(),
                name: "Key of the agent".to_owned(),
                choice: KeyChoice::SeeAndChange,
                permissions: Vec::new(),
                projects: Vec::new(),
                expires_at: None,
                agent: Some(agent),
                renews: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    Ok(made.secret)
}

/// An agent with no work, whose person is an *Administrator*, is refused on every route the way a
/// person with nothing is, except that it reads its own record (AI-30, ADR-0029). It runs apart
/// from the record: it adds nothing to the file of the matrix, and one more actor in that run would
/// use up the room for fields and issue types that the examples make.
#[tokio::test]
async fn sec_01_an_agent_without_work_is_refused_on_every_route() -> TestResult {
    each_database("sec_matrix_agent_without_work", async |db| {
        let rig = Rig::start_with(db, Tries::Unreached).await?;
        // `run` switches agents on, as the record was made.
        run(&rig, &[Actor::AgentWithoutWork]).await?;
        Ok(())
    })
    .await
}

/// An agent of the organization, with the role *Administrator* on one project, is let in there by
/// that role less what no agent holds, and nowhere else (AUTH-08, ADR-0029, ADR-0025): every route
/// is asked, so no route is left that takes its missing person for a person.
#[tokio::test]
async fn sec_01_an_agent_of_the_organization_holds_its_role_in_its_project_on_every_route()
-> TestResult {
    each_database("sec_matrix_agent_of_the_organization", async |db| {
        let rig = Rig::start_with(db, Tries::Unreached).await?;
        rig.set_organization_switch(AGENTS_OF_THE_ORGANIZATION_ENABLED.definition().key(), true)
            .await?;
        run(&rig, &[Actor::AgentOfTheOrganization]).await?;
        Ok(())
    })
    .await
}

/// The key an actor comes with: an administrator's key that may only see, one for the sibling
/// project, or the key of an agent of theirs; the secret.
pub(super) async fn a_key(
    rig: &Rig,
    actor: Actor,
    member: &Member,
    sibling: ProjectId,
) -> Result<String, Failure> {
    if actor == Actor::AgentWithoutWork {
        return an_agents_key(rig, member).await;
    }
    let (choice, projects) = if actor == Actor::KeySeeOnly {
        (KeyChoice::SeeOnly, Vec::new())
    } else {
        (KeyChoice::Everything, vec![sibling])
    };
    let made = rig
        .api()
        .create_access_key(
            Rig::info(),
            CreateAccessKey {
                session_token: member.session.clone(),
                password: PASSWORD.to_owned(),
                name: actor.name(),
                choice,
                permissions: Vec::new(),
                projects,
                expires_at: None,
                agent: None,
                renews: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    Ok(made.secret)
}
