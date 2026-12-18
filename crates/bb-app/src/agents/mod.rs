//! Agents (AI-30, ADR-0029): accounts of their own that are not people, each with one responsible
//! party: a person, or the organization (AUTH-08, `organization`). What an agent may do is never
//! stored: it is its person's evaluation narrowed by its work (`bb_policy::Narrowing::agent`), or
//! the role of an agent of the organization in its projects
//! (`Narrowing::agent_of_the_organization`), made again at every request.

mod actor;
mod history;
mod key_notice;
mod limits;
mod manage;
mod names;
mod organization;
mod plan;
mod request_store;
mod several;
mod store;
mod types;
mod values;

pub use history::{
    AgentDeed, AgentHistoryItem, AgentHistoryPage, AgentHistoryQuery, agent_history,
};
pub(crate) use limits::{AgentRate, input_changes_something};
pub use manage::{
    accept_agent, agent, change_agent, create_agent, hand_agent, my_agents, organization_agents,
    rename_agent, stop_all_agents, take_back_offer,
};
pub(crate) use manage::{agents_stopped, stop_agents_in};
pub(crate) use names::AgentNames;
pub use organization::{change_agent_of_the_organization, create_agent_of_the_organization};
pub(crate) use organization::{
    ensure_may_give_agent_in, ensure_may_give_its_agents_in, organization_agent_in,
    take_role_from_agents_in, working_agents_with_role_in,
};
pub use request_store::AgentRequestStore;
pub use several::requests::{
    agent_requests, approve_agent_requests, ask_for_agents, collect_agent_keys,
    decline_agent_request,
};
pub use several::{create_keys_of_agents, create_several_agents};
pub use store::{
    AgentPlaces, AgentReach, AgentStore, AgentWorkStore, HandOverByAgent, HistoryAfter, Hold,
    UndoByAgent,
};
pub use types::{
    AcceptAgent, AgentAction, AgentAsked, AgentKeyWanted, AgentPage, AgentPosition, AgentQuery,
    AgentRequestPage, AgentRequestView, AgentRequestsQuery, AgentView, AgentsQuery,
    ApproveAgentRequests, AskForAgents, ChangeAgent, ChangeAgentOfTheOrganization,
    CollectAgentKeys, CollectedKey, CollectedKeys, CreateAgent, CreateAgentOfTheOrganization,
    CreateKeysOfAgents, CreateSeveralAgents, CreatedAgent, CreatedAgentKey, CreatedAgentKeys,
    CreatedAgents, DeclineAgentRequest, HandAgent, OrganizationPart, RenameAgent, SetAgentLimits,
    SetAgentSwitches, SeveralAgent, StopAllAgents, TakeBackOffer, WantedAgent,
};
pub use values::{set_agent_limits, set_agent_switches};
