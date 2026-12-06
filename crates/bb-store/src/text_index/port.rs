//! The port of the full-text search: the part of a search statement that matches words (ADR-0016,
//! amendment M5). Pure query-builder code, no access to a database, so the compiler of the search
//! (WP-04) and its tests call it without one.
//!
//! The port matches and nothing else. Who may see what is decided in one place, the compiler:
//! it puts [`text_issues`] (or [`text_of_issue`]) in a condition on `issue` beside its visibility
//! predicates (the issue, its project, and for a search in a field that the field is readable in
//! the project and for the type of that issue), and so a hit never comes from a text the reader
//! may not see. The port never reads a permission.
//!
//! An issue matches when every word of the search is in some text of the scope, not necessarily
//! the same one (a title with "login" and a comment with "error" find `login error`): one
//! sub-select for each word, all in the one statement of the search. The order is not the port's
//! either: "title hits first, then the newest" (ADR-0016, amendment M5) is asked by the compiler
//! with the scope [`TextScope::Source`] on the title, with no ranking function, so both databases
//! give the same order.
//!
//! The cost of one search is bounded here, for a caller that did not run the checker: a word that
//! comes twice counts once (`search_words`), no more than [`MAX_CONTAINS_WORDS`] words are looked
//! up, a start of fewer than `MIN_PREFIX_CHARS` letters is looked up as the whole word, and a word
//! over `MAX_WORD_BYTES` (which the checker refuses, and which the index never keeps) matches
//! nothing instead of reaching the database.

use bb_core::id::FieldId;
use bb_core::text_index::TextSource;
use bb_core::text_words::SearchWord;
use bb_searchlang::MAX_CONTAINS_WORDS;
use sea_query::{Alias, BinOper, Expr, ExprTrait as _, Func, Query, SelectStatement, SimpleExpr};

use bb_app::search::WithheldText;

use crate::comments::trashed_comments;
use crate::db::{Dialect, StoredId as _};
use crate::schema::{TextIndexExtra, TextIndexRow};

/// Where a search looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextScope {
    /// A bare `contains`: titles, descriptions, comments and file names; never own fields.
    Everywhere,
    /// A bare `contains` for the AI: the same, without the title or the description that an
    /// administrator kept from AI (AI-03). A bare `contains` finds an issue by what it says in
    /// these, so leaving the field out of the answer is not enough.
    EverywhereBut(WithheldText),
    /// `<field> contains`: the rows of that own long-text field only. The index holds the value
    /// of every issue whatever the rules of the field, so the compiler must add, in the same
    /// statement, that the field is readable in the project and shown for the type of the issue.
    Field(FieldId),
    /// `title contains` and `description contains`: the rows of that one built-in source of an
    /// issue, or the names of folders and documents ([`TextSource::Name`]). Every word must be in
    /// that one text.
    Source(TextSource),
    /// *Search documents*: the names of folders and documents, the pages and the texts inside
    /// files (DOC-05). Who may see a folder or a document is the search's, as for issues.
    Documents,
}

/// Whose texts a search finds: the column of the row of the index that names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOwner {
    /// Issues.
    Issue,
    /// Folders of documents.
    Folder,
    /// Pages and files: their names and pages.
    Document,
    /// The contents of files: the text inside them.
    Content,
}

impl TextOwner {
    /// The column of a row of the index that names the owner.
    const fn column(self) -> TextIndexRow {
        match self {
            Self::Issue => TextIndexRow::Issue,
            Self::Folder => TextIndexRow::Folder,
            Self::Document => TextIndexRow::Document,
            Self::Content => TextIndexRow::Content,
        }
    }
}

/// What to find.
#[derive(Clone, Copy, Debug)]
pub struct TextSearch<'a> {
    /// The prepared words (`bb_core::text_words::search_words`); every one must be in the scope.
    /// No words match nothing.
    pub words: &'a [SearchWord],
    /// Where to look.
    pub scope: TextScope,
}

/// One word as it is looked up: the text, and whether it matches by its start.
type Lookup<'a> = (&'a str, bool);

/// The conditions on a row of the index that make it one of the texts of an owner that has the
/// first word in the scope and that also has every other word in the scope. No words match
/// nothing.
fn row_conditions(dialect: Dialect, search: &TextSearch<'_>, owner: TextOwner) -> Vec<SimpleExpr> {
    let words = lookups(search.words);
    // A word the index does not keep (`MAX_WORD_BYTES`) is in no text, and the issue must have every
    // word: nothing matches. The database never sees it, for PostgreSQL refuses a lexeme that long.
    let kept = search
        .words
        .iter()
        .take(MAX_CONTAINS_WORDS)
        .all(|word| !word.is_too_long());
    let Some((first, rest)) = words.split_first().filter(|_| kept) else {
        return vec![Expr::val(1).eq(0)];
    };
    let mut conditions = vec![word_matches(dialect, *first), in_scope(search.scope)];
    for word in rest {
        conditions.push(Expr::col(owner.column()).in_subquery(owners_with(
            dialect,
            *word,
            &in_scope(search.scope),
            owner,
        )));
    }
    conditions
}

/// The issues that match, one row for each text of theirs that does (`SELECT issue FROM
/// text_index WHERE …`), for a condition `issue.id IN (…)` that asks about all issues at once: the
/// database makes the set once. An issue is in it as often as it has texts that match.
#[must_use]
pub fn text_issues(dialect: Dialect, search: &TextSearch<'_>) -> SelectStatement {
    text_owners(dialect, search, TextOwner::Issue)
}

/// One condition for each word of a search on a record of an outer statement: that the record has
/// the word in a text of one of `owners`, each a column of the outer statement (the ID of a folder
/// or document, the content of a file), the kind of owner it names, and the scope. A record has
/// every word when all of them hold, each in any of its texts (a name with "login" and a file with
/// "error" find `login error`). The words are bounded as for issues; no words, or one the index does
/// not keep, match nothing.
#[must_use]
pub fn words_in_any(
    dialect: Dialect,
    words: &[SearchWord],
    owners: &[(SimpleExpr, TextOwner, TextScope)],
) -> Vec<SimpleExpr> {
    let kept = words
        .iter()
        .take(MAX_CONTAINS_WORDS)
        .all(|word| !word.is_too_long());
    let looked_up = lookups(words);
    if !kept || looked_up.is_empty() {
        return vec![Expr::val(1).eq(0)];
    }
    looked_up
        .into_iter()
        .map(|word| {
            owners
                .iter()
                .map(|(outer, owner, scope)| {
                    outer
                        .clone()
                        .in_subquery(owners_with(dialect, word, &in_scope(*scope), *owner))
                })
                .reduce(sea_query::ExprTrait::or)
                .unwrap_or_else(|| Expr::val(1).eq(0))
        })
        .collect()
}

/// The owners of one kind that match (`SELECT <owner> FROM text_index WHERE …`), as
/// [`text_issues`] answers the issues.
#[must_use]
fn text_owners(dialect: Dialect, search: &TextSearch<'_>, owner: TextOwner) -> SelectStatement {
    let mut select = Query::select();
    // The rows of the other owners have none here: a `NOT IN` over a set with a NULL in it holds
    // for nothing.
    select
        .column(owner.column())
        .from(TextIndexRow::Table)
        .and_where(Expr::col(owner.column()).is_not_null());
    for condition in row_conditions(dialect, search, owner) {
        select.and_where(condition);
    }
    select
}

/// The condition that a row of the index has this word and is of the scope: the texts of the hits
/// that hold the first word, which the piece of a hit is cut from.
#[must_use]
pub fn row_has_word(dialect: Dialect, word: &SearchWord, scope: TextScope) -> SimpleExpr {
    if word.is_too_long() {
        return Expr::val(1).eq(0);
    }
    word_matches(dialect, lookup_of(word)).and(in_scope(scope))
}

/// The same search asked of one issue: `SELECT 1 FROM text_index WHERE issue = <that issue> AND …`
/// for the compiler to put in `EXISTS (…)`, where a page is cut after the first rows and an issue
/// is asked about at a time. `issue` is the column of the issue it asks about.
#[must_use]
pub fn text_of_issue(
    dialect: Dialect,
    search: &TextSearch<'_>,
    issue: SimpleExpr,
) -> SelectStatement {
    let mut select = Query::select();
    select
        .expr(Expr::val(1))
        .from(TextIndexRow::Table)
        .and_where(Expr::col(TextIndexRow::Issue).eq(issue));
    for condition in row_conditions(dialect, search, TextOwner::Issue) {
        select.and_where(condition);
    }
    select
}

/// How many rows of the index have this word in the scope, up to `most`: `SELECT COUNT(*) FROM
/// (SELECT 1 … LIMIT most)`. It reads rows one after the other and stops at `most`, so it costs the
/// same for a word in every text and for one in few, which the set of the issues of a word
/// (`text_issues`) does not: that is made whole before the first row is read.
#[must_use]
pub fn text_rows_up_to(
    dialect: Dialect,
    word: &SearchWord,
    scope: TextScope,
    most: u64,
) -> SelectStatement {
    let mut rows = Query::select();
    rows.expr(Expr::val(1)).limit(most);
    match dialect {
        Dialect::Sqlite => {
            rows.from(TextIndexExtra::Fts)
                .inner_join(
                    TextIndexRow::Table,
                    Expr::col((TextIndexRow::Table, TextIndexRow::Id))
                        .equals((TextIndexExtra::Fts, Alias::new("rowid"))),
                )
                .and_where(
                    Expr::col(TextIndexExtra::Fts)
                        .binary(BinOper::Custom("MATCH"), query_of(dialect, lookup_of(word))),
                );
        }
        Dialect::Postgres => {
            rows.from(TextIndexRow::Table)
                .and_where(word_matches(dialect, lookup_of(word)));
        }
    }
    // A word the index does not keep is in no text.
    rows.and_where(if word.is_too_long() {
        Expr::val(1).eq(0)
    } else {
        in_scope(scope)
    });
    let mut counted = Query::select();
    counted
        .expr(Func::count(Expr::col(sea_query::Asterisk)))
        .from_subquery(rows, Alias::new("rows_of_word"));
    counted
}

/// The word as it is looked up.
fn lookup_of(word: &SearchWord) -> Lookup<'_> {
    (word.text(), word.matches_by_start())
}

/// The words as they are looked up: the first ten (`search_words` has made each one once), a
/// short start as a whole word.
fn lookups(words: &[SearchWord]) -> Vec<Lookup<'_>> {
    words
        .iter()
        .take(MAX_CONTAINS_WORDS)
        .map(|word| (word.text(), word.matches_by_start()))
        .collect()
}

/// The condition that a row is from the scope, and, for the texts of issues, of no comment in the
/// trash (`comments::trashed_comments`): the comments a removal hid stay in the index until its job
/// deletes them.
fn in_scope(scope: TextScope) -> SimpleExpr {
    let of_documents = match scope {
        TextScope::Documents => true,
        TextScope::Source(source) => TextSource::OF_DOCUMENTS.contains(&source),
        TextScope::Everywhere | TextScope::EverywhereBut(_) | TextScope::Field(_) => false,
    };
    if of_documents {
        return of_scope(scope);
    }
    of_scope(scope).and(Expr::col(TextIndexRow::SourceRef).not_in_subquery(trashed_comments()))
}

/// The condition that a row is from the scope.
fn of_scope(scope: TextScope) -> SimpleExpr {
    match scope {
        TextScope::Everywhere => everywhere_but(WithheldText::default()),
        TextScope::EverywhereBut(withheld) => everywhere_but(withheld),
        TextScope::Source(source) => in_source(source),
        TextScope::Field(field) => {
            in_source(TextSource::Field).and(Expr::col(TextIndexRow::SourceRef).eq(field.stored()))
        }
        TextScope::Documents => Expr::col(TextIndexRow::Source).is_in(
            TextSource::OF_DOCUMENTS
                .iter()
                .map(|source| source.code())
                .collect::<Vec<_>>(),
        ),
    }
}

/// The texts of a bare `contains`, without the ones that are withheld.
fn everywhere_but(withheld: WithheldText) -> SimpleExpr {
    let mut sources = Vec::new();
    if !withheld.title {
        sources.push(TextSource::Title.code());
    }
    if !withheld.description {
        sources.push(TextSource::Description.code());
    }
    sources.push(TextSource::Comment.code());
    sources.push(TextSource::File.code());
    Expr::col(TextIndexRow::Source).is_in(sources)
}

/// The condition that a row is of one source.
fn in_source(source: TextSource) -> SimpleExpr {
    Expr::col(TextIndexRow::Source).eq(source.code())
}

/// The owners that have a text of the scope with this word.
fn owners_with(
    dialect: Dialect,
    word: Lookup<'_>,
    scope: &SimpleExpr,
    owner: TextOwner,
) -> SelectStatement {
    // The rows of the other owners have none here: a `NOT IN` over a set with a NULL in it holds
    // for nothing.
    let mut select = Query::select();
    select
        .column(owner.column())
        .from(TextIndexRow::Table)
        .and_where(word_matches(dialect, word))
        .and_where(scope.clone())
        .and_where(Expr::col(owner.column()).is_not_null());
    select
}

/// The condition that the words of a row have this word, as the database says it. The word is
/// letters, digits and the marks of a letter and nothing else (`SearchWord` is made by
/// `search_words` only), so it carries no syntax of the query of the database.
fn word_matches(dialect: Dialect, word: Lookup<'_>) -> SimpleExpr {
    let query = query_of(dialect, word);
    match dialect {
        Dialect::Sqlite => {
            let mut inner = Query::select();
            inner
                .expr(Expr::col(Alias::new("rowid")))
                .from(TextIndexExtra::Fts)
                .and_where(Expr::col(TextIndexExtra::Fts).binary(BinOper::Custom("MATCH"), query));
            Expr::col(TextIndexRow::Id).in_subquery(inner)
        }
        Dialect::Postgres => {
            // A quoted word is one lexeme exactly as written: no parser of the locale looks at it,
            // and the vector it is matched against is made of the stored words split at spaces
            // (migration 25), so the database only compares.
            Expr::col(TextIndexExtra::WordsTsv).binary(
                BinOper::Custom("@@"),
                Func::cast_as(query, Alias::new("tsquery")),
            )
        }
    }
}

/// The query of the database for one word: FTS5 `"word"` or `"word"*`, a tsquery `'word'` or
/// `'word':*`. The word is letters, digits and the marks of a letter and nothing else
/// (`SearchWord` is made by `search_words` only), so it carries no syntax of the query.
fn query_of(dialect: Dialect, (text, prefix): Lookup<'_>) -> String {
    match (dialect, prefix) {
        (Dialect::Sqlite, true) => ["\"", text, "\"*"].concat(),
        (Dialect::Sqlite, false) => ["\"", text, "\""].concat(),
        (Dialect::Postgres, true) => ["'", text, "':*"].concat(),
        (Dialect::Postgres, false) => ["'", text, "'"].concat(),
    }
}

#[cfg(test)]
mod tests {
    use bb_core::id::SequentialIds;
    use bb_core::text_words::search_words;
    use sea_query::{PostgresQueryBuilder, SqliteQueryBuilder};

    use super::*;

    /// The statement with its values written in, for a test to read (the store never does this).
    fn text_of(dialect: Dialect, input: &str, scope: TextScope) -> String {
        let words = search_words(input);
        let select = text_issues(
            dialect,
            &TextSearch {
                words: &words,
                scope,
            },
        );
        match dialect {
            Dialect::Sqlite => select.to_string(SqliteQueryBuilder),
            Dialect::Postgres => select.to_string(PostgresQueryBuilder),
        }
    }

    #[test]
    fn each_word_is_one_lookup_of_the_database() {
        let sqlite = text_of(Dialect::Sqlite, "crash stor*", TextScope::Everywhere);
        assert!(sqlite.contains(r#"MATCH '"crash"'"#), "{sqlite}");
        assert!(sqlite.contains(r#"MATCH '"stor"*'"#), "{sqlite}");
        let postgres = text_of(Dialect::Postgres, "crash stor*", TextScope::Everywhere);
        assert!(
            postgres.contains(r"CAST(E'\'crash\'' AS tsquery)"),
            "{postgres}"
        );
        assert!(
            postgres.contains(r"CAST(E'\'stor\':*' AS tsquery)"),
            "{postgres}"
        );
    }

    #[test]
    fn the_words_may_be_in_different_texts_of_the_scope() {
        let text = text_of(Dialect::Postgres, "login error", TextScope::Everywhere);
        // One lookup in the scope for each word: the first in the statement, the second in a
        // sub-select, and nothing about the title (the order is the compiler's).
        assert_eq!(text.matches(r"\'error\''").count(), 1, "{text}");
        assert_eq!(text.matches(r"\'login\''").count(), 1, "{text}");
        assert!(!text.contains("source\" = 'title'"), "{text}");
    }

    #[test]
    fn syntax_in_a_search_cannot_reach_the_query() {
        let text = text_of(
            Dialect::Sqlite,
            "a\" OR b; -- title:x NEAR(y)",
            TextScope::Everywhere,
        );
        assert!(!text.contains("NEAR"), "{text}");
        assert!(!text.contains("--"), "{text}");
        assert!(text.contains(r#"MATCH '"or"'"#), "{text}");
    }

    #[test]
    fn no_words_match_nothing() {
        let text = text_of(Dialect::Postgres, " ... ", TextScope::Everywhere);
        assert!(text.contains("1 = 0"), "{text}");
    }

    #[test]
    fn a_word_that_comes_twice_is_looked_up_once() {
        let text = text_of(
            Dialect::Postgres,
            "crash crash CRASH",
            TextScope::Everywhere,
        );
        assert_eq!(text.matches(r"\'crash\''").count(), 1, "{text}");
    }

    #[test]
    fn no_more_than_ten_words_are_looked_up() {
        let many: Vec<String> = (0..25).map(|n| format!("word{n}")).collect();
        let text = text_of(Dialect::Postgres, &many.join(" "), TextScope::Everywhere);
        assert!(text.contains(r"\'word9\'"), "{text}");
        assert!(!text.contains(r"\'word10\'"), "{text}");
    }

    #[test]
    fn a_start_of_one_letter_is_looked_up_as_the_whole_word() {
        let text = text_of(Dialect::Postgres, "a* ab*", TextScope::Everywhere);
        assert!(!text.contains(r"\'a\':*"), "{text}");
        assert!(text.contains(r"\'a\''"), "{text}");
        assert!(text.contains(r"\'ab\':*"), "{text}");
    }

    #[test]
    fn a_word_the_index_does_not_keep_matches_nothing_and_never_reaches_the_database() {
        let long = "a".repeat(bb_core::text_words::MAX_WORD_BYTES + 1);
        for dialect in [Dialect::Sqlite, Dialect::Postgres] {
            let alone = text_of(dialect, &long, TextScope::Everywhere);
            assert!(alone.contains("1 = 0"), "{alone}");
            assert!(!alone.contains(&long), "{alone}");
            let with_others = text_of(dialect, &format!("crash {long}*"), TextScope::Everywhere);
            assert!(with_others.contains("1 = 0"), "{with_others}");
            assert!(!with_others.contains(&long), "{with_others}");
        }
    }

    #[test]
    fn ai_03_a_bare_contains_for_the_ai_leaves_out_the_texts_kept_from_ai() {
        let looks_in = |withheld: WithheldText| {
            let text = text_of(
                Dialect::Postgres,
                "crash",
                TextScope::EverywhereBut(withheld),
            );
            (text.contains("'title'"), text.contains("'description'"))
        };
        assert_eq!(looks_in(WithheldText::default()), (true, true));
        let title = WithheldText {
            title: true,
            description: false,
        };
        assert_eq!(looks_in(title), (false, true));
        let description = WithheldText {
            title: false,
            description: true,
        };
        assert_eq!(looks_in(description), (true, false));
    }

    #[test]
    fn a_search_in_a_field_looks_at_the_rows_of_that_field_only() {
        let field = FieldId::generate(&mut SequentialIds::default()).unwrap();
        let text = text_of(Dialect::Postgres, "notes", TextScope::Field(field));
        assert!(text.contains("source\" = 'field'"), "{text}");
        assert!(!text.contains("source\" = 'title'"), "{text}");
    }
}
