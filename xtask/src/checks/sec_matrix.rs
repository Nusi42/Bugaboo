//! SEC-MATRIX: the generated permission matrix covers every route of the API description for every
//! kind of actor (ADR-0004, ADR-0025, SEC-01, SEC-02, SEC-03).
//!
//! The matrix is a test (`crates/bb-server/src/tests/matrix`): it runs the example request of every
//! route as every actor against the real server on both databases and writes down what it covered
//! in `tools/checks/sec-matrix-record.txt`; the test fails when the file differs from what ran.
//! This check holds the file and the table of examples against the API description, so a route
//! that is added without its row, its example or its run fails before the tests do:
//!
//! - the record names the fixed list of actors (nobody; a person without a role; each starting
//!   role; a role on the parent project; a role on a sibling project only; *No access* on the
//!   project, and under a lead; the person who holds exactly the permission the route declares)
//!   and, as soon as the API description has access keys, the two actors with a key (*See only*;
//!   a key for another project);
//! - every route of the description declares a permission (`x-permission`); the matrix test refuses
//!   to run while a route has none, and this check names it, so the matrix never passes a route that
//!   only ARCH-PERMS would refuse;
//! - every route of the description has a line in the record with the permission it declares, and
//!   was run by every actor of the record;
//! - every route has a row in the table of example requests;
//! - for what the server sends on its own (the app list of notifications and the e-mail), every
//!   starting role as the recipient has a `delivery` line, and what it says they were told is what
//!   the tables of the starting roles say they may see (the field *Status*, the kind *Authors*);
//! - the relation map (`sec_matrix_map`): every starting role has a `map` line for the map of an
//!   issue and of a search that says nothing hidden was on it, and the property tests of the map
//!   are there and run;
//! - restricted documents (`sec_matrix_documents`): every route of documents has a `restricted`
//!   line that lets the member of a restricted folder's group in and tells an outsider nothing is
//!   there, and the property test of random restricted trees is there and runs;
//! - no line names a route that does not exist, and the answers are well formed: nobody signed in is
//!   `not-signed-in` for every route that is not public.

use std::collections::{BTreeMap, BTreeSet};

use bb_api_words::sec_matrix::{self as words, RECORD_PATH};
use bb_api_words::{marks, needs};
use bb_core::access::FieldLevel;
use bb_core::fields::Field;
use bb_core::people_kinds::PeopleKind;
use bb_policy::{Permission, StartingRole};
use serde_json::Value;

use super::api_spec;
use super::sec_matrix_assistant::assistant_findings;
use super::sec_matrix_documents as documents;
use super::sec_matrix_map::{PROPERTY_PATH, TESTS_PATH, map_findings};
use super::sec_matrix_tools::tool_findings;
use super::{Check, Context, Finding};
use crate::generate::api::SPEC_PATH;
use crate::source::read_text;

/// The table of example requests.
const EXAMPLES_PATH: &str = "crates/bb-server/src/tests/matrix/examples.rs";
/// How a row of the table starts: a plain route, or one with quirks.
const ROW_STARTS: [&str; 2] = ["Example::route(\"", "Example::with(\""];
/// The route that makes an access key.
const KEY_ROUTE: &str = "createAccessKey";

/// The actors every record has: the fixed ones and one for each starting role.
fn every_actor() -> Vec<String> {
    let roles = StartingRole::ALL
        .iter()
        .map(|role| words::role_actor(role.code()));
    words::FIXED_ACTORS
        .iter()
        .map(|actor| (*actor).to_owned())
        .chain(roles)
        .collect()
}

pub(crate) struct SecMatrix;

impl Check for SecMatrix {
    fn id(&self) -> &'static str {
        "SEC-MATRIX"
    }

    fn run(&self, context: &Context<'_>) -> anyhow::Result<Vec<Finding>> {
        let read = |path: &str| read_text(context.repo, path);
        let spec = api_spec::load(context.repo)?;
        let record = read(RECORD_PATH).ok();
        let examples = read(EXAMPLES_PATH)?;
        let mut findings = evaluate(&spec, record.as_deref(), &examples);
        if let Some(record) = record.as_deref() {
            findings.extend(tool_findings(record));
            findings.extend(assistant_findings(record));
            let property = read(PROPERTY_PATH).ok();
            let modules = read(TESTS_PATH).ok();
            let tests = property.as_deref().zip(modules.as_deref());
            findings.extend(map_findings(record, tests));
            findings.extend(documents::ai_document_findings(record));
            let tests = |wanted: &documents::PropertyTest| {
                (read(wanted.path).ok(), read(wanted.modules).ok())
            };
            let (property, modules) = tests(&documents::RESTRICTED);
            let restricted = property.as_deref().zip(modules.as_deref());
            findings.extend(documents::restricted_findings(&spec, record, restricted));
            let (property, modules) = tests(&documents::CHIPS);
            let chips = property.as_deref().zip(modules.as_deref());
            findings.extend(documents::property_findings(&documents::CHIPS, chips));
        }
        Ok(findings)
    }
}

/// One route of the API description.
struct Route {
    operation: String,
    method: String,
    path: String,
    declared: String,
}

fn routes(spec: &Value) -> Vec<Route> {
    api_spec::operations(spec)
        .into_iter()
        .flatten()
        .filter_map(|operation| {
            Some(Route {
                operation: operation.text("operationId")?.to_owned(),
                method: operation.method.clone(),
                path: operation.path.to_owned(),
                declared: operation
                    .text(marks::PERMISSION)
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

/// A line of the record: the route as it was run and what each actor was answered.
struct Line {
    entry: String,
    method: String,
    path: String,
    declared: String,
    answers: BTreeMap<String, String>,
}

/// What a `delivery` or an `ask` line says after the colon, by name (`heard`, `status`, `author`).
pub(super) type Said = BTreeMap<String, String>;

/// The lines of the record that start with `prefix` and have the form `prefix head : name=word ...`:
/// the head (its words joined by one space) and what the line says, in the order of the file.
pub(super) fn said_lines(record: &str, prefix: &str) -> Vec<(String, Said)> {
    record
        .lines()
        .filter_map(|line| line.strip_prefix(prefix))
        .filter_map(|rest| rest.split_once(" : "))
        .map(|(head, said)| {
            (
                head.split_whitespace().collect::<Vec<_>>().join(" "),
                said.split_whitespace()
                    .filter_map(|pair| pair.split_once('='))
                    .map(|(name, word)| (name.to_owned(), word.to_owned()))
                    .collect(),
            )
        })
        .collect()
}

/// The actors, the routes and the deliveries of a record. A delivery is keyed by its entry point
/// and its recipient, written as `entry recipient`.
fn parse(record: &str) -> (Vec<String>, BTreeMap<String, Line>, BTreeMap<String, Said>) {
    let mut actors = Vec::new();
    let mut lines = BTreeMap::new();
    for line in record.lines().filter(|line| !line.starts_with('#')) {
        if let Some(rest) = line.strip_prefix("actors ") {
            actors = rest.split_whitespace().map(str::to_owned).collect();
        } else if let Some(rest) = line.strip_prefix("route ")
            && let Some((head, answers)) = rest.split_once(" : ")
        {
            let mut head = head.split_whitespace();
            let (Some(operation), Some(entry), Some(method), Some(path), Some(declared)) = (
                head.next(),
                head.next(),
                head.next(),
                head.next(),
                head.next(),
            ) else {
                continue;
            };
            lines.insert(
                operation.to_owned(),
                Line {
                    entry: entry.to_owned(),
                    method: method.to_owned(),
                    path: path.to_owned(),
                    declared: declared.to_owned(),
                    answers: answers
                        .split_whitespace()
                        .filter_map(|pair| pair.split_once('='))
                        .map(|(actor, answer)| (actor.to_owned(), answer.to_owned()))
                        .collect(),
                },
            );
        }
    }
    (
        actors,
        lines,
        said_lines(record, "delivery ").into_iter().collect(),
    )
}

/// The operations that have a row in the table of examples.
fn rows(examples: &str) -> BTreeSet<String> {
    // Without white space, so a row that rustfmt broke over lines is read as one.
    let text: String = examples.split_whitespace().collect();
    ROW_STARTS
        .iter()
        .flat_map(|start| {
            text.split(start)
                .skip(1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter_map(|rest| {
            rest.split_once('"')
                .map(|(operation, _)| operation.to_owned())
        })
        .collect()
}

/// The actors the record must name: the fixed list, and the two with a key once the API has keys.
fn actor_findings(actors: &[String], routes: &[Route]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let has_keys = routes.iter().any(|route| route.operation == KEY_ROUTE);
    let mut wanted = every_actor();
    if has_keys {
        wanted.extend(words::KEY_ACTORS.map(str::to_owned));
    }
    for actor in wanted {
        if !actors.contains(&actor) {
            let why = if words::KEY_ACTORS.contains(&actor.as_str()) {
                " The API description has access keys, so a key is an actor of the matrix \
                 (M2-F27): a *See only* key and a key for another project."
            } else {
                ""
            };
            findings.push(Finding::at(
                RECORD_PATH,
                format!("The matrix does not run the actor `{actor}`.{why}"),
            ));
        }
    }
    findings
}

/// What a recipient with this starting role may be told through `entry`, in the words of the
/// record: the tables of the starting roles are the one place that says it. The e-mail of an
/// e-mailed search names the status and the title of the issue, and reaches nobody who is switched
/// off (QRY-07).
fn delivery_words(entry: &str, role: StartingRole) -> Vec<(&'static str, &'static str)> {
    // A role that sees no project follows no issue, so it hears of none (*HR*, ADR-0035).
    let heard = if role.permissions().contains(&Permission::SeeProjects) {
        words::YES
    } else {
        words::NO
    };
    if entry == words::ENTRY_SEARCH_MAIL {
        return vec![
            ("heard", heard),
            ("status", shown_word(role, Field::Status)),
            ("title", shown_word(role, Field::Title)),
            ("switched-off", words::NO),
        ];
    }
    vec![
        ("heard", heard),
        ("status", shown_word(role, Field::Status)),
        ("author", people_word(role, PeopleKind::Authors)),
    ]
}

/// Whether the tables of the starting roles let the role see a field, in the words of the record.
pub(super) fn shown_word(role: StartingRole, field: Field) -> &'static str {
    if role.field_level(field) == FieldLevel::Hidden {
        words::LEFT_OUT
    } else {
        words::SHOWN
    }
}

/// How the tables of the starting roles let the role see a kind of people information, in the words
/// of the record.
pub(super) fn people_word(role: StartingRole, kind: PeopleKind) -> &'static str {
    role.people_level(kind).code()
}

/// Every starting role as the recipient has a line for each entry point of what the server sends
/// on its own, and it says what the tables of the starting roles say.
fn delivery_findings(deliveries: &BTreeMap<String, Said>) -> Vec<Finding> {
    let mut found = Vec::new();
    for entry in words::DELIVERY_POINTS {
        for role in StartingRole::ALL {
            let actor = words::role_actor(role.code());
            let place = format!("What `{entry}` tells `{actor}`");
            let Some(said) = deliveries.get(&format!("{entry} {actor}")) else {
                found.push(Finding::at(
                    RECORD_PATH,
                    format!("{place} is missing from the record: run the matrix."),
                ));
                continue;
            };
            for (name, wanted) in delivery_words(entry, *role) {
                if said.get(name).map(String::as_str) != Some(wanted) {
                    found.push(Finding::at(
                        RECORD_PATH,
                        format!(
                            "{place} must have `{name}={wanted}` as the tables of the starting \
                             roles say, not `{}`.",
                            said.get(name).map_or("nothing", String::as_str)
                        ),
                    ));
                }
            }
        }
    }
    found
}

/// What the record and the table say about one route.
fn route_findings(
    route: &Route,
    rows: &BTreeSet<String>,
    lines: &BTreeMap<String, Line>,
    actors: &[String],
) -> Vec<Finding> {
    let mut found = Vec::new();
    let place = format!("{} {} ({})", route.method, route.path, route.operation);
    if route.declared.is_empty() {
        found.push(Finding::at(
            SPEC_PATH,
            format!(
                "{place} declares no permission, so the matrix cannot say what it must answer.                  Add it to the table of routes in `bb-api`."
            ),
        ));
    }
    if !rows.contains(route.operation.as_str()) {
        found.push(Finding::at(
            EXAMPLES_PATH,
            format!("{place} has no example request: add its row to the table."),
        ));
    }
    let Some(line) = lines.get(&route.operation) else {
        found.push(Finding::at(
            RECORD_PATH,
            format!("{place} is missing from the record of the matrix: run the matrix."),
        ));
        return found;
    };
    if !words::ENTRY_POINTS.contains(&line.entry.as_str()) {
        found.push(Finding::at(
            RECORD_PATH,
            format!(
                "{place} was run through `{}`, which is no entry point the matrix knows ({}).",
                line.entry,
                words::ENTRY_POINTS.join(", ")
            ),
        ));
    }
    if line.method != route.method || line.path != route.path || line.declared != route.declared {
        found.push(Finding::at(
            RECORD_PATH,
            format!(
                "{place} was run as `{} {}` declaring `{}`, but the description says \
                 `{}`: run the matrix again.",
                line.method, line.path, line.declared, route.declared
            ),
        ));
    }
    for actor in actors {
        match line.answers.get(actor) {
            None => found.push(Finding::at(
                RECORD_PATH,
                format!("{place} was not run as `{actor}`."),
            )),
            Some(answer) if !words::ANSWERS.contains(&answer.as_str()) => found.push(Finding::at(
                RECORD_PATH,
                format!("{place} as `{actor}`: `{answer}` is no answer the matrix knows."),
            )),
            Some(_) => {}
        }
    }
    let nobody = line.answers.get(words::NOBODY).map(String::as_str);
    let expected = if route.declared == needs::PUBLIC {
        words::ALLOWED
    } else {
        words::NOT_SIGNED_IN
    };
    if nobody.is_some_and(|answer| answer != expected) {
        found.push(Finding::at(
            RECORD_PATH,
            format!(
                "{place} declares `{}`, so nobody signed in must be `{expected}`, not `{}`.",
                route.declared,
                nobody.unwrap_or_default()
            ),
        ));
    }
    found
}

fn evaluate(spec: &Value, record: Option<&str>, examples: &str) -> Vec<Finding> {
    let routes = routes(spec);
    if routes.is_empty() {
        return vec![Finding::at(SPEC_PATH, "The document has no routes.")];
    }
    let Some(record) = record else {
        return vec![Finding::at(
            RECORD_PATH,
            format!(
                "The record of the matrix is missing. Run the matrix and write it: `{}`.",
                words::write_command()
            ),
        )];
    };
    let (actors, lines, deliveries) = parse(record);
    let mut findings = actor_findings(&actors, &routes);
    findings.extend(delivery_findings(&deliveries));
    let rows = rows(examples);
    for route in &routes {
        findings.extend(route_findings(route, &rows, &lines, &actors));
    }
    let described: BTreeSet<&str> = routes
        .iter()
        .map(|route| route.operation.as_str())
        .collect();
    for operation in lines.keys() {
        if !described.contains(operation.as_str()) {
            findings.push(Finding::at(
                RECORD_PATH,
                format!("The record has a route `{operation}` that the API description does not: run the matrix again."),
            ));
        }
    }
    for operation in rows
        .iter()
        .filter(|operation| !described.contains(operation.as_str()))
    {
        findings.push(Finding::at(
            EXAMPLES_PATH,
            format!(
                "The table has a row for `{operation}`, which is no route of the API description."
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use serde_json::json;

    use super::*;

    fn spec() -> Value {
        json!({"paths": {
            "/api/v1/status": {"get": described("getStatus", needs::PUBLIC)},
            "/api/v1/projects": {"get": described("listProjects", "see-projects")}
        }})
    }

    /// An operation of the description with what it declares.
    fn described(operation: &str, declared: &str) -> Value {
        let mut fields = serde_json::Map::new();
        fields.insert("operationId".to_owned(), operation.into());
        fields.insert(marks::PERMISSION.to_owned(), declared.into());
        Value::Object(fields)
    }

    /// Every actor of a record, and these besides.
    fn actors_with<'a>(extra: &[&'a str], every: &'a [String]) -> Vec<&'a str> {
        let mut all: Vec<&str> = every.iter().map(String::as_str).collect();
        all.extend(extra);
        all
    }

    fn actors_line(extra: &[&str]) -> String {
        let every = every_actor();
        let all = actors_with(extra, &every);
        format!("actors {}\n", all.join(" "))
    }

    fn route_line(
        operation: &str,
        method: &str,
        path: &str,
        declared: &str,
        extra: &[&str],
    ) -> String {
        let nobody = if declared == needs::PUBLIC {
            words::ALLOWED
        } else {
            words::NOT_SIGNED_IN
        };
        let every = every_actor();
        let all = actors_with(extra, &every);
        let answers: Vec<String> = all
            .iter()
            .map(|actor| {
                format!(
                    "{actor}={}",
                    if *actor == words::NOBODY {
                        nobody
                    } else {
                        words::ALLOWED
                    }
                )
            })
            .collect();
        format!(
            "route {operation} {} {method} {path} {declared} : {}\n",
            words::ENTRY_API,
            answers.join(" ")
        )
    }

    /// The `delivery` lines of a record: what each starting role is told through each entry point.
    fn delivery_lines() -> String {
        let mut text = String::new();
        for entry in words::DELIVERY_POINTS {
            for role in StartingRole::ALL {
                let said: Vec<String> = delivery_words(entry, *role)
                    .iter()
                    .map(|(name, word)| format!("{name}={word}"))
                    .collect();
                let _ = writeln!(
                    text,
                    "delivery {entry} {} : {}",
                    words::role_actor(role.code()),
                    said.join(" ")
                );
            }
        }
        text
    }

    fn record(extra: &[&str]) -> String {
        format!(
            "# written by the matrix\n{}{}{}{}",
            actors_line(extra),
            delivery_lines(),
            route_line("getStatus", "GET", "/api/v1/status", needs::PUBLIC, extra),
            route_line(
                "listProjects",
                "GET",
                "/api/v1/projects",
                "see-projects",
                extra
            ),
        )
    }

    const EXAMPLES: &str = "Example::route(\"getStatus\"),\nExample::with(\"listProjects\", &[Quirk::FiltersWhatIsSeen]),\n";

    fn messages(spec: &Value, record: Option<&str>, examples: &str) -> Vec<String> {
        evaluate(spec, record, examples)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The small description, record and table of examples in `tools/checks/fixtures/SEC-MATRIX`.
    fn fixture(kind: &str, name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tools/checks/fixtures/SEC-MATRIX")
            .join(kind)
            .join(name);
        crate::source::normalize(&std::fs::read_to_string(path).unwrap())
    }

    #[test]
    fn good_example_a_record_that_covers_every_route_for_every_actor() {
        let found = messages(&spec(), Some(&record(&[])), EXAMPLES);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn good_example_fixture() {
        let spec: Value = serde_json::from_str(&fixture("good", "api.json")).unwrap();
        let found = messages(
            &spec,
            Some(&fixture("good", "record.txt")),
            &fixture("good", "examples.txt"),
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn bad_example_a_record_that_misses_a_route() {
        let spec: Value = serde_json::from_str(&fixture("bad", "api.json")).unwrap();
        let found = messages(
            &spec,
            Some(&fixture("bad", "record-misses-a-route.txt")),
            &fixture("good", "examples.txt"),
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("missing from the record"), "{found:?}");
    }

    #[test]
    fn bad_example_a_route_that_declares_no_permission() {
        let spec: Value =
            serde_json::from_str(&fixture("bad", "route-without-permission.json")).unwrap();
        let found = messages(
            &spec,
            Some(&fixture("good", "record.txt")),
            &fixture("good", "examples.txt"),
        );
        assert!(
            found.iter().any(|m| m.contains("declares no permission")),
            "{found:?}"
        );
    }

    #[test]
    fn bad_example_a_route_without_an_example_request() {
        let found = messages(
            &spec(),
            Some(&record(&[])),
            "Example::route(\"getStatus\"),\n",
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("no example request"), "{found:?}");
    }

    #[test]
    fn bad_example_a_missing_record_an_actor_that_did_not_run_and_a_stale_line() {
        assert_eq!(messages(&spec(), None, EXAMPLES).len(), 1);
        // One actor missing from the list of actors.
        let fewer = record(&[]).replace(" no-access-on-target", "");
        let found = messages(&spec(), Some(&fewer), EXAMPLES);
        assert!(
            found
                .iter()
                .any(|m| m.contains("does not run the actor `no-access-on-target`")),
            "{found:?}"
        );
        // A route that is gone.
        let stale = format!(
            "{}{}",
            record(&[]),
            route_line("gone", "GET", "/gone", needs::PUBLIC, &[])
        );
        let found = messages(&spec(), Some(&stale), EXAMPLES);
        assert!(found.iter().any(|m| m.contains("`gone`")), "{found:?}");
        // A row for a route that is gone.
        let found = messages(
            &spec(),
            Some(&record(&[])),
            &format!("{EXAMPLES}Example::route(\"gone\"),\n"),
        );
        assert!(
            found.iter().any(|m| m.contains("row for `gone`")),
            "{found:?}"
        );
    }

    #[test]
    fn bad_example_a_route_that_changed_its_declaration_and_an_answer_that_nobody_signed_in_cannot_have()
     {
        let changed =
            record(&[]).replace("/api/v1/projects see-projects", "/api/v1/projects public");
        let found = messages(&spec(), Some(&changed), EXAMPLES);
        assert!(
            found.iter().any(|m| m.contains("run the matrix again")),
            "{found:?}"
        );
        let lax = record(&[]).replace("nobody=not-signed-in", "nobody=allowed");
        let found = messages(&spec(), Some(&lax), EXAMPLES);
        assert!(
            found.iter().any(|m| m.contains("nobody signed in must be")),
            "{found:?}"
        );
    }

    #[test]
    fn bad_example_a_route_run_through_an_entry_point_the_matrix_does_not_know() {
        let other = record(&[]).replacen(" api GET ", " e-mail GET ", 1);
        let found = messages(&spec(), Some(&other), EXAMPLES);
        assert!(
            found
                .iter()
                .any(|m| m.contains("no entry point the matrix knows")),
            "{found:?}"
        );
    }

    #[test]
    fn good_example_the_actors_with_a_key_are_wanted_once_the_description_has_keys() {
        let mut with_keys = spec();
        with_keys["paths"]["/api/v1/access-keys"] =
            json!({"post": described(KEY_ROUTE, needs::OWN_ACCOUNT)});
        let examples = format!("{EXAMPLES}Example::route(\"{KEY_ROUTE}\"),\n");
        // Without the actors the check says so ...
        let record_without = format!(
            "{}{}",
            record(&[]),
            route_line(
                KEY_ROUTE,
                "POST",
                "/api/v1/access-keys",
                needs::OWN_ACCOUNT,
                &[]
            )
        );
        let found = messages(&with_keys, Some(&record_without), &examples);
        assert_eq!(
            found.iter().filter(|m| m.contains("access keys")).count(),
            2,
            "{found:?}"
        );
        // ... and with them it passes.
        let with = format!(
            "{}{}",
            record(&words::KEY_ACTORS),
            route_line(
                KEY_ROUTE,
                "POST",
                "/api/v1/access-keys",
                needs::OWN_ACCOUNT,
                &words::KEY_ACTORS
            )
        );
        let found = messages(&with_keys, Some(&with), &examples);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn bad_example_a_delivery_that_is_missing_or_tells_more_than_the_tables_allow() {
        let missing = record(&[])
            .lines()
            .filter(|line| !line.starts_with("delivery e-mail role-guest "))
            .collect::<Vec<_>>()
            .join("\n");
        let found = messages(&spec(), Some(&missing), EXAMPLES);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("`e-mail` tells `role-guest`"),
            "{found:?}"
        );
        // A guest is shown the author by the label of the role only.
        let more = record(&[]).replace("author=role-only", "author=names");
        let found = messages(&spec(), Some(&more), EXAMPLES);
        assert!(
            found
                .iter()
                .any(|m| m.contains("must have `author=role-only`")),
            "{found:?}"
        );
    }

    #[test]
    fn a_row_that_rustfmt_broke_over_lines_is_still_a_row() {
        let table = "Example::with(
        \"getStatus\",
        &[Quirk::EndsTheSession],
    ),
Example::route(\"x\"),
";
        assert_eq!(
            rows(table),
            BTreeSet::from(["getStatus".to_owned(), "x".to_owned()])
        );
    }
}
