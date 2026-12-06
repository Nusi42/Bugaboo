//! SEC-MATRIX, restricted documents (DOC-03, PRIV-13, ADR-0051, decision 7): every route of
//! documents in the API description has a `restricted` line in the record that says the member of
//! a restricted folder's group was let in and the outsider was told that nothing is there; beside
//! it the property test that tries random trees with random restrictions exists, is declared and
//! is not switched off. So does the property test of the chips of a page (DOC-04), which tries
//! many readers at once: a chip shows only an issue its reader sees.

use bb_api_words::sec_matrix::{self as words, RECORD_PATH};
use serde_json::Value;

use super::Finding;
use super::api_spec;
use super::sec_matrix::said_lines;

/// A property test of documents that must be there.
pub(super) struct PropertyTest {
    /// What it proves, as its findings name it.
    what: &'static str,
    /// Its file.
    pub(super) path: &'static str,
    /// The module list that declares it.
    pub(super) modules: &'static str,
    /// Its module in that list.
    module: &'static str,
    /// Its name.
    test: &'static str,
}

/// The module list of the tests of the server over HTTP.
const SIGN_IN_TESTS: &str = "crates/bb-server/src/tests/sign_in/mod.rs";

/// The property test of restricted documents.
pub(super) const RESTRICTED: PropertyTest = PropertyTest {
    what: "restricted documents",
    path: "crates/bb-server/src/tests/sign_in/documents_restricted_property.rs",
    modules: SIGN_IN_TESTS,
    module: "mod documents_restricted_property;",
    test: "doc_03_nothing_tells_of_a_restricted_document",
};

/// The property test of the chips of a page.
pub(super) const CHIPS: PropertyTest = PropertyTest {
    what: "the chips of a page",
    path: "crates/bb-server/src/tests/sign_in/document_pages_http.rs",
    modules: SIGN_IN_TESTS,
    module: "mod document_pages_http;",
    test: "doc_04_a_chip_shows_only_an_issue_the_reader_sees",
};

/// What switches a test off.
const SWITCHED_OFF: &str = "#[ignore";

/// The operation IDs of the routes of documents in the API description.
fn document_routes(spec: &Value) -> Vec<String> {
    api_spec::operations(spec)
        .into_iter()
        .flatten()
        .filter(|operation| words::is_document_route(operation.path))
        .filter_map(|operation| operation.text("operationId").map(str::to_owned))
        .collect()
}

/// What the record and the property test say of restricted documents. `tests` is the file of the
/// property test and the module list, when they could be read.
pub(super) fn restricted_findings(
    spec: &Value,
    record: &str,
    tests: Option<(&str, &str)>,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let lines = said_lines(record, words::RESTRICTED_LINE);
    for route in document_routes(spec) {
        let Some((_, said)) = lines.iter().find(|(head, _)| *head == route) else {
            found.push(Finding::at(
                RECORD_PATH,
                format!(
                    "The route `{route}` has no `restricted` line in the record: run the matrix."
                ),
            ));
            continue;
        };
        for (who, wanted) in [
            (words::RESTRICTED_MEMBER, words::ALLOWED),
            (words::RESTRICTED_OUTSIDER, words::NOT_FOUND),
        ] {
            if said.get(who).map(String::as_str) != Some(wanted) {
                found.push(Finding::at(
                    RECORD_PATH,
                    format!(
                        "The route `{route}` must say `{who}={wanted}` for a restricted folder: \
                         nothing tells an outsider of a restricted document (DOC-03)."
                    ),
                ));
            }
        }
    }
    found.extend(property_findings(&RESTRICTED, tests));
    found
}

/// What the files of the property test `wanted` say: `tests` is its file and its module list, when
/// they could be read.
pub(super) fn property_findings(
    wanted: &PropertyTest,
    tests: Option<(&str, &str)>,
) -> Vec<Finding> {
    let what = wanted.what;
    let Some((property, modules)) = tests else {
        return vec![Finding::at(
            wanted.path,
            format!("The property test of {what} is missing."),
        )];
    };
    let mut found = Vec::new();
    if !modules.lines().any(|line| line.trim() == wanted.module) {
        found.push(Finding::at(
            wanted.modules,
            format!(
                "`{}` is not declared, so its property test does not run.",
                wanted.module
            ),
        ));
    }
    if !property.contains(&format!("fn {}(", wanted.test)) {
        found.push(Finding::at(
            wanted.path,
            format!("The property test `{}` is missing.", wanted.test),
        ));
    }
    if property.contains(SWITCHED_OFF) {
        found.push(Finding::at(
            wanted.path,
            format!("The property test of {what} is switched off."),
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use serde_json::json;

    use super::*;

    fn spec() -> Value {
        json!({"paths": {
            "/api/v1/projects/{project}/documents": {"get": {"operationId": "listDocuments"}},
            "/api/v1/document-files/{file}": {"get": {"operationId": "downloadDocumentFile"}},
            "/api/v1/projects": {"get": {"operationId": "listProjects"}},
        }})
    }

    fn record(outsider: &str) -> String {
        ["listDocuments", "downloadDocumentFile"]
            .iter()
            .fold(String::new(), |mut text, route| {
                let _ = writeln!(
                    text,
                    "restricted {route} : member=allowed outsider={outsider}"
                );
                text
            })
    }

    fn property() -> String {
        let test = RESTRICTED.test;
        format!("#[tokio::test]\nasync fn {test}() -> TestResult {{}}\n")
    }

    fn messages(record: &str, tests: Option<(&str, &str)>) -> Vec<String> {
        restricted_findings(&spec(), record, tests)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn good_example_an_outsider_finds_nothing_and_the_property_test_runs() {
        let found = messages(
            &record(words::NOT_FOUND),
            Some((&property(), RESTRICTED.module)),
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn bad_example_an_outsider_is_told_that_a_restricted_document_exists() {
        let found = messages(
            &record(words::FORBIDDEN),
            Some((&property(), RESTRICTED.module)),
        );
        assert_eq!(found.len(), 2, "{found:?}");
        let missing = record(words::NOT_FOUND).replace("restricted listDocuments", "other");
        let found = messages(&missing, Some((&property(), RESTRICTED.module)));
        assert!(found[0].contains("listDocuments"), "{found:?}");
    }

    #[test]
    fn bad_example_a_property_test_that_is_missing_or_switched_off() {
        let good = record(words::NOT_FOUND);
        assert_eq!(messages(&good, None).len(), 1);
        let other = property().replace(RESTRICTED.test, "another_test");
        let found = messages(&good, Some((&other, RESTRICTED.module)));
        assert!(found[0].contains(RESTRICTED.test), "{found:?}");
        let off = format!("#[ignore = \"slow\"]\n{}", property());
        let found = messages(&good, Some((&off, RESTRICTED.module)));
        assert!(found[0].contains("switched off"), "{found:?}");
        let found = messages(&good, Some((&property(), "")));
        assert!(found[0].contains("not declared"), "{found:?}");
    }

    #[test]
    fn good_and_bad_examples_of_the_property_test_of_chips() {
        let property = format!(
            "#[tokio::test]\nasync fn {}() -> TestResult {{}}\n",
            CHIPS.test
        );
        let found = property_findings(&CHIPS, Some((&property, CHIPS.module)));
        assert!(found.is_empty());
        let off = format!("#[ignore = \"slow\"]\n{property}");
        let found = property_findings(&CHIPS, Some((&off, CHIPS.module)));
        assert!(
            found[0]
                .message
                .contains("the chips of a page is switched off")
        );
        let found = property_findings(&CHIPS, Some((&property, "")));
        assert!(found[0].message.contains("not declared"));
        assert_eq!(property_findings(&CHIPS, None).len(), 1);
    }
}
