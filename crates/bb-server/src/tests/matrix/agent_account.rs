//! The account of an agent of the organization is no person (AUTH-08, ADR-0029): no route takes it
//! for one, wherever the request names a person. Where that is comes from the description of the
//! API alone: an ID of a person is the one schema with the mark `x-person`, in an address, a query
//! or a body (in each variant of a body of several kinds), and the values of own fields are the one
//! schema with the mark `x-own-values`, which an own field of a person or of people fills. So a new
//! route is asked too. Each is asked with its example of the matrix, once with the account and once
//! with a real person (the one the example names, else a new one who sees the target project): the
//! account must be refused, and the real person not in the same way, so a refusal for another
//! reason does not pass for the right one.

use bb_api::openapi::{json as description, operations};
use bb_api_words::marks;
use bb_app::access::StartingRole;
use bb_core::error_code::ErrorCode;
use bb_core::id::UserId;
use bb_core::settings::{AGENTS_ENABLED, AGENTS_OF_THE_ORGANIZATION_ENABLED};
use bb_core::time::TIME_ENTRY_MINUTES_MIN;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::actors::{Actor, Project};
use super::agent_actor::an_organization_agent;
use super::examples::{EXAMPLES, Example, NOBODYS_RANDOM_ID, Quirk, request};
use super::routes::Fixture;
use crate::sign_in_tests::http::{Browser, Reply};
use crate::sign_in_tests::policy_rig::Member;
use crate::sign_in_tests::rig::{Rig, Tries};

/// The address of the schemas of the description.
const SCHEMAS: &str = "#/components/schemas/";

/// The deepest a body is walked: the bodies are shallow, and a schema that names itself stops.
const DEEPEST: usize = 12;

/// The variant of an object of several kinds: where the object stands in the body (a JSON pointer),
/// its `kind` and the members it must have.
type Variant = (String, String, Vec<String>);

/// Where a request names a person.
#[derive(Clone, Debug)]
enum Named {
    /// The part `{name}` of its address.
    Path(String),
    /// The parameter of its query.
    Query(String),
    /// A place of its body (a JSON pointer): a list of people when `many`, in a variant when the
    /// body is one of several kinds.
    Body {
        pointer: String,
        many: bool,
        variant: Option<Variant>,
    },
    /// The values of own fields at this place of its body.
    OwnValues(String),
}

/// The schemas that carry the mark, as a `$ref` names them.
fn marked(document: &Value, mark: &str) -> Vec<String> {
    document["components"]["schemas"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, schema)| schema[mark] == true)
        .map(|(name, _)| format!("{SCHEMAS}{name}"))
        .collect()
}

/// The walk of the description: the schemas of a person and of own values.
struct Walk<'a> {
    document: &'a Value,
    people: Vec<String>,
    own_values: Vec<String>,
}

impl Walk<'_> {
    /// Whether the schema is one of `names`, itself or as one of `null` and it.
    fn is(names: &[String], schema: &Value) -> bool {
        let refers = |schema: &Value| {
            schema["$ref"]
                .as_str()
                .is_some_and(|name| names.iter().any(|known| known == name))
        };
        refers(schema)
            || schema["oneOf"]
                .as_array()
                .is_some_and(|variants| variants.iter().any(refers))
    }

    /// Every place of a person under `schema`, which stands at `pointer` of the body.
    fn places(
        &self,
        schema: &Value,
        (pointer, variant): (&str, Option<&Variant>),
        depth: usize,
        out: &mut Vec<Named>,
    ) {
        if depth > DEEPEST {
            return;
        }
        let body = |many| Named::Body {
            pointer: pointer.to_owned(),
            many,
            variant: variant.cloned(),
        };
        if Self::is(&self.people, schema) {
            out.push(body(false));
            return;
        }
        if Self::is(&self.people, &schema["items"]) {
            out.push(body(true));
            return;
        }
        if Self::is(&self.own_values, schema) {
            out.push(Named::OwnValues(pointer.to_owned()));
            return;
        }
        if let Some(name) = schema["$ref"]
            .as_str()
            .and_then(|name| name.strip_prefix(SCHEMAS))
        {
            let found = &self.document["components"]["schemas"][name];
            self.places(found, (pointer, variant), depth + 1, out);
            return;
        }
        for each in schema["oneOf"].as_array().into_iter().flatten() {
            // A variant of a body of several kinds is told by the one word of its `kind`.
            let kind = each["properties"]["kind"]["enum"][0].as_str().map(|kind| {
                let needs = each["required"].as_array().into_iter().flatten();
                let needs = needs.filter_map(Value::as_str).map(str::to_owned).collect();
                (pointer.to_owned(), kind.to_owned(), needs)
            });
            self.places(each, (pointer, kind.as_ref().or(variant)), depth + 1, out);
        }
        for (name, member) in schema["properties"].as_object().into_iter().flatten() {
            let inner = format!("{pointer}/{name}");
            self.places(member, (&inner, variant), depth + 1, out);
        }
    }
}

/// The operations that name a person, and where, from the description of the API.
fn naming_a_person() -> Result<Vec<(String, Named)>, Failure> {
    let document: Value = serde_json::from_str(description())?;
    let walk = Walk {
        document: &document,
        people: marked(&document, marks::PERSON),
        own_values: marked(&document, marks::OWN_VALUES),
    };
    assert!(
        !walk.people.is_empty(),
        "no schema carries the mark of a person"
    );
    assert!(
        !walk.own_values.is_empty(),
        "no schema carries the mark of own values"
    );
    let mut found = Vec::new();
    for operations in document["paths"].as_object().ok_or("no paths")?.values() {
        for operation in operations.as_object().ok_or("no operations")?.values() {
            let Some(id) = operation["operationId"].as_str() else {
                continue;
            };
            for asked in operation["parameters"].as_array().into_iter().flatten() {
                if !Walk::is(&walk.people, &asked["schema"]) {
                    continue;
                }
                let name = asked["name"].as_str().unwrap_or_default().to_owned();
                match asked["in"].as_str() {
                    Some("path") => found.push((id.to_owned(), Named::Path(name))),
                    Some("query") => found.push((id.to_owned(), Named::Query(name))),
                    _ => {}
                }
            }
            let body = &operation["requestBody"]["content"]["application/json"]["schema"];
            let mut places = Vec::new();
            walk.places(body, ("", None), 0, &mut places);
            found.extend(places.into_iter().map(|place| (id.to_owned(), place)));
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

/// The address with the parameter `name` of its query taken for `value`.
fn with_asked(address: &str, name: &str, value: &str) -> String {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let mut asks: Vec<String> = query
        .split('&')
        .filter(|ask| !ask.is_empty() && !ask.starts_with(&format!("{name}=")))
        .map(str::to_owned)
        .collect();
    asks.push(format!("{name}={value}"));
    format!("{path}?{}", asks.join("&"))
}

/// The body with `value` at `pointer`. A member of an object inside the body is all that object
/// then says, so a person never stands beside a group or a change the example made.
fn with_value_at(body: &mut Value, pointer: &str, value: Value) -> Result<(), Failure> {
    let (parent, field) = pointer.rsplit_once('/').ok_or("no field")?;
    if parent.is_empty() {
        body.as_object_mut()
            .ok_or("the body is no object")?
            .insert(field.to_owned(), value);
        return Ok(());
    }
    let (above, name) = parent.rsplit_once('/').ok_or("no parent")?;
    let holder = if above.is_empty() {
        Some(&mut *body)
    } else {
        body.pointer_mut(above)
    };
    holder
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("the example has no {above}"))?
        .insert(name.to_owned(), json!({ field: value }));
    Ok(())
}

/// The example's body with the object of several kinds as the variant: the members of the
/// example's object it needs, and the target project where it needs one the example does not give.
fn as_variant(
    body: Option<Value>,
    (at, kind, needs): &Variant,
    pointer: &str,
    target: &str,
) -> Result<Value, Failure> {
    let mut body = body.unwrap_or_else(|| json!({}));
    let example = body.pointer(at).cloned().unwrap_or_else(|| json!({}));
    if example["kind"] == kind.as_str() {
        return Ok(body);
    }
    // The member the person stands in is written afterwards.
    let rest = pointer.strip_prefix(at.as_str()).unwrap_or(pointer);
    let head = rest.split('/').nth(1).unwrap_or_default();
    let mut variant = json!({"kind": kind});
    for member in needs
        .iter()
        .filter(|member| *member != "kind" && *member != head)
    {
        let value = match (&example[member.as_str()], member.as_str()) {
            (Value::Null, "project") => json!(target),
            (Value::Null, _) => return Err(format!("no value for {member} of {kind}").into()),
            (given, _) => given.clone(),
        };
        variant[member.as_str()] = value;
    }
    match body.pointer_mut(at) {
        Some(object) if !at.is_empty() => *object = variant,
        _ => body = variant,
    }
    Ok(body)
}

/// How a request was refused: its code, or, for a change of many issues, why every issue was
/// skipped; `None` when it was not.
fn refusal(reply: &Reply) -> Option<String> {
    for list in ["outcomes", "rows"] {
        let skipped: Option<Vec<&Value>> = reply.body[list]
            .as_array()
            .filter(|issues| !issues.is_empty())
            .map(|issues| issues.iter().map(|issue| &issue["skipped"]).collect());
        if let Some(why) = skipped.filter(|why| why.iter().all(|why| !why.is_null())) {
            return Some(format!("skipped {why:?}"));
        }
    }
    reply
        .status
        .is_client_error()
        .then(|| reply.code().to_owned())
}

/// The own fields of a person and of people for each kind of record, made by the administrator:
/// their IDs, and whether each holds people.
async fn person_fields(browser: &mut Browser) -> Result<Vec<(String, bool)>, Failure> {
    let mut made = Vec::new();
    for applies_to in ["issues", "projects", "time-entries", "documents"] {
        for (kind, many) in [("person", false), ("people", true)] {
            let name = format!("A {kind} of {applies_to}");
            let body = json!({"name": name, "kind": kind, "applies_to": applies_to});
            let reply = browser.send("POST", "/api/v1/fields", Some(body)).await?;
            let id = reply.body["id"]
                .as_str()
                .ok_or_else(|| reply.body.to_string())?;
            made.push((id.to_owned(), many));
        }
    }
    Ok(made)
}

/// One route and where it names a person.
struct Asked<'a> {
    path: &'a str,
    example: &'a Example,
    place: &'a Named,
    own_agent: &'a str,
}

/// Whether the text of an example names no ID of nobody.
fn names_somebody(text: &str) -> bool {
    !text.contains(NOBODYS_RANDOM_ID)
}

/// Who a request names at its place.
#[derive(Clone, Copy)]
enum Who<'a> {
    /// The account of the agent, wherever the place is.
    Account(&'a str),
    /// The person the example names there, as it is; this real person where it names none, or
    /// an ID of nobody.
    Example(&'a str),
}

/// The route asked with `who` at its place: once, and for own values once for each own field of
/// `fields`.
async fn asked_with(
    fixture: &Fixture<'_>,
    browser: &mut Browser,
    asked: &Asked<'_>,
    who: Who<'_>,
    fields: &[(String, bool)],
) -> Result<Vec<Reply>, Failure> {
    let (Who::Account(person) | Who::Example(person)) = who;
    let keep = matches!(who, Who::Example(_));
    let actor = Actor::Role(StartingRole::Administrator);
    let value = |many: bool| if many { json!([person]) } else { json!(person) };
    let tries = if matches!(asked.place, Named::OwnValues(_)) {
        fields.len()
    } else {
        1
    };
    let mut replies = Vec::new();
    for at in 0..tries {
        for (route, first) in PREPARED_BY {
            if route == asked.example.operation {
                // A timer changes once a second at most.
                fixture.rig().clock.advance(1);
                let (method, address, body) =
                    request(fixture, example_of(first)?, actor, browser).await?;
                let prepared = browser.send(method, &address, body).await?;
                // A timer that the refused try left running runs on.
                let running = prepared.code() == ErrorCode::TimerRunning.code();
                assert!(
                    prepared.status.is_success() || running,
                    "{first}: {}",
                    prepared.body
                );
                // It runs long enough to be saved as an entry, which the own fields go into.
                fixture
                    .rig()
                    .clock
                    .advance(TIME_ENTRY_MINUTES_MIN.as_seconds());
            }
        }
        let (method, address, body) = request(fixture, asked.example, actor, browser).await?;
        let mut address = filled(&address, asked.path, "{agent}", asked.own_agent)?;
        let mut body = body;
        match asked.place {
            Named::Path(_) if keep && names_somebody(&address) => {}
            Named::Path(name) => {
                address = filled(&address, asked.path, &format!("{{{name}}}"), person)?;
            }
            Named::Query(name)
                if keep && address.contains(&format!("{name}=")) && names_somebody(&address) => {}
            Named::Query(name) => address = with_asked(&address, name, person),
            Named::Body {
                pointer,
                many,
                variant,
            } => {
                let target = fixture.project(Project::Target).to_string();
                let mut changed = match variant {
                    Some(variant) => as_variant(body, variant, pointer, &target)?,
                    None => body.unwrap_or_else(|| json!({})),
                };
                let given = changed.pointer(pointer).map(Value::to_string);
                if !(keep && given.is_some_and(|given| given != "null" && names_somebody(&given))) {
                    with_value_at(&mut changed, pointer, value(*many))?;
                }
                body = Some(changed);
            }
            Named::OwnValues(pointer) => {
                let (field, many) = fields.get(at).ok_or("no field")?;
                let mut changed = body.unwrap_or_else(|| json!({}));
                let values = json!({ field.as_str(): value(*many) });
                with_value_at(&mut changed, pointer, values)?;
                body = Some(changed);
            }
        }
        replies.push(browser.send(method, &address, body).await?);
    }
    Ok(replies)
}

/// A new real person who sees the target project: what the same request takes for its person.
async fn a_real_person(fixture: &Fixture<'_>, browser: &mut Browser) -> Result<String, Failure> {
    let email = format!("real-{}@example.test", fixture.next_number());
    let started = fixture
        .rig()
        .person(fixture.admin_session(), &email)
        .await?;
    let target = fixture.project(Project::Target);
    let row = json!({
        "who": {"person": started.person.id.to_string()},
        "role": fixture.a_role()?.to_string(),
        "applies_to": "project-and-sub-projects",
    });
    let path = format!("/api/v1/projects/{target}/assignments");
    let given = browser.send("POST", &path, Some(row)).await?;
    assert!(given.status.is_success(), "{}", given.body);
    Ok(started.person.id.to_string())
}

/// The routes whose example reaches its person only after another route ran: a timer stops or
/// switches only while it runs, and saves its own fields only after a minute.
const PREPARED_BY: [(&str, &str); 2] = [("stopTimer", "startTimer"), ("switchTimer", "startTimer")];

/// The kinds of place the marks reach, each of which must be asked.
const MUST_BE_ASKED: [&str; 11] = [
    "createAssignment",
    "createProjectAssignment",
    "checkOwnAccessChange",
    "createIssue",
    "changeIssue",
    "applyManyChanges",
    "changeProject",
    "changeDocument",
    "handAgent",
    "getPerson",
    "deletePastKeepPeriod",
];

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
        let mut browser = fixture
            .browser(Actor::Role(StartingRole::Administrator))
            .await?;
        // An agent of the administrator's own, for the routes that hand one over.
        let made = json!({"name": "Agent to hand over"});
        let made = browser.send("POST", "/api/v1/agents", Some(made)).await?;
        let own = made.body["id"]
            .as_str()
            .ok_or_else(|| made.body.to_string())?
            .to_owned();
        let fields = person_fields(&mut browser).await?;
        let named = naming_a_person()?;
        let mut asked_routes = Vec::new();
        for route in operations() {
            for (_, place) in named.iter().filter(|(id, _)| *id == route.id) {
                let asked = Asked {
                    path: &route.path,
                    example: example_of(&route.id)?,
                    place,
                    own_agent: &own,
                };
                let refused = asked_with(
                    &fixture,
                    &mut browser,
                    &asked,
                    Who::Account(&account),
                    &fields,
                )
                .await?;
                let real = a_real_person(&fixture, &mut browser).await?;
                let taken =
                    asked_with(&fixture, &mut browser, &asked, Who::Example(&real), &fields)
                        .await?;
                let name = format!("{} {} {place:?}", route.method, route.path);
                let bodies: Vec<String> =
                    taken.iter().map(|reply| reply.body.to_string()).collect();
                if matches!(place, Named::OwnValues(_)) {
                    // A record leaves alone or refuses for anybody an own field it does not
                    // have. A field of a person and one of people must each refuse the account
                    // where they take the real person.
                    for wanted in [false, true] {
                        let differs = refused.iter().zip(&taken).zip(&fields).any(
                            |((account, real), (_, many))| {
                                *many == wanted
                                    && refusal(account).is_some()
                                    && refusal(account) != refusal(real)
                            },
                        );
                        assert!(differs, "{name} many {wanted}: {bodies:?}");
                    }
                    asked_routes.push(route.id.clone());
                    continue;
                }
                for reply in &refused {
                    // An address that names nobody is not there; a field refuses as it does.
                    let how = refusal(reply);
                    let right = match place {
                        Named::Path(_) => how.as_deref() == Some("resource.not-found"),
                        _ => how.is_some(),
                    };
                    assert!(right, "{name}: {} {}", reply.status, reply.body);
                }
                // The real person is not refused in the same way, except by a route that hides
                // every person from an actor without its permission, as from the administrator.
                if asked.example.has(Quirk::HidesThePerson) {
                    asked_routes.push(route.id.clone());
                    continue;
                }
                let differs = refused
                    .iter()
                    .zip(&taken)
                    .any(|(account, real)| refusal(account) != refusal(real));
                assert!(
                    differs,
                    "{name}: the real person is refused the same way: {bodies:?}"
                );
                asked_routes.push(route.id.clone());
            }
        }
        for wanted in MUST_BE_ASKED {
            assert!(
                asked_routes.iter().any(|id| id == wanted),
                "{wanted} was not asked"
            );
        }
        Ok(())
    })
    .await
}
