//! Test hooks that must not be in the program: a database as M1 left it. Only the `testing`
//! feature compiles this, and only `[dev-dependencies]` switch the feature on (M1-F56).

use bb_core::id::UserId;
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, IntoIden as _, Query};

use crate::db::{Database, StoredId, to_micros};
use crate::error::StoreError;
use crate::schema::{PasswordLogin, PersonRow, Retired};

/// A person as the schema of M1 stored them: with the administrator flag.
pub struct M1Person<'a> {
    /// The ID of the person.
    pub id: UserId,
    /// The name.
    pub display_name: &'a str,
    /// The lower-case e-mail address.
    pub email: &'a str,
    /// The password hash they sign in with.
    pub password_hash: &'a str,
    /// Whether M1 made them an administrator.
    pub administrator: bool,
}

impl Database {
    /// Stores people as migration 2 (M1) knew them. The database must be at migration 2 exactly
    /// (`migrate_up_to`): later it has no administrator flag to set.
    ///
    /// # Errors
    /// Fails when the database fails, for example because migration 3 was applied already.
    pub async fn seed_m1_people(
        &self,
        people: &[M1Person<'_>],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        for person in people {
            let mut insert = Query::insert();
            insert
                .into_table(PersonRow::Table)
                .columns([
                    PersonRow::Id.into_iden(),
                    PersonRow::DisplayName.into_iden(),
                    PersonRow::Email.into_iden(),
                    PersonRow::CreatedAt.into_iden(),
                    Retired::Administrator.into_iden(),
                ])
                .values([
                    Expr::val(person.id.stored()),
                    Expr::val(person.display_name),
                    Expr::val(person.email),
                    Expr::val(to_micros(now)),
                    Expr::val(person.administrator),
                ])
                .map_err(|_| StoreError::Corrupt("a person"))?;
            self.execute(&insert).await?;
            let mut login = Query::insert();
            login
                .into_table(PasswordLogin::Table)
                .columns([
                    PasswordLogin::Person,
                    PasswordLogin::Hash,
                    PasswordLogin::ChangedAt,
                ])
                .values([
                    Expr::val(person.id.stored()),
                    Expr::val(person.password_hash),
                    Expr::val(to_micros(now)),
                ])
                .map_err(|_| StoreError::Corrupt("a password"))?;
            self.execute(&login).await?;
        }
        Ok(())
    }
}

impl Database {
    /// The runs of one kind with the events each holds, oldest run first: what the tests of AI apps
    /// ask to show that a session is one run (AI-38).
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn runs_with_events(
        &self,
        kind: bb_core::run::RunKind,
    ) -> Result<Vec<(bb_core::id::RunId, Vec<bb_core::event::DomainEvent>)>, StoreError> {
        use crate::schema::ManyChangeRunRow;
        let mut select = Query::select();
        select
            .column(ManyChangeRunRow::Id)
            .from(ManyChangeRunRow::Table)
            .and_where(Expr::col(ManyChangeRunRow::Kind).eq(kind.code()))
            .order_by(ManyChangeRunRow::Id, sea_query::Order::Asc);
        let mut runs = Vec::new();
        for row in self.fetch_all(&select).await? {
            let run = row.id::<bb_core::id::RunId>(ManyChangeRunRow::Id)?;
            let events = self
                .run_events(run, None, 1_000)
                .await?
                .into_iter()
                .map(|(_, event)| event)
                .collect();
            runs.push((run, events));
        }
        Ok(runs)
    }
}

impl Database {
    /// Stores folders and documents as they are, without versions, in one transaction: what the
    /// tests of the limits of a folder and of a project fill a project with (DOC-01).
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn seed_documents(
        &self,
        folders: &[bb_core::document::Folder],
        documents: &[bb_core::document::Document],
    ) -> Result<(), StoreError> {
        use crate::documents::{DOCUMENT_COLUMNS, FOLDER_COLUMNS, document_values, folder_values};
        use crate::schema::{DocumentRow, FolderRow};
        /// The rows of one statement, so a statement stays below what a database takes.
        const ROWS: usize = 500;
        let mut transaction = self.begin().await?;
        for chunk in folders.chunks(ROWS) {
            let mut insert = Query::insert();
            insert.into_table(FolderRow::Table).columns(FOLDER_COLUMNS);
            for folder in chunk {
                insert
                    .values(folder_values(folder))
                    .map_err(|_| StoreError::Corrupt("a folder"))?;
            }
            transaction.execute(&insert).await?;
        }
        for chunk in documents.chunks(ROWS) {
            let mut insert = Query::insert();
            insert
                .into_table(DocumentRow::Table)
                .columns(DOCUMENT_COLUMNS);
            for document in chunk {
                insert
                    .values(document_values(document))
                    .map_err(|_| StoreError::Corrupt("a document"))?;
            }
            transaction.execute(&insert).await?;
        }
        transaction.commit().await
    }
}
