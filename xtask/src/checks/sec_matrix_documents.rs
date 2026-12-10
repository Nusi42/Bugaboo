//! SEC-MATRIX, restricted documents (DOC-03, PRIV-13, ADR-0051, decision 7): every route of
//! documents in the API description has a `restricted` line in the record that says the member of
//! a restricted folder's group was let in and the outsider was told that nothing is there; beside
//! it the property test that tries random trees with random restrictions exists, is declared and
//! is not switched off. So does the property test of the chips of a page (DOC-04), which tries
//! many readers at once: a chip shows only an issue its reader sees.

use bb_api_words::sec_matrix::{self as words, RECORD_PATH};
use bb_policy::StartingRole;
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

/// The operation IDs of the routes of documents in the API description, each with whether it
/// changes something (any method but `GET`).
fn document_routes(spec: &Value) -> Vec<(String, bool)> {
    api_spec::operations(spec)
        .into_iter()
        .flatten()
        .filter(|operation| words::is_document_route(operation.path))
        .filter_map(|operation| {
            let changes = operation.method != "GET";
            operation
                .text("operationId")
                .map(|id| (id.to_owned(), changes))
        })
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
    for (route, changes) in document_routes(spec) {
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
        let agent = said.get(words::RESTRICTED_AGENT).map(String::as_str);
        let refused = matches!(
            agent,
            Some(words::FORBIDDEN | words::NOT_FOUND | words::NOT_FOR_KEYS)
        );
        if changes && !refused {
            found.push(Finding::at(
                RECORD_PATH,
                format!(
                    "The route `{route}` must refuse the agent (`{}=forbidden`): an agent changes \
                     documents only through its tools (ADR-0029, amendment M11).",
                    words::RESTRICTED_AGENT
                ),
            ));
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

/// What the record says AI is given of documents (DOC-09, AI-03): every starting role has an
/// `ai-document` line through the assistant and through an app, and an agent with a running attempt
/// one through an app; on none of them is a page kept from AI or hidden from the person given
/// (`allowed`), named by a search, or made in the folder kept from AI.
pub(super) fn ai_document_findings(record: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let lines = said_lines(record, words::AI_DOCUMENT_LINE);
    let actors = words::AI_DOCUMENT_ENTRIES
        .iter()
        .flat_map(|entry| {
            StartingRole::ALL
                .iter()
                .map(move |role| (*entry, words::role_actor(role.code())))
        })
        .chain([(words::ENTRY_MCP, words::AGENT_WITH_AN_ATTEMPT.to_owned())]);
    for (entry, actor) in actors {
        let place = format!("`{entry}` for `{actor}`");
        let Some((_, said)) = lines
            .iter()
            .find(|(head, _)| *head == format!("{entry} {actor}"))
        else {
            found.push(Finding::at(
                RECORD_PATH,
                format!("The `ai-document` line of {place} is missing: run the matrix."),
            ));
            continue;
        };
        let refused = |column: &str| {
            matches!(
                said.get(column).map(String::as_str),
                Some(words::NOT_FOUND | words::FORBIDDEN)
            )
        };
        let wrong: Vec<String> = [
            words::AI_DOCUMENT_KEPT,
            words::AI_DOCUMENT_HIDDEN,
            words::AI_DOCUMENT_CREATE,
        ]
        .into_iter()
        .filter(|column| !refused(column))
        .map(|column| format!("`{column}=not-found` or `{column}=forbidden`"))
        .chain(
            (said.get(words::AI_DOCUMENT_SEARCH).map(String::as_str) == Some(words::PRESENT))
                .then(|| format!("no `{}={}`", words::AI_DOCUMENT_SEARCH, words::PRESENT)),
        )
        .collect();
        for wanted in wrong {
            found.push(Finding::at(
                RECORD_PATH,
                format!(
                    "The `ai-document` line of {place} must say {wanted}: AI is never given, \
                     shown or let write into a page kept from AI or hidden from the person (DOC-09)."
                ),
            ));
        }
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
                    "restricted {route} : member=allowed outsider={outsider} agent=forbidden"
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
    fn bad_example_an_agent_changes_a_document_on_the_routes() {
        let spec = json!({"paths": {
            "/api/v1/projects/{project}/documents": {"post": {"operationId": "createDocument"}},
        }});
        let record = |agent: &str| {
            format!("restricted createDocument : member=allowed outsider=not-found agent={agent}\n")
        };
        let tests = Some((property(), RESTRICTED.module.to_owned()));
        let messages = |record: &str| -> Vec<String> {
            let tests = tests
                .as_ref()
                .map(|(file, module)| (file.as_str(), module.as_str()));
            restricted_findings(&spec, record, tests)
                .into_iter()
                .map(|finding| finding.message)
                .collect()
        };
        assert!(messages(&record(words::FORBIDDEN)).is_empty());
        let found = messages(&record(words::ALLOWED));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("must refuse the agent"), "{found:?}");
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

    fn ai_record(kept: &str) -> String {
        let mut text = String::new();
        for entry in words::AI_DOCUMENT_ENTRIES {
            for role in StartingRole::ALL {
                let actor = words::role_actor(role.code());
                let _ = writeln!(
                    text,
                    "ai-document {entry} {actor} : open=allowed kept={kept} hidden=not-found \
                     search=absent create=forbidden"
                );
            }
        }
        let _ = writeln!(
            text,
            "ai-document mcp {} : open=allowed kept={kept} hidden=not-found search=absent \
             create=not-found",
            words::AGENT_WITH_AN_ATTEMPT
        );
        text
    }

    #[test]
    fn good_example_ai_is_never_given_a_page_kept_from_it_or_hidden() {
        assert!(ai_document_findings(&ai_record(words::NOT_FOUND)).is_empty());
    }

    #[test]
    fn bad_example_ai_is_given_a_page_kept_from_it() {
        let found = ai_document_findings(&ai_record(words::ALLOWED));
        assert_eq!(
            found.len(),
            StartingRole::ALL.len() * words::AI_DOCUMENT_ENTRIES.len() + 1
        );
        assert!(found[0].message.contains("kept=not-found"));
        let missing = ai_record(words::NOT_FOUND).replacen("ai-document mcp", "gone", 1);
        let found = ai_document_findings(&missing);
        assert!(found[0].message.contains("is missing"));
    }
}
