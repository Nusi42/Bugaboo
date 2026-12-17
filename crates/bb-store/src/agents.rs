//! The adapter of the port of agents (`bb_app::agents::AgentStore`): the records of agents, and
//! the empty implementation of their work (AI-30, ADR-0029).

use std::collections::BTreeMap;

use bb_app::agents::{
    AgentPlaces, AgentPosition, AgentStore, HandOverByAgent, HistoryAfter, UndoByAgent,
};
use bb_app::auth::AccessKeyRecord;
use bb_core::agent::{Agent, AgentLimits, AgentOwner, AgentState, AgentSwitches, LimitKind};
use bb_core::id::{AccessKeyId, AgentId, GroupId, ProjectId, RoleId, UserId};
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, Func, Order, Query, SelectStatement};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId, Transaction, to_micros};
use crate::error::StoreError;
use crate::locks::{LockClass, lock_key};
use crate::paging::after_last;
use crate::policy::in_list;
use crate::schema::{AccessKeyRow, AgentGroupRow, AgentProjectRow, AgentRow, Computed};

fn agent_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns([
            AgentRow::Id,
            AgentRow::Person,
            AgentRow::Name,
            AgentRow::State,
            AgentRow::PausedFor,
            AgentRow::ChangesAMinute,
            AgentRow::IssuesAtOnce,
            AgentRow::AttemptsOnOneIssue,
            AgentRow::MayHandOver,
            AgentRow::MayUndo,
            AgentRow::OfferedTo,
            AgentRow::MadeBy,
            AgentRow::MadeAt,
            AgentRow::Purpose,
            AgentRow::Role,
            AgentRow::ChangesOfAnImport,
            AgentRow::ChangedBy,
            AgentRow::Version,
        ])
        .from(AgentRow::Table);
    select
}

fn read_agent(row: &Row) -> Result<Agent, StoreError> {
    Ok(Agent {
        id: row.id::<AgentId>(AgentRow::Id)?,
        person: row.optional_id::<UserId>(AgentRow::Person)?,
        name: row.get(AgentRow::Name)?,
        state: AgentState::from_code(&row.get::<String>(AgentRow::State)?)
            .ok_or(StoreError::Corrupt("an agent state"))?,
        paused_for: row
            .get::<Option<String>>(AgentRow::PausedFor)?
            .map(|code| {
                LimitKind::from_code(&code).ok_or(StoreError::Corrupt("a limit of an agent"))
            })
            .transpose()?,
        changes_a_minute: row.get(AgentRow::ChangesAMinute)?,
        issues_at_once: row.get(AgentRow::IssuesAtOnce)?,
        attempts_on_one_issue: row.get(AgentRow::AttemptsOnOneIssue)?,
        may_hand_over: row.get(AgentRow::MayHandOver)?,
        may_undo: row.get(AgentRow::MayUndo)?,
        offered_to: row.optional_id::<UserId>(AgentRow::OfferedTo)?,
        made_by: row.id::<UserId>(AgentRow::MadeBy)?,
        made_at: row.time(AgentRow::MadeAt)?,
        purpose: row.get(AgentRow::Purpose)?,
        role: row.optional_id::<RoleId>(AgentRow::Role)?,
        changes_of_an_import: row.get(AgentRow::ChangesOfAnImport)?,
        changed_by: row.optional_id::<UserId>(AgentRow::ChangedBy)?,
        version: row.get(AgentRow::Version)?,
    })
}

/// The agents that `owner` is responsible for.
fn owned_by(owner: AgentOwner) -> Expr {
    match owner {
        AgentOwner::Person(person) => Expr::col(AgentRow::Person).eq(person.stored()),
        AgentOwner::Organization => Expr::col(AgentRow::Person).is_null(),
    }
}

/// A page of agents, by ID.
fn page(mut select: SelectStatement, after: Option<AgentId>, limit: u64) -> SelectStatement {
    if let Some(after) = after {
        select.and_where(Expr::col(AgentRow::Id).gt(after.stored()));
    }
    select.order_by(AgentRow::Id, Order::Asc).limit(limit);
    select
}

/// The place of an agent in the list of every agent: working ones, then paused, then stopped.
fn state_rank() -> Expr {
    [AgentState::Active, AgentState::Paused, AgentState::Stopped]
        .into_iter()
        .fold(None, |case: Option<sea_query::CaseStatement>, state| {
            let when = Expr::col(AgentRow::State).eq(state.code());
            Some(match case {
                None => Expr::case(when, state.rank()),
                Some(case) => case.case(when, state.rank()),
            })
        })
        .map_or_else(Expr::null, |case| case.finally(Expr::null()).into())
}

/// The name an agent is sorted by: capitals do not count.
fn name_sorted() -> Expr {
    Expr::expr(Func::lower(Expr::col(AgentRow::Name)))
}

/// A page of every agent in the order working, paused, stopped, then by name, then by ID. A row is
/// after the position if its state is further on, or the state is the same and the name is
/// further on, or both are the same and the ID is.
fn page_of_all(after: Option<&AgentPosition>, limit: u64) -> SelectStatement {
    let mut select = agent_select();
    if let Some(position) = after {
        let name = position.name.clone();
        let within_state = after_last(
            name_sorted,
            move || Expr::expr(Func::lower(Expr::val(name.clone()))),
            &Order::Asc,
            AgentRow::Id,
            position.id.stored(),
        );
        select.cond_where(
            sea_query::Cond::any()
                .add(state_rank().gt(position.state.rank()))
                .add(
                    sea_query::Cond::all()
                        .add(state_rank().eq(position.state.rank()))
                        .add(within_state),
                ),
        );
    }
    select
        .order_by_expr(state_rank(), Order::Asc)
        .order_by_expr(name_sorted(), Order::Asc)
        .order_by(AgentRow::Id, Order::Asc)
        .limit(limit);
    select
}

/// Writes one change to an agent that is still at `version`, counting the version up; says
/// whether the agent was at that version.
async fn update_at(
    transaction: &mut Transaction,
    id: AgentId,
    version: i64,
    set: impl FnOnce(&mut sea_query::UpdateStatement),
) -> Result<bool, StoreError> {
    let mut update = Query::update();
    update
        .table(AgentRow::Table)
        .value(AgentRow::Version, version + 1)
        .and_where(Expr::col(AgentRow::Id).eq(id.stored()))
        .and_where(Expr::col(AgentRow::Version).eq(version));
    set(&mut update);
    Ok(transaction.execute(&update).await? > 0)
}

impl AgentStore for AuthStorage {
    async fn agent_in(
        transaction: &mut Transaction,
        id: AgentId,
    ) -> Result<Option<Agent>, StoreError> {
        let mut select = agent_select();
        select.and_where(Expr::col(AgentRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_agent)
            .transpose()
    }

    async fn agents_by_ids_in(
        transaction: &mut Transaction,
        ids: Vec<AgentId>,
    ) -> Result<Vec<Agent>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = agent_select();
        select.and_where(
            Expr::col(AgentRow::Id).is_in(ids.iter().map(|id| id.stored()).collect::<Vec<_>>()),
        );
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_agent)
            .collect()
    }

    async fn agent_count_of_in(
        transaction: &mut Transaction,
        owner: AgentOwner,
    ) -> Result<i64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(Expr::col(AgentRow::Id).count(), Computed::Total)
            .from(AgentRow::Table)
            .and_where(owned_by(owner));
        if owner == AgentOwner::Organization {
            select.and_where(Expr::col(AgentRow::State).ne(AgentState::Stopped.code()));
        }
        match transaction.fetch_optional(&select).await? {
            Some(row) => row.get(Computed::Total),
            None => Ok(0),
        }
    }

    async fn agent_places_in(
        transaction: &mut Transaction,
        ids: Vec<AgentId>,
    ) -> Result<BTreeMap<AgentId, AgentPlaces>, StoreError> {
        let mut places: BTreeMap<AgentId, AgentPlaces> = BTreeMap::new();
        if ids.is_empty() {
            return Ok(places);
        }
        let mut projects = Query::select();
        projects
            .columns([AgentProjectRow::Agent, AgentProjectRow::Project])
            .from(AgentProjectRow::Table)
            .and_where(Expr::col(AgentProjectRow::Agent).is_in(in_list(&ids)));
        for row in transaction.fetch_all(&projects).await? {
            places
                .entry(row.id::<AgentId>(AgentProjectRow::Agent)?)
                .or_default()
                .projects
                .insert(row.id::<ProjectId>(AgentProjectRow::Project)?);
        }
        let mut groups = Query::select();
        groups
            .columns([AgentGroupRow::Agent, AgentGroupRow::Group])
            .from(AgentGroupRow::Table)
            .and_where(Expr::col(AgentGroupRow::Agent).is_in(in_list(&ids)));
        for row in transaction.fetch_all(&groups).await? {
            places
                .entry(row.id::<AgentId>(AgentGroupRow::Agent)?)
                .or_default()
                .groups
                .insert(row.id::<GroupId>(AgentGroupRow::Group)?);
        }
        Ok(places)
    }

    async fn agents_with_role_in(
        transaction: &mut Transaction,
        role: RoleId,
    ) -> Result<Vec<Agent>, StoreError> {
        let mut select = agent_select();
        select
            .and_where(Expr::col(AgentRow::Role).eq(role.stored()))
            .order_by(AgentRow::Id, Order::Asc);
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_agent)
            .collect()
    }

    async fn agent_key_count_in(
        transaction: &mut Transaction,
        agent: AgentId,
    ) -> Result<i64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(Expr::col(AccessKeyRow::Id).count(), Computed::Total)
            .from(AccessKeyRow::Table)
            .and_where(Expr::col(AccessKeyRow::Agent).eq(agent.stored()));
        match transaction.fetch_optional(&select).await? {
            Some(row) => row.get(Computed::Total),
            None => Ok(0),
        }
    }

    async fn agents_of(
        &self,
        person: UserId,
        after: Option<AgentId>,
        limit: u64,
    ) -> Result<Vec<Agent>, StoreError> {
        let mut select = agent_select();
        select.and_where(Expr::col(AgentRow::Person).eq(person.stored()));
        self.database()
            .fetch_all(&page(select, after, limit))
            .await?
            .iter()
            .map(read_agent)
            .collect()
    }

    async fn all_agents(
        &self,
        after: Option<AgentPosition>,
        limit: u64,
    ) -> Result<Vec<Agent>, StoreError> {
        self.database()
            .fetch_all(&page_of_all(after.as_ref(), limit))
            .await?
            .iter()
            .map(read_agent)
            .collect()
    }

    async fn last_use_of_agents(
        &self,
        agents: Vec<AgentId>,
    ) -> Result<Vec<(AgentId, Timestamp)>, StoreError> {
        if agents.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = Query::select();
        select
            .columns([AccessKeyRow::Agent, AccessKeyRow::LastUsedAt])
            .from(AccessKeyRow::Table)
            .and_where(
                Expr::col(AccessKeyRow::Agent).is_in(
                    agents
                        .iter()
                        .map(|agent| agent.stored())
                        .collect::<Vec<_>>(),
                ),
            )
            .and_where(Expr::col(AccessKeyRow::LastUsedAt).is_not_null());
        let mut latest: BTreeMap<AgentId, Timestamp> = BTreeMap::new();
        for row in self.database().fetch_all(&select).await? {
            let (Some(agent), Some(at)) = (
                row.optional_id::<AgentId>(AccessKeyRow::Agent)?,
                row.optional_time(AccessKeyRow::LastUsedAt)?,
            ) else {
                continue;
            };
            let slot = latest.entry(agent).or_insert(at);
            *slot = (*slot).max(at);
        }
        Ok(latest.into_iter().collect())
    }

    async fn keys_of_agent(&self, agent: AgentId) -> Result<Vec<AccessKeyRecord>, StoreError> {
        self.database().keys_of_agent(agent).await
    }

    async fn agents_offered_to(
        &self,
        person: UserId,
        limit: u64,
    ) -> Result<Vec<Agent>, StoreError> {
        let mut select = agent_select();
        select
            .and_where(Expr::col(AgentRow::OfferedTo).eq(person.stored()))
            .and_where(Expr::col(AgentRow::State).ne(AgentState::Stopped.code()));
        self.database()
            .fetch_all(&page(select, None, limit))
            .await?
            .iter()
            .map(read_agent)
            .collect()
    }

    async fn hand_overs_by_agent(
        &self,
        agent: AgentId,
        person: UserId,
        after: HistoryAfter,
        limit: u64,
    ) -> Result<Vec<HandOverByAgent>, StoreError> {
        self.database()
            .hand_overs_by_agent(agent, person, after, limit)
            .await
    }

    async fn undos_by_agent(
        &self,
        agent: AgentId,
        person: UserId,
        after: HistoryAfter,
        limit: u64,
    ) -> Result<Vec<UndoByAgent>, StoreError> {
        self.database()
            .undos_by_agent(agent, person, after, limit)
            .await
    }

    async fn lock_agents_of(
        transaction: &mut Transaction,
        owner: AgentOwner,
    ) -> Result<(), StoreError> {
        // No person has the empty ID, so the organization's lock is nobody else's.
        let key = owner.person().map_or([0; 16], UserId::to_bytes);
        transaction
            .advisory_lock(LockClass::Agents, lock_key(key))
            .await
    }

    async fn insert_agent(transaction: &mut Transaction, agent: &Agent) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(AgentRow::Table)
            .columns([
                AgentRow::Id,
                AgentRow::Person,
                AgentRow::Name,
                AgentRow::State,
                AgentRow::ChangesAMinute,
                AgentRow::IssuesAtOnce,
                AgentRow::AttemptsOnOneIssue,
                AgentRow::MayHandOver,
                AgentRow::MayUndo,
                AgentRow::OfferedTo,
                AgentRow::MadeBy,
                AgentRow::MadeAt,
                AgentRow::Purpose,
                AgentRow::Role,
                AgentRow::ChangesOfAnImport,
                AgentRow::ChangedBy,
                AgentRow::Version,
            ])
            .values([
                Expr::val(agent.id.stored()),
                Expr::val(agent.person.map(StoredId::stored)),
                Expr::val(agent.name.as_str()),
                Expr::val(agent.state.code()),
                Expr::val(agent.changes_a_minute),
                Expr::val(agent.issues_at_once),
                Expr::val(agent.attempts_on_one_issue),
                Expr::val(agent.may_hand_over),
                Expr::val(agent.may_undo),
                Expr::val(agent.offered_to.map(StoredId::stored)),
                Expr::val(agent.made_by.stored()),
                Expr::val(to_micros(agent.made_at)),
                Expr::val(agent.purpose.as_deref()),
                Expr::val(agent.role.map(StoredId::stored)),
                Expr::val(agent.changes_of_an_import),
                Expr::val(agent.changed_by.map(StoredId::stored)),
                Expr::val(agent.version),
            ])
            .map_err(|_| StoreError::Corrupt("an agent"))?;
        transaction.execute(&insert).await?;
        Ok(())
    }

    async fn change_agent_of_the_organization(
        transaction: &mut Transaction,
        agent: &Agent,
    ) -> Result<bool, StoreError> {
        update_at(transaction, agent.id, agent.version, |update| {
            update
                .value(AgentRow::Name, agent.name.as_str())
                .value(AgentRow::Purpose, agent.purpose.as_deref())
                .value(AgentRow::Role, agent.role.map(StoredId::stored))
                .value(AgentRow::ChangesAMinute, agent.changes_a_minute)
                .value(AgentRow::ChangesOfAnImport, agent.changes_of_an_import)
                .value(AgentRow::ChangedBy, agent.changed_by.map(StoredId::stored));
        })
        .await
    }

    async fn set_agent_places(
        transaction: &mut Transaction,
        agent: AgentId,
        places: &AgentPlaces,
    ) -> Result<(), StoreError> {
        let mut projects = Query::delete();
        projects
            .from_table(AgentProjectRow::Table)
            .and_where(Expr::col(AgentProjectRow::Agent).eq(agent.stored()));
        transaction.execute(&projects).await?;
        let mut groups = Query::delete();
        groups
            .from_table(AgentGroupRow::Table)
            .and_where(Expr::col(AgentGroupRow::Agent).eq(agent.stored()));
        transaction.execute(&groups).await?;
        if !places.projects.is_empty() {
            let mut insert = Query::insert();
            insert
                .into_table(AgentProjectRow::Table)
                .columns([AgentProjectRow::Agent, AgentProjectRow::Project]);
            for project in &places.projects {
                insert
                    .values([Expr::val(agent.stored()), Expr::val(project.stored())])
                    .map_err(|_| StoreError::Corrupt("a project of an agent"))?;
            }
            transaction.execute(&insert).await?;
        }
        if !places.groups.is_empty() {
            let mut insert = Query::insert();
            insert
                .into_table(AgentGroupRow::Table)
                .columns([AgentGroupRow::Agent, AgentGroupRow::Group]);
            for group in &places.groups {
                insert
                    .values([Expr::val(agent.stored()), Expr::val(group.stored())])
                    .map_err(|_| StoreError::Corrupt("a group of an agent"))?;
            }
            transaction.execute(&insert).await?;
        }
        Ok(())
    }

    async fn replace_role_of_agents(
        transaction: &mut Transaction,
        role: RoleId,
        replacement: Option<RoleId>,
    ) -> Result<(), StoreError> {
        let mut update = Query::update();
        update
            .table(AgentRow::Table)
            .value(AgentRow::Role, replacement.map(StoredId::stored))
            .and_where(Expr::col(AgentRow::Role).eq(role.stored()));
        transaction.execute(&update).await?;
        Ok(())
    }

    async fn rename_agent(
        transaction: &mut Transaction,
        id: AgentId,
        name: &str,
        version: i64,
    ) -> Result<bool, StoreError> {
        update_at(transaction, id, version, |update| {
            update.value(AgentRow::Name, name);
        })
        .await
    }

    async fn set_agent_state(
        transaction: &mut Transaction,
        id: AgentId,
        state: AgentState,
        paused_for: Option<LimitKind>,
        version: i64,
    ) -> Result<bool, StoreError> {
        update_at(transaction, id, version, |update| {
            update.value(AgentRow::State, state.code());
            update.value(AgentRow::PausedFor, paused_for.map(LimitKind::code));
        })
        .await
    }

    async fn end_offer_of(transaction: &mut Transaction, id: AgentId) -> Result<(), StoreError> {
        let mut update = Query::update();
        update
            .table(AgentRow::Table)
            .value(AgentRow::OfferedTo, Option::<Vec<u8>>::None)
            .and_where(Expr::col(AgentRow::Id).eq(id.stored()))
            .and_where(Expr::col(AgentRow::OfferedTo).is_not_null());
        transaction.execute(&update).await?;
        Ok(())
    }

    async fn set_agent_limits(
        transaction: &mut Transaction,
        id: AgentId,
        limits: AgentLimits,
        version: i64,
    ) -> Result<bool, StoreError> {
        update_at(transaction, id, version, |update| {
            update
                .value(AgentRow::ChangesAMinute, limits.changes_a_minute)
                .value(AgentRow::IssuesAtOnce, limits.issues_at_once)
                .value(AgentRow::AttemptsOnOneIssue, limits.attempts_on_one_issue);
        })
        .await
    }

    async fn set_agent_switches(
        transaction: &mut Transaction,
        id: AgentId,
        switches: AgentSwitches,
        version: i64,
    ) -> Result<bool, StoreError> {
        update_at(transaction, id, version, |update| {
            update
                .value(AgentRow::MayHandOver, switches.may_hand_over)
                .value(AgentRow::MayUndo, switches.may_undo);
        })
        .await
    }

    async fn offer_agent(
        transaction: &mut Transaction,
        id: AgentId,
        to: Option<UserId>,
        version: i64,
    ) -> Result<bool, StoreError> {
        update_at(transaction, id, version, |update| {
            update.value(AgentRow::OfferedTo, to.map(StoredId::stored));
        })
        .await
    }

    async fn hand_agent_to(
        transaction: &mut Transaction,
        id: AgentId,
        person: UserId,
        version: i64,
    ) -> Result<bool, StoreError> {
        // The new person has not chosen what it may do beyond its work: both are as for a new agent.
        let start = AgentSwitches::default();
        update_at(transaction, id, version, |update| {
            update
                .value(AgentRow::Person, person.stored())
                .value(AgentRow::OfferedTo, None::<Vec<u8>>)
                .value(AgentRow::MayHandOver, start.may_hand_over)
                .value(AgentRow::MayUndo, start.may_undo);
        })
        .await
    }

    async fn stop_agents_of(
        transaction: &mut Transaction,
        person: UserId,
    ) -> Result<Vec<AgentId>, StoreError> {
        let mut select = Query::select();
        select
            .column(AgentRow::Id)
            .from(AgentRow::Table)
            .and_where(Expr::col(AgentRow::Person).eq(person.stored()))
            .and_where(Expr::col(AgentRow::State).ne(AgentState::Stopped.code()))
            .order_by(AgentRow::Id, Order::Asc);
        let mut stopped = Vec::new();
        for row in transaction.fetch_all(&select).await? {
            stopped.push(row.id::<AgentId>(AgentRow::Id)?);
        }
        if !stopped.is_empty() {
            let mut update = Query::update();
            update
                .table(AgentRow::Table)
                .value(AgentRow::State, AgentState::Stopped.code())
                .value(AgentRow::Version, Expr::col(AgentRow::Version).add(1))
                .and_where(
                    Expr::col(AgentRow::Id)
                        .is_in(stopped.iter().map(|id| id.stored()).collect::<Vec<_>>()),
                );
            transaction.execute(&update).await?;
        }
        Ok(stopped)
    }

    async fn delete_agents_of(
        transaction: &mut Transaction,
        person: UserId,
    ) -> Result<Vec<AccessKeyId>, StoreError> {
        let mut held = Query::select();
        held.column(AgentRow::Id)
            .from(AgentRow::Table)
            .and_where(Expr::col(AgentRow::Person).eq(person.stored()));
        let mut agents = Vec::new();
        for row in transaction.fetch_all(&held).await? {
            agents.push(row.id::<AgentId>(AgentRow::Id)?);
        }
        let mut keys = Vec::new();
        for agent in &agents {
            keys.extend(Self::delete_keys_of_agent(transaction, *agent).await?);
        }
        let mut delete = Query::delete();
        delete
            .from_table(AgentRow::Table)
            .and_where(Expr::col(AgentRow::Person).eq(person.stored()));
        transaction.execute(&delete).await?;
        Ok(keys)
    }

    async fn delete_keys_of_agent(
        transaction: &mut Transaction,
        agent: AgentId,
    ) -> Result<Vec<AccessKeyId>, StoreError> {
        let mut held = Query::select();
        held.columns([AccessKeyRow::Id, AccessKeyRow::Owner, AccessKeyRow::Agent])
            .from(AccessKeyRow::Table)
            .and_where(Expr::col(AccessKeyRow::Agent).eq(agent.stored()));
        let mut ids = Vec::new();
        for row in transaction.fetch_all(&held).await? {
            ids.push((
                row.id::<AccessKeyId>(AccessKeyRow::Id)?,
                crate::access_keys::owner_of(&row)?,
            ));
        }
        for (id, owner) in &ids {
            crate::access_keys::delete_access_key(transaction, *owner, *id).await?;
        }
        Ok(ids.into_iter().map(|(id, _)| id).collect())
    }
}

#[cfg(test)]
#[path = "tests/agents.rs"]
mod tests;
