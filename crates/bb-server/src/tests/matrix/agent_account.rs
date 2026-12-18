//! The account of an agent of the organization is no person (AUTH-08, ADR-0029): no route takes it
//! for one, wherever the request names a person: in its address, in its body or in its query. The
//! routes come from the description of the API, so a new one is asked too; each is asked with its
//! example of the matrix, the person in it taken for the account.

use bb_api::openapi::{json as description, operations};
use bb_app::access::StartingRole;
use bb_app::agents::CreateAgent;
use bb_core::id::UserId;
use bb_core::settings::{AGENTS_ENABLED, AGENTS_OF_THE_ORGANIZATION_ENABLED};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::actors::{Actor, Project};
use super::agent_actor::an_organization_agent;
use super::examples::{EXAMPLES, Example, request};
use super::routes::Fixture;
use crate::sign_in_tests::http::Reply;
use crate::sign_in_tests::policy_rig::Member;
use crate::sign_in_tests::rig::{Rig, Tries};

/// The bodies that name people, and where: a list of people (`assigned_to`) or one person.
const PEOPLE_IN_BODIES: [(&str, &str); 5] = [
    ("NewIssueBody", "/assigned_to"),
    ("ChangeIssueBody", "/assigned_to"),
    ("PreviewManyChangesBody", "/action/change/assigned_to"),
    ("ApplyManyChangesBody", "/action/change/assigned_to"),
    ("HandAgentBody", "/to"),
];

/// The parameter of a query that names a person.
const PERSON_IN_A_QUERY: &str = "person";

/// Where a request names a person.
enum Named {
    /// At this place of its body.
    Body(&'static str),
    /// In its query.
    Query,
}

/// The operations whose body or query names a person, from the description of the API.
fn naming_a_person() -> Result<Vec<(String, Named)>, Failure> {
    let document: Value = serde_json::from_str(description())?;
    let mut found = Vec::new();
    for operations in document["paths"].as_object().ok_or("no paths")?.values() {
        for operation in operations.as_object().ok_or("no operations")?.values() {
            let Some(id) = operation["operationId"].as_str() else {
                continue;
            };
            let asks = operation["parameters"].as_array().into_iter().flatten();
            if asks
                .into_iter()
                .any(|asked| asked["in"] == "query" && asked["name"] == PERSON_IN_A_QUERY)
            {
                found.push((id.to_owned(), Named::Query));
            }
            let body = operation["requestBody"]["content"]["application/json"]["schema"]["$ref"]
                .as_str()
                .unwrap_or_default();
            for (schema, place) in PEOPLE_IN_BODIES {
                if body.ends_with(&format!("/{schema}")) {
                    found.push((id.to_owned(), Named::Body(place)));
                }
            }
        }
    }
    Ok(found)
}

/// The example of the matrix for the operation.
fn example_of(id: &str) -> Result<&'static Example, Failure> {
    Ok(EXAMPLES
        .iter()
        .find(|example| example.operation == id)
        .ok_or_else(|| format!("{id} has no example"))?)
}

/// The address with each part that the template names `{name}` taken for `value`.
fn filled(address: &str, template: &str, name: &str, value: &str) -> Result<String, Failure> {
    let (path, query) = address
        .split_once('?')
        .map_or((address, None), |(path, query)| (path, Some(query)));
    let mut parts: Vec<&str> = path.split('/').collect();
    let wanted: Vec<&str> = template.split('/').collect();
    if parts.len() != wanted.len() {
        return Err(format!("{address} is not {template}").into());
    }
    for (part, wanted) in parts.iter_mut().zip(&wanted) {
        if *wanted == name {
            *part = value;
        }
    }
    Ok(query.map_or_else(
        || parts.join("/"),
        |query| format!("{}?{query}", parts.join("/")),
    ))
}

/// The address with the person of its query taken for `person`.
fn with_person_asked(address: &str, person: &str) -> String {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let mut asks: Vec<String> = query
        .split('&')
        .filter(|ask| !ask.is_empty() && !ask.starts_with(&format!("{PERSON_IN_A_QUERY}=")))
        .map(str::to_owned)
        .collect();
    asks.push(format!("{PERSON_IN_A_QUERY}={person}"));
    format!("{path}?{}", asks.join("&"))
}

/// The body with the person at `place` taken for `person`: a list of one where it names people.
fn with_person_in(body: Option<Value>, place: &str, person: &str) -> Result<Value, Failure> {
    let mut body = body.unwrap_or_else(|| json!({}));
    let (parent, field) = place.rsplit_once('/').ok_or("no field")?;
    let value = if field == "assigned_to" {
        json!([person])
    } else {
        json!(person)
    };
    body.pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("the example has no {parent}"))?
        .insert(field.to_owned(), value);
    Ok(body)
}

/// Whether the reply refuses the person it was given: not there, not one the field takes, or, for
/// a change of many issues, not one any issue takes.
fn refuses_the_person(reply: &Reply) -> bool {
    // The outcomes of a change, the rows of its preview.
    let skipped = ["outcomes", "rows"].iter().any(|list| {
        reply.body[list].as_array().is_some_and(|issues| {
            !issues.is_empty() && issues.iter().all(|issue| issue["skipped"] == "not-valid")
        })
    });
    skipped || matches!(reply.code(), "resource.not-found" | "request.invalid")
}

#[tokio::test]
async fn auth_08_no_route_takes_the_account_of_an_agent_for_a_person() -> TestResult {
    each_database("auth_08_account_is_no_person", async |db| {
        let rig = Rig::start_with(db, Tries::Unreached).await?;
        for switch in [AGENTS_ENABLED, AGENTS_OF_THE_ORGANIZATION_ENABLED] {
            rig.set_organization_switch(switch.definition().key(), true)
                .await?;
        }
        let fixture = Fixture::start(&rig).await?;
        let administrator = Member {
            id: fixture.admin_id(),
            session: fixture.admin_session().to_owned(),
        };
        let role = fixture.a_role()?;
        // Another name than the agent the fixture may have made already.
        let target = fixture.project(Project::Target);
        let agent =
            an_organization_agent(&rig, &administrator, "Agent of no person", role, target).await?;
        let account = UserId::of_agent(agent).to_string();
        // An agent of the administrator's own, for the routes that hand one over.
        let own = rig
            .api()
            .create_agent(
                Rig::info(),
                CreateAgent {
                    session_token: administrator.session.clone(),
                    name: "Agent to hand over".to_owned(),
                },
            )
            .await
            .map_err(|error| error.to_string())?
            .into_value()
            .id
            .to_string();
        let actor = Actor::Role(StartingRole::Administrator);
        let mut browser = fixture.browser(actor).await?;
        let mut asked = 0;
        let named = naming_a_person()?;
        for route in operations() {
            let places: Vec<&Named> = named
                .iter()
                .filter(|(id, _)| *id == route.id)
                .map(|(_, place)| place)
                .collect();
            if places.is_empty() && !route.path.contains("{person}") {
                continue;
            }
            let example = example_of(&route.id)?;
            let (method, address, body) = request(&fixture, example, actor, &mut browser).await?;
            let mut address = filled(&address, &route.path, "{person}", &account)?;
            address = filled(&address, &route.path, "{agent}", &own)?;
            let mut body = body;
            for place in places {
                match place {
                    Named::Query => address = with_person_asked(&address, &account),
                    Named::Body(place) => body = Some(with_person_in(body, place, &account)?),
                }
            }
            let reply = browser.send(method, &address, body).await?;
            // Who is named in the address is not there; a field may also refuse what it takes.
            let refused = if route.path.contains("{person}") {
                reply.code() == "resource.not-found"
            } else {
                refuses_the_person(&reply)
            };
            assert!(
                refused,
                "{} {}: {} {}",
                route.method, route.path, reply.status, reply.body
            );
            asked += 1;
        }
        assert!(asked > 0, "no route names a person");
        Ok(())
    })
    .await
}
