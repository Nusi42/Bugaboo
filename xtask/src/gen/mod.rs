//! Generators: files derived from a single source (coding-standards §1, ADR-0010).
//!
//! Each generator is deterministic and writes already-formatted files, so the format checks pass
//! without a second formatting step.

pub(crate) mod api;
pub(crate) mod bench_budgets;
pub(crate) mod bold_spec;
pub(crate) mod clippy;
pub(crate) mod contrast_spec;
pub(crate) mod editor_schema;
pub(crate) mod favicon;
pub(crate) mod icu;
pub(crate) mod kdl_reader;
pub(crate) mod keep_rules;
pub(crate) mod load_book;
pub(crate) mod made_keys;
pub(crate) mod messages;
pub(crate) mod messages_rust;
pub(crate) mod privacy;
pub(crate) mod release;
pub(crate) mod roles;
pub(crate) mod search_reader;
pub(crate) mod search_types;
pub(crate) mod search_vectors;
pub(crate) mod theme;
pub(crate) mod theme_file;
pub(crate) mod theme_own;
pub(crate) mod theme_rules;
pub(crate) mod theme_selector;
pub(crate) mod time_vectors;
pub(crate) mod ts_types;
pub(crate) mod word_types;
pub(crate) mod word_vectors;

use anyhow::Context as _;

use crate::catalog::Catalog;
use crate::docs;
use crate::repo::Repo;

/// What stands before the name of a generated part of a hand-written page in its first comment.
pub(crate) const BEGIN: &str = "<!-- BEGIN GENERATED ";
/// What stands before the name of a generated part in its last comment.
pub(crate) const END: &str = "<!-- END GENERATED ";

/// `page`, the text of the file `path`, with the text between the comments of its generated part
/// `name` replaced by `body`; `note` is what the first comment says after the name (which command
/// writes the part, from what). The text around the comments is left as it is.
pub(crate) fn replace_part(
    path: &str,
    page: &str,
    name: &str,
    note: &str,
    body: &str,
) -> anyhow::Result<String> {
    let begin = format!("{BEGIN}{name} {note}\n");
    let end = format!("{END}{name} -->\n");
    let start = page
        .find(&format!("{BEGIN}{name} "))
        .with_context(|| format!("{path} has no `{BEGIN}{name} …` comment"))?;
    let line_end = page[start..]
        .find('\n')
        .map(|offset| start + offset + 1)
        .with_context(|| format!("{path}: the comment of `{name}` is cut off"))?;
    let Some(stop) = page[line_end..].find(&end).map(|offset| line_end + offset) else {
        anyhow::bail!("{path} has no `{END}{name} -->` comment after the first one");
    };
    Ok(format!(
        "{}{begin}\n{body}\n\n{}",
        &page[..start],
        &page[stop..]
    ))
}

/// One file a generator produces.
pub(crate) struct Generated {
    /// Repository-relative path with `/`.
    pub(crate) path: &'static str,
    /// The text of the file; empty for a picture.
    pub(crate) content: String,
    /// The bytes of a picture (the icons of the app), which are compared and written as they are.
    pub(crate) bytes: Option<Vec<u8>>,
}

impl Generated {
    pub(crate) fn new(path: &'static str, content: String) -> Self {
        Self {
            path,
            content,
            bytes: None,
        }
    }

    /// A file that is no text, such as a PNG picture.
    pub(crate) fn binary(path: &'static str, bytes: Vec<u8>) -> Self {
        Self {
            path,
            content: String::new(),
            bytes: Some(bytes),
        }
    }

    /// What the file holds, as bytes.
    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.as_deref().unwrap_or(self.content.as_bytes())
    }
}

/// One generator: the files it writes, and how it makes them.
pub(crate) struct Generator {
    /// The name that `cargo xtask gen <name>` takes.
    pub(crate) name: &'static str,
    /// What it does, in one line.
    pub(crate) help: &'static str,
    /// The paths it writes, without producing them. META-COVERAGE counts these as generated.
    pub(crate) paths: fn() -> Vec<&'static str>,
    /// The files, as they should be.
    pub(crate) generate: fn(&Repo, &Catalog) -> anyhow::Result<Vec<Generated>>,
}

/// The name of the generator that builds the HTML pages (`cargo xtask docs` is its short form).
pub(crate) const DOCS: &str = "docs";

/// Every generator, once. A generated file in the repository is written by one of these;
/// DOC-GENERATED compares all of them with the disk, `cargo xtask gen <name>` writes one, and
/// META-COVERAGE counts their paths as generated.
pub(crate) const GENERATORS: [Generator; 18] = [
    Generator {
        name: DOCS,
        help: "The commentable HTML pages from the Markdown sources and the check catalogue.",
        paths: docs::generated_paths,
        generate: docs::generate,
    },
    Generator {
        name: "theme",
        help: "The style sheet, the TypeScript names and the Rust theme choices from design/theme.kdl and the theme files of design/themes/.",
        paths: theme::output_paths,
        generate: |repo, _| theme::outputs(repo),
    },
    Generator {
        name: "messages",
        help: "Typed message keys from messages/en.json.",
        paths: messages::output_paths,
        generate: |repo, _| messages::outputs(repo),
    },
    Generator {
        name: "privacy",
        help: "The personal-data page docs/privacy/personal-data.md from the marks in the code.",
        paths: || vec![privacy::OUTPUT],
        generate: |repo, _| privacy::generate(repo),
    },
    Generator {
        name: "roles",
        help: "The tables of permissions and starting roles in architecture section 7, from bb-policy.",
        paths: || vec![roles::PAGE],
        generate: |repo, _| roles::generate(repo),
    },
    Generator {
        name: "clippy",
        help: "The clippy.toml of the crates that do no I/O, from the root file and the list of what reaches the world.",
        paths: clippy::output_paths,
        generate: |repo, _| clippy::generate(repo),
    },
    Generator {
        name: "api",
        help: "The API description, the browser client's types and the cookie list, from bb-api.",
        paths: api::output_paths,
        generate: |repo, _| api::generate(repo),
    },
    Generator {
        name: "word-types",
        help: "The TypeScript types of the input and the output of the wording in bb-wasm, from the Rust types of bb-core.",
        paths: || vec![word_types::OUTPUT, word_types::READABILITY_OUTPUT],
        generate: |repo, _| word_types::generate(repo),
    },
    Generator {
        name: "word-vectors",
        help: "The test vectors of the wording of values (tools/testdata/value-words.json), from the code of bb-core that the server runs.",
        paths: || vec![word_vectors::OUTPUT],
        generate: |_, _| word_vectors::generate(),
    },
    Generator {
        name: "release",
        help: "The public keys and the supported versions in SECURITY.md, from bb_core::release and the release metadata of Cargo.toml.",
        paths: || vec![release::PAGE],
        generate: |repo, _| release::generate(repo),
    },
    Generator {
        name: "keep-rules",
        help: "The table of Keep and delete rules in the user docs (userDocs/privacy/keep-and-delete.md), from bb_core::keeping.",
        paths: || vec![keep_rules::OUTPUT],
        generate: |_, _| Ok(keep_rules::generate()),
    },
    Generator {
        name: "time-vectors",
        help: "The test vectors of the worked-out Time left (tools/testdata/time-left.json), from the code of bb-core that the server runs.",
        paths: || vec![time_vectors::OUTPUT],
        generate: |_, _| time_vectors::generate(),
    },
    Generator {
        name: "editor-schema",
        help: "The schema of the page editor and the types of its document, from the one list of nodes and marks in bb-markdown.",
        paths: || vec![editor_schema::OUTPUT],
        generate: |repo, _| editor_schema::generate(repo),
    },
    Generator {
        name: "search-types",
        help: "The TypeScript types of the input and the output of the search language in bb-wasm-search, from the Rust types of bb-searchlang.",
        paths: || vec![search_types::OUTPUT],
        generate: |repo, _| search_types::generate(repo),
    },
    Generator {
        name: "search-reader",
        help: "The Rust code that reads a tree and the readable fields of bb-searchlang from JSON in the module of the browser, from the types themselves.",
        paths: || vec![search_reader::OUTPUT],
        generate: |repo, _| search_reader::generate(repo),
    },
    Generator {
        name: "search-vectors",
        help: "The test vectors of the search language (tools/testdata/search-vectors.json), from the code of bb-searchlang that the server runs.",
        paths: || vec![search_vectors::OUTPUT],
        generate: |repo, _| search_vectors::generate(repo),
    },
    Generator {
        name: "load-book",
        help: "The TypeScript types of the book of a load run, from its Rust types in bb-load-check.",
        paths: || vec![load_book::OUTPUT],
        generate: |repo, _| load_book::generate(repo),
    },
    Generator {
        name: "bench-budgets",
        help: "The budgets of the benchmarks as a TypeScript constant, from tools/checks/perf-bench.toml.",
        paths: || vec![bench_budgets::FILE],
        generate: |repo, _| bench_budgets::generate(repo),
    },
];

/// The names of the generators with their help, for the command line.
pub(crate) fn possible_values() -> clap::builder::PossibleValuesParser {
    clap::builder::PossibleValuesParser::new(
        GENERATORS.iter().map(|generator| {
            clap::builder::PossibleValue::new(generator.name).help(generator.help)
        }),
    )
}

/// The generator called `name`.
pub(crate) fn named(name: &str) -> anyhow::Result<&'static Generator> {
    GENERATORS
        .iter()
        .find(|generator| generator.name == name)
        .with_context(|| format!("there is no generator called `{name}`"))
}

/// The paths of everything the generators produce, without producing it.
pub(crate) fn all_paths() -> Vec<&'static str> {
    GENERATORS
        .iter()
        .flat_map(|generator| (generator.paths)())
        .collect()
}

/// Writes the files of the generator called `name`; returns the paths that changed.
pub(crate) fn write_named(
    repo: &Repo,
    catalog: &Catalog,
    name: &str,
) -> anyhow::Result<Vec<String>> {
    let generator = named(name)?;
    write_all(repo, &(generator.generate)(repo, catalog)?)
}

/// Writes the files (only when they changed) and returns the paths that were written.
pub(crate) fn write_all(repo: &Repo, files: &[Generated]) -> anyhow::Result<Vec<String>> {
    let mut written = Vec::new();
    for file in files {
        let path = repo.path(file.path);
        if std::fs::read(&path).is_ok_and(|current| current == file.as_bytes()) {
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .with_context(|| format!("could not create {}", folder.display()))?;
        }
        std::fs::write(&path, file.as_bytes())
            .with_context(|| format!("could not write {}", path.display()))?;
        written.push(file.path.to_owned());
    }
    Ok(written)
}
