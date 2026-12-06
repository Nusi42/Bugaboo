//! The adapter of the port of links, follows and ready-made pages
//! (`bb_app::documents::DocumentLinkStore`, DOC-04, DOC-06, ISS-07, ADR-0051).
//!
//! The issues a page names are found by their readable IDs in a fixed number of statements however
//! many it names: one for the short names, one for the old short names, one for the codes and one for
//! the old codes (PERF-N1).

use std::collections::HashMap;

use bb_app::documents::DocumentLinkStore;
use bb_core::document::Document;
use bb_core::document::links::{DocumentFollower, DocumentIssueLink, LinkKind};
use bb_core::document::ready_made::{READY_MADE_PAGES_MADE_KEY, ReadyMadePage};
use bb_core::id::{DocumentId, IssueId, ProjectId, ReadyMadePageId, UserId};
use bb_core::issue::Issue;
use bb_core::project::ShortName;
use bb_core::readable_id::{IssueCode, ReadableId};
use bb_core::version::Version;
use jiff::Timestamp;
use sea_query::{
    Cond, Expr, ExprTrait as _, OnConflict, Order, Query, SelectStatement, SimpleExpr,
};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId, Transaction, rows_per_insert, to_micros};
use crate::documents::{DOCUMENT_COLUMNS, read_document};
use crate::error::StoreError;
use crate::issues::{issue_select, read_issue};
use crate::schema::{
    DocumentFollowRow, DocumentIssueLinkRow, DocumentRow, IssueAliasRow, IssueRow, ProjectAliasRow,
    ProjectRow, ReadyMadePageRow, ReadyMadePagesMadeRow,
};

const LINK_COLUMNS: [DocumentIssueLinkRow; 5] = [
    DocumentIssueLinkRow::Document,
    DocumentIssueLinkRow::Issue,
    DocumentIssueLinkRow::Kind,
    DocumentIssueLinkRow::MadeBy,
    DocumentIssueLinkRow::MadeAt,
];

const READY_MADE_COLUMNS: [ReadyMadePageRow; 9] = [
    ReadyMadePageRow::Id,
    ReadyMadePageRow::Name,
    ReadyMadePageRow::Text,
    ReadyMadePageRow::Position,
    ReadyMadePageRow::MadeBy,
    ReadyMadePageRow::MadeAt,
    ReadyMadePageRow::ChangedBy,
    ReadyMadePageRow::ChangedAt,
    ReadyMadePageRow::Version,
];

/// A link of the same kind between the same two that is there already stays as it is.
fn link_conflict() -> OnConflict {
    OnConflict::columns([
        DocumentIssueLinkRow::Document,
        DocumentIssueLinkRow::Issue,
        DocumentIssueLinkRow::Kind,
    ])
    .do_nothing()
    .to_owned()
}

fn link_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns(LINK_COLUMNS)
        .from(DocumentIssueLinkRow::Table);
    select
}

fn read_link(row: &Row) -> Result<DocumentIssueLink, StoreError> {
    Ok(DocumentIssueLink {
        document: row.id::<DocumentId>(DocumentIssueLinkRow::Document)?,
        issue: row.id::<IssueId>(DocumentIssueLinkRow::Issue)?,
        kind: LinkKind::from_code(&row.get::<String>(DocumentIssueLinkRow::Kind)?)
            .ok_or(StoreError::Corrupt("the kind of a link of a document"))?,
        made_by: row.optional_id::<UserId>(DocumentIssueLinkRow::MadeBy)?,
        made_at: row.time(DocumentIssueLinkRow::MadeAt)?,
    })
}

fn read_ready_made(row: &Row) -> Result<ReadyMadePage, StoreError> {
    Ok(ReadyMadePage {
        id: row.id::<ReadyMadePageId>(ReadyMadePageRow::Id)?,
        name: row.get(ReadyMadePageRow::Name)?,
        text: row.get(ReadyMadePageRow::Text)?,
        position: row.get(ReadyMadePageRow::Position)?,
        made_by: row.optional_id::<UserId>(ReadyMadePageRow::MadeBy)?,
        made_at: row.time(ReadyMadePageRow::MadeAt)?,
        changed_by: row.optional_id::<UserId>(ReadyMadePageRow::ChangedBy)?,
        changed_at: row.time(ReadyMadePageRow::ChangedAt)?,
        version: row.get(ReadyMadePageRow::Version)?,
    })
}

fn ready_made_values(page: &ReadyMadePage) -> [SimpleExpr; 9] {
    [
        Expr::val(page.id.stored()),
        Expr::val(page.name.as_str()),
        Expr::val(page.text.as_str()),
        Expr::val(page.position),
        Expr::val(page.made_by.map(StoredId::stored)),
        Expr::val(to_micros(page.made_at)),
        Expr::val(page.changed_by.map(StoredId::stored)),
        Expr::val(to_micros(page.changed_at)),
        Expr::val(page.version),
    ]
}

/// The projects these short names name, now or before.
async fn projects_named(
    storage: &AuthStorage,
    names: &[ShortName],
) -> Result<HashMap<ShortName, ProjectId>, StoreError> {
    let wanted: Vec<&str> = names.iter().map(ShortName::as_str).collect();
    let mut found = HashMap::new();
    let mut now = Query::select();
    now.columns([ProjectRow::Id, ProjectRow::ShortName])
        .from(ProjectRow::Table)
        .and_where(Expr::col(ProjectRow::ShortName).is_in(wanted.clone()));
    let mut before = Query::select();
    before
        .columns([ProjectAliasRow::Project, ProjectAliasRow::ShortName])
        .from(ProjectAliasRow::Table)
        .and_where(Expr::col(ProjectAliasRow::ShortName).is_in(wanted));
    // An old short name counts only where no project has it now.
    for row in storage.database().fetch_all(&before).await? {
        let name = ShortName::new(&row.get::<String>(ProjectAliasRow::ShortName)?)
            .map_err(|_| StoreError::Corrupt("a short name"))?;
        found.insert(name, row.id::<ProjectId>(ProjectAliasRow::Project)?);
    }
    for row in storage.database().fetch_all(&now).await? {
        let name = ShortName::new(&row.get::<String>(ProjectRow::ShortName)?)
            .map_err(|_| StoreError::Corrupt("a short name"))?;
        found.insert(name, row.id::<ProjectId>(ProjectRow::Id)?);
    }
    Ok(found)
}

/// The condition that a pair of columns holds one of the projects and codes.
fn one_of(
    project: impl sea_query::Iden + Copy + 'static,
    code: impl sea_query::Iden + Copy + 'static,
    pairs: &[(ProjectId, IssueCode)],
) -> Cond {
    pairs.iter().fold(Cond::any(), |any, (id, issue_code)| {
        any.add(
            Cond::all()
                .add(Expr::col(project).eq(id.stored()))
                .add(Expr::col(code).eq(issue_code.as_str())),
        )
    })
}

impl DocumentLinkStore for AuthStorage {
    async fn links_of_document_in(
        transaction: &mut Transaction,
        document: DocumentId,
    ) -> Result<Vec<DocumentIssueLink>, StoreError> {
        let mut select = link_select();
        select
            .and_where(Expr::col(DocumentIssueLinkRow::Document).eq(document.stored()))
            .order_by(DocumentIssueLinkRow::MadeAt, Order::Asc)
            .order_by(DocumentIssueLinkRow::Issue, Order::Asc);
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_link)
            .collect()
    }

    async fn document_followers_in(
        transaction: &mut Transaction,
        document: DocumentId,
    ) -> Result<Vec<DocumentFollower>, StoreError> {
        let mut select = Query::select();
        select
            .columns([
                DocumentFollowRow::Document,
                DocumentFollowRow::Person,
                DocumentFollowRow::Since,
            ])
            .from(DocumentFollowRow::Table)
            .and_where(Expr::col(DocumentFollowRow::Document).eq(document.stored()))
            .order_by(DocumentFollowRow::Since, Order::Asc)
            .order_by(DocumentFollowRow::Person, Order::Asc);
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(|row| {
                Ok(DocumentFollower {
                    document: row.id::<DocumentId>(DocumentFollowRow::Document)?,
                    person: row.id::<UserId>(DocumentFollowRow::Person)?,
                    since: row.time(DocumentFollowRow::Since)?,
                })
            })
            .collect()
    }

    async fn ready_made_pages_in(
        transaction: &mut Transaction,
    ) -> Result<Vec<ReadyMadePage>, StoreError> {
        let mut select = Query::select();
        select
            .columns(READY_MADE_COLUMNS)
            .from(ReadyMadePageRow::Table)
            .order_by(ReadyMadePageRow::Position, Order::Asc)
            .order_by(ReadyMadePageRow::Id, Order::Asc);
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_ready_made)
            .collect()
    }

    async fn ready_made_pages_made_in(transaction: &mut Transaction) -> Result<bool, StoreError> {
        let mut select = Query::select();
        select
            .column(ReadyMadePagesMadeRow::MadeAt)
            .from(ReadyMadePagesMadeRow::Table)
            .limit(1);
        Ok(transaction.fetch_optional(&select).await?.is_some())
    }

    async fn documents_of_issue(
        &self,
        issue: IssueId,
        before: Option<DocumentId>,
        skip: u64,
        limit: u64,
    ) -> Result<Vec<DocumentId>, StoreError> {
        let mut select = Query::select();
        select
            .distinct()
            .column((DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Document))
            .from(DocumentIssueLinkRow::Table)
            .inner_join(
                DocumentRow::Table,
                Expr::col((DocumentRow::Table, DocumentRow::Id))
                    .equals((DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Document)),
            )
            .and_where(
                Expr::col((DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Issue))
                    .eq(issue.stored()),
            )
            .and_where(Expr::col((DocumentRow::Table, DocumentRow::DeletedAt)).is_null())
            .order_by(
                (DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Document),
                Order::Desc,
            )
            .offset(skip)
            .limit(limit);
        if let Some(before) = before {
            select.and_where(
                Expr::col((DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Document))
                    .lt(before.stored()),
            );
        }
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(|row| row.id::<DocumentId>(DocumentIssueLinkRow::Document))
            .collect()
    }

    async fn links_between(
        &self,
        issue: IssueId,
        documents: Vec<DocumentId>,
    ) -> Result<Vec<DocumentIssueLink>, StoreError> {
        if documents.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = link_select();
        select
            .and_where(Expr::col(DocumentIssueLinkRow::Issue).eq(issue.stored()))
            .and_where(
                Expr::col(DocumentIssueLinkRow::Document)
                    .is_in(documents.iter().map(|id| id.stored()).collect::<Vec<_>>()),
            );
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_link)
            .collect()
    }

    async fn documents_by_ids(&self, ids: Vec<DocumentId>) -> Result<Vec<Document>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = Query::select();
        select
            .columns(DOCUMENT_COLUMNS)
            .from(DocumentRow::Table)
            .and_where(
                Expr::col(DocumentRow::Id)
                    .is_in(ids.iter().map(|id| id.stored()).collect::<Vec<_>>()),
            );
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_document)
            .collect()
    }

    async fn issues_with_keys(
        &self,
        keys: Vec<ReadableId>,
    ) -> Result<Vec<(ReadableId, Issue)>, StoreError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut names: Vec<ShortName> = keys.iter().map(|key| key.short_name.clone()).collect();
        names.sort();
        names.dedup();
        let projects = projects_named(self, &names).await?;
        let pairs: Vec<(ProjectId, IssueCode)> = keys
            .iter()
            .filter_map(|key| Some((*projects.get(&key.short_name)?, key.code.clone())))
            .collect();
        if pairs.is_empty() {
            return Ok(Vec::new());
        }
        let mut now = issue_select();
        now.cond_where(one_of(IssueRow::Project, IssueRow::Code, &pairs));
        let mut by_pair: HashMap<(ProjectId, IssueCode), Issue> = HashMap::new();
        for row in self.database().fetch_all(&now).await? {
            let issue = read_issue(&row)?;
            by_pair.insert((issue.project, issue.code.clone()), issue);
        }
        let old: Vec<(ProjectId, IssueCode)> = pairs
            .iter()
            .filter(|pair| !by_pair.contains_key(pair))
            .cloned()
            .collect();
        if !old.is_empty() {
            let mut before = Query::select();
            before
                .columns([
                    IssueAliasRow::Project,
                    IssueAliasRow::Code,
                    IssueAliasRow::Issue,
                ])
                .from(IssueAliasRow::Table)
                .cond_where(one_of(IssueAliasRow::Project, IssueAliasRow::Code, &old));
            let mut aliases: Vec<((ProjectId, IssueCode), IssueId)> = Vec::new();
            for row in self.database().fetch_all(&before).await? {
                let code = IssueCode::new(&row.get::<String>(IssueAliasRow::Code)?)
                    .map_err(|_| StoreError::Corrupt("an issue code"))?;
                aliases.push((
                    (row.id::<ProjectId>(IssueAliasRow::Project)?, code),
                    row.id::<IssueId>(IssueAliasRow::Issue)?,
                ));
            }
            if !aliases.is_empty() {
                let mut issues = issue_select();
                issues.and_where(
                    Expr::col(IssueRow::Id).is_in(
                        aliases
                            .iter()
                            .map(|(_, id)| id.stored())
                            .collect::<Vec<_>>(),
                    ),
                );
                let found: Vec<Issue> = self
                    .database()
                    .fetch_all(&issues)
                    .await?
                    .iter()
                    .map(read_issue)
                    .collect::<Result<_, _>>()?;
                for (pair, id) in aliases {
                    if let Some(issue) = found.iter().find(|issue| issue.id == id) {
                        by_pair.insert(pair, issue.clone());
                    }
                }
            }
        }
        Ok(keys
            .into_iter()
            .filter_map(|key| {
                let project = *projects.get(&key.short_name)?;
                let issue = by_pair.get(&(project, key.code.clone()))?.clone();
                Some((key, issue))
            })
            .collect())
    }

    async fn set_mentioned_issues(
        transaction: &mut Transaction,
        document: DocumentId,
        issues: Vec<IssueId>,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let mentioned = LinkKind::MentionedIn.code();
        let mut gone = Query::delete();
        gone.from_table(DocumentIssueLinkRow::Table)
            .and_where(Expr::col(DocumentIssueLinkRow::Document).eq(document.stored()))
            .and_where(Expr::col(DocumentIssueLinkRow::Kind).eq(mentioned));
        if !issues.is_empty() {
            gone.and_where(
                Expr::col(DocumentIssueLinkRow::Issue)
                    .is_not_in(issues.iter().map(|id| id.stored()).collect::<Vec<_>>()),
            );
        }
        transaction.execute(&gone).await?;
        // The links it names now, in one statement for a page of them; one that is there stays.
        for chunk in issues.chunks(rows_per_insert(LINK_COLUMNS.len())) {
            let mut insert = Query::insert();
            insert
                .into_table(DocumentIssueLinkRow::Table)
                .columns(LINK_COLUMNS);
            for issue in chunk {
                insert
                    .values([
                        Expr::val(document.stored()),
                        Expr::val(issue.stored()),
                        Expr::val(mentioned),
                        Expr::val(None::<Vec<u8>>),
                        Expr::val(to_micros(at)),
                    ])
                    .map_err(|_| StoreError::Corrupt("a link of a document"))?;
            }
            insert.on_conflict(link_conflict());
            transaction.execute(&insert).await?;
        }
        Ok(())
    }

    async fn insert_document_link(
        transaction: &mut Transaction,
        link: &DocumentIssueLink,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(DocumentIssueLinkRow::Table)
            .columns(LINK_COLUMNS)
            .values([
                Expr::val(link.document.stored()),
                Expr::val(link.issue.stored()),
                Expr::val(link.kind.code()),
                Expr::val(link.made_by.map(StoredId::stored)),
                Expr::val(to_micros(link.made_at)),
            ])
            .map_err(|_| StoreError::Corrupt("a link of a document"))?
            .on_conflict(link_conflict());
        transaction.execute(&insert).await.map(|_| ())
    }

    async fn delete_document_link(
        transaction: &mut Transaction,
        document: DocumentId,
        issue: IssueId,
        kind: LinkKind,
    ) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(DocumentIssueLinkRow::Table)
            .and_where(Expr::col(DocumentIssueLinkRow::Document).eq(document.stored()))
            .and_where(Expr::col(DocumentIssueLinkRow::Issue).eq(issue.stored()))
            .and_where(Expr::col(DocumentIssueLinkRow::Kind).eq(kind.code()));
        Ok(transaction.execute(&delete).await? > 0)
    }

    async fn add_document_followers(
        transaction: &mut Transaction,
        followers: &[DocumentFollower],
    ) -> Result<(), StoreError> {
        for follower in followers {
            let mut insert = Query::insert();
            insert
                .into_table(DocumentFollowRow::Table)
                .columns([
                    DocumentFollowRow::Document,
                    DocumentFollowRow::Person,
                    DocumentFollowRow::Since,
                ])
                .values([
                    Expr::val(follower.document.stored()),
                    Expr::val(follower.person.stored()),
                    Expr::val(to_micros(follower.since)),
                ])
                .map_err(|_| StoreError::Corrupt("a follower of a document"))?
                .on_conflict(
                    OnConflict::columns([DocumentFollowRow::Document, DocumentFollowRow::Person])
                        .do_nothing()
                        .to_owned(),
                );
            transaction.execute(&insert).await?;
        }
        Ok(())
    }

    async fn remove_document_follower(
        transaction: &mut Transaction,
        document: DocumentId,
        person: UserId,
    ) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(DocumentFollowRow::Table)
            .and_where(Expr::col(DocumentFollowRow::Document).eq(document.stored()))
            .and_where(Expr::col(DocumentFollowRow::Person).eq(person.stored()));
        Ok(transaction.execute(&delete).await? > 0)
    }

    async fn insert_ready_made_page(
        transaction: &mut Transaction,
        page: &ReadyMadePage,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(ReadyMadePageRow::Table)
            .columns(READY_MADE_COLUMNS)
            .values(ready_made_values(page))
            .map_err(|_| StoreError::Corrupt("a ready-made page"))?;
        transaction.execute(&insert).await.map(|_| ())
    }

    async fn update_ready_made_page(
        transaction: &mut Transaction,
        page: &ReadyMadePage,
        version: Version,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(ReadyMadePageRow::Table)
            .value(ReadyMadePageRow::Name, page.name.as_str())
            .value(ReadyMadePageRow::Text, page.text.as_str())
            .value(ReadyMadePageRow::Position, page.position)
            .value(
                ReadyMadePageRow::ChangedBy,
                page.changed_by.map(StoredId::stored),
            )
            .value(ReadyMadePageRow::ChangedAt, to_micros(page.changed_at))
            .value(
                ReadyMadePageRow::Version,
                Expr::col(ReadyMadePageRow::Version).add(1),
            )
            .and_where(Expr::col(ReadyMadePageRow::Id).eq(page.id.stored()))
            .and_where(Expr::col(ReadyMadePageRow::Version).eq(version.get()));
        Ok(transaction.execute(&update).await? > 0)
    }

    async fn delete_ready_made_page(
        transaction: &mut Transaction,
        id: ReadyMadePageId,
        version: Version,
    ) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(ReadyMadePageRow::Table)
            .and_where(Expr::col(ReadyMadePageRow::Id).eq(id.stored()))
            .and_where(Expr::col(ReadyMadePageRow::Version).eq(version.get()));
        Ok(transaction.execute(&delete).await? > 0)
    }

    async fn place_ready_made_pages(
        transaction: &mut Transaction,
        order: Vec<ReadyMadePageId>,
    ) -> Result<(), StoreError> {
        for (position, id) in (0_i64..).zip(order) {
            let mut update = Query::update();
            update
                .table(ReadyMadePageRow::Table)
                .value(ReadyMadePageRow::Position, position)
                .and_where(Expr::col(ReadyMadePageRow::Id).eq(id.stored()));
            transaction.execute(&update).await?;
        }
        Ok(())
    }

    async fn mark_ready_made_pages_made(
        transaction: &mut Transaction,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(ReadyMadePagesMadeRow::Table)
            .columns([ReadyMadePagesMadeRow::Key, ReadyMadePagesMadeRow::MadeAt])
            .values([
                Expr::val(READY_MADE_PAGES_MADE_KEY),
                Expr::val(to_micros(at)),
            ])
            .map_err(|_| StoreError::Corrupt("the mark of the ready-made pages"))?
            .on_conflict(
                OnConflict::column(ReadyMadePagesMadeRow::Key)
                    .do_nothing()
                    .to_owned(),
            );
        transaction.execute(&insert).await.map(|_| ())
    }
}
