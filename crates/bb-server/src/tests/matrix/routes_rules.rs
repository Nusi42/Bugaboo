//! The tests of the rules of the matrix itself (SEC-MATRIX): every route has a row, the expectation
//! refuses and hides as the tables say, and a reply `request.invalid` is not counted as let in
//! (M10-F206).

use axum::http::StatusCode;
use bb_api::openapi::operations;
use bb_app::access::StartingRole;
use bb_testing::Failure;

use super::actors::Actor;
use super::examples::{EXAMPLES, Example, INVALID_REQUEST, Quirk};
use super::routes::{Expect, expectation, seen_for};
use crate::sign_in_tests::http::Reply;

#[test]
fn every_route_of_the_description_has_a_row_and_every_row_a_route() {
    let described: std::collections::BTreeSet<&str> =
        operations().iter().map(|route| route.id.as_str()).collect();
    let rows: std::collections::BTreeSet<&str> =
        EXAMPLES.iter().map(|example| example.operation).collect();
    assert_eq!(
        described.difference(&rows).collect::<Vec<_>>(),
        Vec::<&&str>::new(),
        "routes without a row in examples.rs"
    );
    assert_eq!(
        rows.difference(&described).collect::<Vec<_>>(),
        Vec::<&&str>::new(),
        "rows without a route"
    );
}

#[test]
fn the_expectation_is_a_refusal_for_a_person_who_lacks_the_permission_and_hides_what_they_may_not_know()
-> Result<(), Failure> {
    let find = |operation: &str| {
        operations()
            .iter()
            .find(|route| route.id == operation)
            .zip(
                EXAMPLES
                    .iter()
                    .find(|example| example.operation == operation),
            )
            .map(|(route, example)| (route, *example))
            .ok_or("no such route")
    };
    let (rename, rename_example) = find("changeProject")?;
    let lacks = Actor::Role(StartingRole::Viewer);
    assert_eq!(
        expectation(lacks, rename, &rename_example),
        Expect::Forbidden
    );
    assert_eq!(
        expectation(Actor::LeadOnSiblingOnly, rename, &rename_example),
        Expect::NotFound
    );
    assert_eq!(
        expectation(Actor::Nobody, rename, &rename_example),
        Expect::NotSignedIn
    );
    // Under a *No access* a lead keeps deciding roles, so they know the project: refused, not
    // hidden; but what is inside the project is hidden from them.
    assert_eq!(
        expectation(Actor::NoAccessUnderLead, rename, &rename_example),
        Expect::Forbidden
    );
    let (read, read_example) = find("getProject")?;
    assert_eq!(
        expectation(Actor::NoAccessUnderLead, read, &read_example),
        Expect::NotFound
    );
    let (list, list_example) = find("listProjects")?;
    assert_eq!(
        expectation(Actor::NoRole, list, &list_example),
        Expect::Allowed,
        "M2-F30: the list filters what is seen"
    );
    Ok(())
}

#[test]
fn m10_f206_a_route_that_answers_request_invalid_is_not_counted_as_let_in() {
    let reply = |code: &str| Reply {
        status: StatusCode::BAD_REQUEST,
        headers: axum::http::HeaderMap::new(),
        body: serde_json::json!({"code": code}),
    };
    let plain = EXAMPLES
        .iter()
        .find(|example| example.operation == "listProjects")
        .copied()
        .unwrap_or_else(|| Example::route("listProjects"));
    let anyone = Actor::Role(StartingRole::Viewer);
    assert_eq!(
        seen_for(&reply(INVALID_REQUEST), &plain, anyone),
        Expect::Invalid
    );
    assert_eq!(
        seen_for(&reply("edit.lock-lost"), &plain, anyone),
        Expect::Allowed
    );
    let names_it = Example::with("listProjects", &[Quirk::AlsoAnswers(INVALID_REQUEST)]);
    assert_eq!(
        seen_for(&reply(INVALID_REQUEST), &names_it, anyone),
        Expect::Allowed
    );
    // A row that names the answer for some actors lets in only those.
    let for_guests = Example::with(
        "listProjects",
        &[Quirk::AlsoAnswersFor(
            INVALID_REQUEST,
            &[Actor::Role(StartingRole::Guest)],
        )],
    );
    assert_eq!(
        seen_for(
            &reply(INVALID_REQUEST),
            &for_guests,
            Actor::Role(StartingRole::Guest)
        ),
        Expect::Allowed
    );
    assert_eq!(
        seen_for(&reply(INVALID_REQUEST), &for_guests, anyone),
        Expect::Invalid
    );
}
