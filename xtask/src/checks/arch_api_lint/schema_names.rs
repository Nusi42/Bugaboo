//! The fifth rule of ARCH-API-LINT: two types of the API that derive `ToSchema` under one name.
//!
//! The API description names each schema after its type (or after `#[schema(as = …)]`), so two types
//! of one name in different modules collapse into one schema: the description then keeps one of them,
//! and the browser is told the wrong shape for the other's route. The generated description cannot
//! show this, so the rule reads the Rust sources of the API.

use std::collections::BTreeMap;

use syn::{Attribute, Item, Meta};

use super::super::Finding;

/// The folder of the types of the API.
pub(super) const API_SOURCES: &str = "crates/bb-api/src/";

/// Whether the attributes derive `ToSchema`.
fn derives_schema(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("derive")
            && matches!(&attribute.meta, Meta::List(list) if list.tokens.to_string().split(',').any(|name| name.trim().ends_with("ToSchema")))
    })
}

/// The name a `#[schema(as = …)]` gives the schema, if one does: the last part of its path.
fn renamed(attributes: &[Attribute]) -> Option<String> {
    attributes.iter().find_map(|attribute| {
        if !attribute.path().is_ident("schema") {
            return None;
        }
        let Meta::List(list) = &attribute.meta else {
            return None;
        };
        let text = list.tokens.to_string();
        let (_, rest) = text.split_once("as =")?;
        let path = rest.split(',').next()?.trim();
        path.rsplit("::").next().map(|name| name.trim().to_owned())
    })
}

/// The schema names the items of one file give, or `None` when the file is not Rust that parses.
fn schema_names(text: &str) -> Option<Vec<String>> {
    let file = syn::parse_file(text).ok()?;
    let names = file
        .items
        .iter()
        .filter_map(|item| {
            let (attributes, ident) = match item {
                Item::Struct(item) => (&item.attrs, &item.ident),
                Item::Enum(item) => (&item.attrs, &item.ident),
                _ => return None,
            };
            derives_schema(attributes)
                .then(|| renamed(attributes).unwrap_or_else(|| ident.to_string()))
        })
        .collect();
    Some(names)
}

/// A finding for every schema name that two types of the API give, and for every file of the API
/// that does not parse: its types cannot be read, so it fails rather than count as having none.
pub(super) fn schema_name_findings(sources: &[(String, String)]) -> Vec<Finding> {
    let mut seen: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut findings = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(path, _)| path.starts_with(API_SOURCES))
    {
        let Some(names) = schema_names(text) else {
            findings.push(Finding::at(
                path,
                "This file of the API is not Rust that parses, so the schema names of its types cannot be read.",
            ));
            continue;
        };
        for name in names {
            seen.entry(name).or_default().push(path);
        }
    }
    findings.extend(
        seen.into_iter()
            .filter(|(_, paths)| paths.len() > 1)
            .map(|(name, paths)| {
                Finding::at(
                    paths[1],
                    format!(
                        "Two types of the API are the schema `{name}` ({}): the API description keeps only one of them. Give one a name of its own, or `#[schema(as = …)]`.",
                        paths.join(", ")
                    ),
                )
            }),
    );
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str, text: &str) -> (String, String) {
        (format!("{API_SOURCES}{path}"), text.to_owned())
    }

    #[test]
    fn bad_example_two_types_of_one_name_collapse_into_one_schema() {
        let sources = [
            source(
                "api/relations.rs",
                "#[derive(Serialize, ToSchema)]\npub(crate) struct RelatedIssueItem { a: i64 }",
            ),
            source(
                "api/document_links.rs",
                "#[derive(Serialize, utoipa::ToSchema)]\npub(crate) struct RelatedIssueItem { b: i64 }",
            ),
        ];
        let findings = schema_name_findings(&sources);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("`RelatedIssueItem`"));
    }

    #[test]
    fn bad_example_a_file_that_does_not_parse_fails() {
        let sources = [source("api/broken.rs", "pub(crate) struct Broken {")];
        let findings = schema_name_findings(&sources);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("not Rust that parses"));
    }

    #[test]
    fn good_example_types_of_one_name_with_schemas_of_their_own() {
        let sources = [
            source(
                "api/relations.rs",
                "#[derive(Serialize, ToSchema)]\npub(crate) struct RelatedIssueItem { a: i64 }",
            ),
            source(
                "api/document_links.rs",
                "#[derive(Serialize, ToSchema)]\n#[schema(as = DocumentIssueItem)]\npub(crate) struct RelatedIssueItem { b: i64 }",
            ),
            source(
                "api/other.rs",
                "#[derive(Serialize)]\npub(crate) struct RelatedIssueItem { c: i64 }",
            ),
            (
                "crates/bb-app/src/x.rs".to_owned(),
                "#[derive(ToSchema)]\nstruct RelatedIssueItem;".to_owned(),
            ),
        ];
        assert!(schema_name_findings(&sources).is_empty());
    }
}
