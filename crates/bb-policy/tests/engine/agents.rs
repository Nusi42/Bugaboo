//! An agent never does more than its person (AI-30, ADR-0029, decision 2): its evaluation is the
//! person's, intersected with its work, without a permission of `NOT_FOR_AGENTS`, and only where
//! the person holds *Create agents that work for you*. An agent of the organization does what its
//! one role allows in its projects, less the same permissions (AUTH-08, ADR-0029).

use std::collections::BTreeSet;

use bb_core::access::{AppliesTo, Assignment, GroupMember};
use bb_core::agent::AgentOwner;
use bb_core::id::{AgentId, AssignmentId, GroupId, ProjectId, RoleId, SequentialIds, UserId};
use bb_policy::{Kind, Narrowing, Permission, PermissionBits, Place, Policy, RoleData, Tree};
use jiff::Timestamp;
use proptest::prelude::*;

/// ```text
/// WEB ─ API        OTHER
/// ```
struct World {
    policy: Policy,
    tree: Tree,
    person: UserId,
    web: ProjectId,
    api: ProjectId,
    other: ProjectId,
}

/// The person holds `permissions` for the whole organization.
fn world(permissions: BTreeSet<Permission>) -> World {
    let mut ids = SequentialIds::default();
    let person = UserId::generate(&mut ids);
    let web = ProjectId::generate(&mut ids).unwrap();
    let api = ProjectId::generate(&mut ids).unwrap();
    let other = ProjectId::generate(&mut ids).unwrap();
    let role = RoleId::generate(&mut ids).unwrap();
    let mut policy = Policy::default();
    policy.roles.push(RoleData {
        id: role,
        name: "Role".to_owned(),
        position: 0,
        permissions,
        two_step: false,
    });
    policy.assignments.push(Assignment {
        id: AssignmentId::generate(&mut ids).unwrap(),
        person: Some(person),
        group: None,
        role: Some(role),
        project: None,
        applies_to: AppliesTo::Organization,
        given_at: Timestamp::UNIX_EPOCH,
    });
    let tree = Tree::new([(web, None), (api, Some(web)), (other, None)]);
    World {
        policy,
        tree,
        person,
        web,
        api,
        other,
    }
}

fn held_by_agent(world: &World, narrowing: &Narrowing, project: ProjectId) -> BTreeSet<Permission> {
    world
        .policy
        .evaluate_as(
            world.person,
            Some(narrowing),
            &world.tree,
            Place::Project(project),
        )
        .map(|found| found.permissions().clone())
        .unwrap_or_default()
}

fn team_member() -> BTreeSet<Permission> {
    BTreeSet::from([
        Permission::SeeProjects,
        Permission::Comment,
        Permission::CreateAgents,
        Permission::ChangeProjectSettings,
        Permission::EditAnyway,
        Permission::DecideRoles,
    ])
}

#[test]
fn ai_30_an_agent_never_holds_a_manage_permission() {
    let world = world(team_member());
    let agent = Narrowing::agent(world.person, BTreeSet::from([world.web]), BTreeSet::new());
    let held = held_by_agent(&world, &agent, world.web);
    assert_eq!(
        held,
        BTreeSet::from([Permission::SeeProjects, Permission::Comment])
    );
    assert!(
        held.iter()
            .all(|permission| permission.agents_may_hold(AgentOwner::Person(world.person)))
    );
}

#[test]
fn ai_30_without_work_an_agent_counts_nowhere() {
    let world = world(team_member());
    let agent = Narrowing::agent(world.person, BTreeSet::new(), BTreeSet::new());
    for project in [world.web, world.api, world.other] {
        assert!(held_by_agent(&world, &agent, project).is_empty());
    }
}

#[test]
fn ai_30_the_work_of_an_agent_counts_in_its_projects_and_below_only() {
    let world = world(team_member());
    let agent = Narrowing::agent(world.person, BTreeSet::from([world.web]), BTreeSet::new());
    assert!(!held_by_agent(&world, &agent, world.api).is_empty());
    assert!(held_by_agent(&world, &agent, world.other).is_empty());
}

#[test]
fn ai_30_work_on_the_parent_does_not_reach_a_child_where_agents_are_off() {
    let world = world(team_member());
    // The work names WEB; API, inside it, has agents switched off.
    let agent = Narrowing::agent(
        world.person,
        BTreeSet::from([world.web]),
        BTreeSet::from([world.api]),
    );
    assert!(!held_by_agent(&world, &agent, world.web).is_empty());
    assert!(held_by_agent(&world, &agent, world.api).is_empty());
}

#[test]
fn ai_30_an_agent_counts_only_where_its_person_may_create_agents() {
    let mut without = team_member();
    without.remove(&Permission::CreateAgents);
    let world = world(without);
    let agent = Narrowing::agent(world.person, BTreeSet::from([world.web]), BTreeSet::new());
    assert!(held_by_agent(&world, &agent, world.web).is_empty());
}

proptest! {
    #[test]
    fn ai_30_an_agent_never_does_more_than_its_person(
        bits in 0..Permission::every_set().end,
        work in proptest::collection::btree_set(0_usize..3, 0..3),
        at in 0_usize..3,
    ) {
        let mut permissions = Permission::set_of(bits as PermissionBits);
        permissions.insert(Permission::SeeProjects);
        let world = world(permissions);
        let projects = [world.web, world.api, world.other];
        let agent = Narrowing::agent(world.person, work.iter().map(|at| projects[*at]).collect(), BTreeSet::new());
        let project = projects[at];
        let theirs = world
            .policy
            .evaluate_at(world.person, &world.tree, Place::Project(project))
            .map(|found| found.permissions().clone())
            .unwrap_or_default();
        let held = held_by_agent(&world, &agent, project);
        prop_assert!(held.is_subset(&theirs));
        let only_what_agents_hold = held
            .iter()
            .all(|permission| permission.agents_may_hold(AgentOwner::Person(world.person)) && permission.kind() != Kind::Manage);
        prop_assert!(only_what_agents_hold);
    }
}

/// A world whose role an agent of the organization has in WEB, and the agent.
fn world_of_an_agent(permissions: BTreeSet<Permission>) -> (World, AgentId) {
    let mut world = world(permissions);
    let agent = AgentId::from_bytes(world.person.to_bytes()).unwrap();
    let role = world.policy.roles[0].id;
    world.person = UserId::of_agent(agent);
    world.policy.assignments = vec![Assignment::of_agent(agent, role, world.web).unwrap()];
    (world, agent)
}

#[test]
fn auth_08_an_agent_of_the_organization_never_holds_what_no_agent_holds() {
    // The role allows everything there is; nothing in it lets the agent manage anything.
    let (world, _) = world_of_an_agent(Permission::ALL.iter().copied().collect());
    let agent = Narrowing::agent_of_the_organization(BTreeSet::from([world.web]));
    let held = held_by_agent(&world, &agent, world.web);
    assert!(held.contains(&Permission::ChangeIssues));
    for permission in &held {
        assert!(permission.kind() != Kind::Manage, "{}", permission.code());
        assert!(
            !bb_policy::NOT_FOR_AGENTS.contains(permission),
            "{}",
            permission.code()
        );
        assert!(permission.keys_may_hold(), "{}", permission.code());
        // The one rule of what an agent keeps of its role says so too.
        assert!(
            permission.kept_by_agent_of(AgentOwner::Organization),
            "{}",
            permission.code()
        );
    }
    // The one difference between the two owners is the list that names it.
    let person = AgentOwner::Person(world.person);
    for permission in Permission::ALL {
        assert_eq!(
            permission.agents_may_hold(AgentOwner::Organization)
                && !permission.agents_may_hold(person),
            bb_policy::ONLY_FOR_AGENTS_OF_THE_ORGANIZATION.contains(permission),
            "{}",
            permission.code()
        );
    }
}

#[test]
fn auth_08_it_counts_only_in_its_projects() {
    // Its role does not hold *Create agents that work for you*: that is the rule of a person's
    // agent.
    let (world, _) = world_of_an_agent(BTreeSet::from([
        Permission::SeeProjects,
        Permission::Comment,
    ]));
    let agent = Narrowing::agent_of_the_organization(BTreeSet::from([world.web]));
    let role = BTreeSet::from([Permission::SeeProjects, Permission::Comment]);
    assert_eq!(held_by_agent(&world, &agent, world.web), role);
    assert_eq!(held_by_agent(&world, &agent, world.api), role);
    assert!(held_by_agent(&world, &agent, world.other).is_empty());
    let everywhere =
        world
            .policy
            .evaluate_as(world.person, Some(&agent), &world.tree, Place::Organization);
    assert!(everywhere.is_none_or(|found| found.permissions().is_empty()));
}

#[test]
fn auth_08_the_roles_of_its_groups_give_it_nothing() {
    let (mut world, _) = world_of_an_agent(BTreeSet::from([Permission::SeeProjects]));
    let mut ids = SequentialIds::default();
    let group = GroupId::generate(&mut ids).unwrap();
    let role = RoleId::generate(&mut ids).unwrap();
    world.policy.roles.push(RoleData {
        id: role,
        name: "Wide".to_owned(),
        position: 1,
        permissions: BTreeSet::from([Permission::SeeProjects, Permission::DeleteIssues]),
        two_step: false,
    });
    world.policy.members.push(GroupMember {
        group,
        person: world.person,
        added_at: Timestamp::UNIX_EPOCH,
    });
    world.policy.assignments.push(Assignment {
        id: AssignmentId::generate(&mut ids).unwrap(),
        person: None,
        group: Some(group),
        role: Some(role),
        project: None,
        applies_to: AppliesTo::Organization,
        given_at: Timestamp::UNIX_EPOCH,
    });
    let agent = Narrowing::agent_of_the_organization(BTreeSet::from([world.web]));
    assert_eq!(
        held_by_agent(&world, &agent, world.web),
        BTreeSet::from([Permission::SeeProjects])
    );
    assert!(held_by_agent(&world, &agent, world.other).is_empty());
}
