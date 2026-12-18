//! The people a request reads, each once (PRIV-12, PRIV-04): the person with their standing, so a
//! switched-off person is told apart from an active one and a removed one is shown as *Former
//! user* through the one tombstone of `bb-policy`.

use bb_core::ErrorCode;
use bb_core::agent::{Agent, AgentOwner};
use bb_core::id::UserId;
use bb_core::person::{KnownPerson, Person};
use bb_policy::FormerUser;

use crate::auth::{AppError, AuthStore, Ctx, internal, locked};

/// The tombstone of a removed person, as `resolve` takes it; none for anybody else (PRIV-04).
pub(crate) fn former_user(known: &KnownPerson) -> Option<FormerUser> {
    known
        .standing
        .as_ref()
        .filter(|standing| standing.removed())
        .and_then(|standing| {
            standing.label.clone().map(|label| FormerUser {
                label,
                held_name: standing.hold_name.clone(),
            })
        })
}

/// The account an agent of the organization works with, in the form every use case knows an actor
/// in: its name and no address. Nobody signs in as it.
fn account_of(agent: &Agent) -> Person {
    Person {
        id: agent.account(),
        display_name: agent.name.clone(),
        email: String::new(),
        created_at: agent.made_at,
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The person with this ID and their standing: `resource.not-found` for nobody.
    pub(crate) async fn known_person_or_missing(
        &self,
        person: UserId,
    ) -> Result<KnownPerson, AppError> {
        self.person_with_standing(person)
            .await?
            .ok_or(AppError::Refused(ErrorCode::NotFound))
    }

    /// The person a request may name, when it names one: `resource.not-found` for nobody, as
    /// [`Self::known_person_or_missing`].
    pub(crate) async fn named_person_or_missing(
        &self,
        person: Option<UserId>,
    ) -> Result<(), AppError> {
        if let Some(person) = person {
            self.known_person_or_missing(person).await?;
        }
        Ok(())
    }

    /// The person with this ID, looked up once for the request, whatever their standing: a
    /// switched-off or removed person is still the person their records name.
    pub(crate) async fn person_known(&self, id: UserId) -> Result<Option<Person>, AppError> {
        Ok(self
            .person_with_standing(id)
            .await?
            .map(|known| known.person))
    }

    /// The person with this ID when they are active: who may act, be offered or be told. A
    /// switched-off or removed person is nobody here (ADR-0044, decision 5), and neither is an
    /// agent of the organization.
    pub(crate) async fn active_person(&self, id: UserId) -> Result<Option<Person>, AppError> {
        Ok(self
            .person_with_standing(id)
            .await?
            .filter(KnownPerson::active)
            .map(|known| known.person))
    }

    /// The account with this ID, as [`Self::account_with_standing`] finds it.
    pub(crate) async fn account_known(&self, id: UserId) -> Result<Option<Person>, AppError> {
        Ok(self
            .account_with_standing(id)
            .await?
            .map(|known| known.person))
    }

    /// The person with this ID and their standing, looked up once for the request. The account of
    /// an agent of the organization is no person: nobody here.
    pub(crate) async fn person_with_standing(
        &self,
        id: UserId,
    ) -> Result<Option<KnownPerson>, AppError> {
        if AgentOwner::acts_for_the_organization(id) {
            return Ok(None);
        }
        self.account_with_standing(id).await
    }

    /// The account with this ID: a person, or the account of an agent of the organization, which
    /// has no standing. Only for naming who wrote a record and for the holder of a key; everything
    /// that wants a person asks [`Self::person_with_standing`].
    pub(crate) async fn account_with_standing(
        &self,
        id: UserId,
    ) -> Result<Option<KnownPerson>, AppError> {
        let known = locked(&self.known.people).get(&id).cloned();
        if let Some(known) = known {
            return Ok(known);
        }
        self.preload_people(&[id]).await?;
        Ok(locked(&self.known.people).get(&id).cloned().flatten())
    }

    /// Reads the people with these IDs in one go, so the lookups of each of them one by one
    /// (`person_known`) find them read already. The account of an agent of the organization is read
    /// from its agent: a record the agent wrote names it like one of a person names the person.
    pub(crate) async fn preload_people(&self, ids: &[UserId]) -> Result<(), AppError> {
        let wanted: Vec<UserId> = {
            let known = locked(&self.known.people);
            ids.iter()
                .copied()
                .filter(|id| !known.contains_key(id))
                .collect()
        };
        if wanted.is_empty() {
            return Ok(());
        }
        let (accounts, people): (Vec<UserId>, Vec<UserId>) = wanted
            .iter()
            .partition(|id| AgentOwner::acts_for_the_organization(**id));
        let mut found = if people.is_empty() {
            Vec::new()
        } else {
            self.store()
                .people_of(&people)
                .await
                .map_err(|error| internal::<S>(&error))?
        };
        if !accounts.is_empty() {
            let ids = accounts.into_iter().filter_map(UserId::agent).collect();
            let agents = Box::pin(self.store().agents_by_ids(ids))
                .await
                .map_err(|error| internal::<S>(&error))?;
            found.extend(
                agents
                    .into_iter()
                    .filter(|agent| agent.person.is_none())
                    .map(|agent| KnownPerson {
                        person: account_of(&agent),
                        standing: None,
                    }),
            );
        }
        let mut known = locked(&self.known.people);
        for id in wanted {
            let person = found.iter().find(|known| known.person.id == id).cloned();
            known.insert(id, person);
        }
        Ok(())
    }
}
