//! The saved searches, dashboards and releases of the trash on both databases (PRIV-05, ADR-0045,
//! amendment 2026-11-24): after the period of the trash each goes for good with its parts and the
//! events about it; one that went into the trash later stays, and so does a release an issue names.

use bb_app::dashboards::DashboardStore as _;
use bb_app::keeping::OldRecordStore as _;
use bb_app::ports::ChangeStore;
use bb_app::releases::ReleaseStore as _;
use bb_app::saved_searches::SavedSearchStore as _;
use bb_app::search_mail::SearchMailStore as _;
use bb_core::dashboard::{
    BoxKind, BoxOptions, BoxPlace, BoxSpec, Dashboard, DashboardBox, DashboardShare,
};
use bb_core::event::{EntityRef, RecordKind};
use bb_core::id::{
    DashboardBoxId, DashboardId, EntityId, IdSource, ReleaseId, SavedSearchId, SearchMailId, UserId,
};
use bb_core::issue::Issue;
use bb_core::keeping::KeepKind;
use bb_core::project_release::{Release, ReleaseState};
use bb_core::saved_search::{SearchColumn, SearchShare, ShareTarget};
use bb_core::search_mail::{MailDays, MailHour, SearchMail};
use bb_core::version::{FIRST_VERSION, Version};
use bb_testing::{Failure, TestResult, each_database};
use sea_query::{IntoColumnRef, IntoTableRef};

use crate::AuthStorage;
use crate::schema::{
    DashboardBoxRow, DashboardRow, DashboardShareRow, Event, ReleaseRow, SavedSearchRow,
    SearchColumnRow, SearchMailRow, SearchShareRow,
};
use crate::test_rows::rows_naming as rows;
use crate::test_support::{at, event, fixture, ids, world};

/// Writes the change with an event about the record.
async fn about(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    (kind, id): (RecordKind, EntityId),
    write: impl for<'t> FnOnce(
        &'t mut crate::db::Transaction,
    )
        -> bb_app::ports::BoxFuture<'t, Result<(), crate::error::StoreError>>
    + Send,
) -> TestResult {
    let mut said = event(source, 5);
    said.entity = EntityRef {
        kind: kind.into(),
        id,
    };
    ChangeStore::record_change(storage, &said, write).await?;
    Ok(())
}

/// A saved search of `maker` in the trash since `trashed`, with a column, a share and an e-mail.
async fn trashed_search(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    (maker, project): (UserId, bb_core::id::ProjectId),
    trashed: i64,
) -> Result<SavedSearchId, Failure> {
    let search = crate::test_support::open_bugs(source, maker)?;
    let id = search.id;
    let column = SearchColumn {
        search: id,
        position: 0,
        field: "title".to_owned(),
        width: None,
    };
    let share = SearchShare {
        search: id,
        target: ShareTarget::Project(project),
        shared_at: at(1),
    };
    let mail = SearchMail {
        id: SearchMailId::generate(source)?,
        holder: maker,
        search: id,
        days: MailDays::new([true; 7]).ok_or("no days")?,
        hour: MailHour::new(8).ok_or("no hour")?,
        only_when_changed: true,
        paused: None,
        next_at: at(50),
        last_due: None,
        last_sent_at: None,
        created_at: at(1),
        updated_at: at(1),
    };
    about(
        storage,
        source,
        (RecordKind::SavedSearch, id.into()),
        move |tx| {
            Box::pin(async move {
                AuthStorage::insert_saved_search(tx, &search, &[column]).await?;
                AuthStorage::insert_search_share(tx, &share).await?;
                AuthStorage::put_search_mail(tx, &mail).await?;
                AuthStorage::set_saved_search_deleted(tx, id, Some(at(trashed)), FIRST_VERSION)
                    .await?;
                Ok(())
            })
        },
    )
    .await?;
    Ok(id)
}

/// A dashboard of `maker` in the trash since `trashed`, with a box and a share.
async fn trashed_dashboard(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    (maker, project): (UserId, bb_core::id::ProjectId),
    trashed: i64,
) -> Result<DashboardId, Failure> {
    let dashboard = Dashboard {
        id: DashboardId::generate(source)?,
        name: "Team".to_owned(),
        maker,
        home: false,
        created_at: at(1),
        updated_at: at(1),
        deleted_at: None,
        version: FIRST_VERSION,
    };
    let id = dashboard.id;
    let one = DashboardBox {
        dashboard: id,
        id: DashboardBoxId::generate(source),
        position: 0,
        spec: BoxSpec {
            kind: BoxKind::MyTimer,
            place: BoxPlace {
                column: 0,
                row: 0,
                width: 3,
                height: 2,
            },
            title: "Timer".to_owned(),
            source: None,
            options: BoxOptions::default(),
        },
    };
    let share = DashboardShare {
        dashboard: id,
        target: ShareTarget::Project(project),
        shared_at: at(1),
    };
    about(
        storage,
        source,
        (RecordKind::Dashboard, id.into()),
        move |tx| {
            Box::pin(async move {
                AuthStorage::insert_dashboard(tx, &dashboard, &[one]).await?;
                AuthStorage::insert_dashboard_share(tx, &share).await?;
                AuthStorage::set_dashboard_deleted(tx, id, Some(at(trashed)), FIRST_VERSION)
                    .await?;
                Ok(())
            })
        },
    )
    .await?;
    Ok(id)
}

/// A release of the project in the trash since `trashed`.
async fn trashed_release(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    (maker, project): (UserId, bb_core::id::ProjectId),
    trashed: i64,
) -> Result<ReleaseId, Failure> {
    let made = Release {
        id: ReleaseId::generate(source)?,
        project,
        name: format!("1.{trashed}"),
        release_date: None,
        state: ReleaseState::Planned,
        released_on: None,
        made_by: maker,
        made_at: at(1),
        changed_by: maker,
        changed_at: at(1),
        deleted_at: None,
        version: FIRST_VERSION,
    };
    let id = made.id;
    let gone = Release {
        deleted_at: Some(at(trashed)),
        ..made.clone()
    };
    about(
        storage,
        source,
        (RecordKind::Release, id.into()),
        move |tx| {
            Box::pin(async move {
                AuthStorage::insert_release(tx, &made).await?;
                AuthStorage::update_release(tx, &gone, Version::new(FIRST_VERSION)).await?;
                Ok(())
            })
        },
    )
    .await?;
    Ok(id)
}

/// A table, the column that names a record and the ID of the record, as `assert_rows` takes them.
type Rows = (sea_query::TableRef, sea_query::ColumnRef, Vec<u8>);

/// The rows of a record in a table.
fn rows_of(table: impl IntoTableRef, column: impl IntoColumnRef, id: impl AsRef<[u8]>) -> Rows {
    (
        table.into_table_ref(),
        column.into_column_ref(),
        id.as_ref().to_vec(),
    )
}

/// Holds that each of them has `expected` rows.
async fn assert_rows(
    storage: &AuthStorage,
    places: impl IntoIterator<Item = Rows>,
    expected: i64,
) -> Result<(), Failure> {
    for (table, column, id) in places {
        assert_eq!(
            rows(storage, table.clone(), column, id).await?,
            expected,
            "{table:?}"
        );
    }
    Ok(())
}

/// Plans `issue` for `release`, as a change of the issue does.
async fn plan_for(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    mut issue: Issue,
    release: ReleaseId,
) -> Result<(), Failure> {
    let version = issue.version;
    issue.planned_for_release = Some(release);
    ChangeStore::record_change(storage, &event(source, 6), move |tx| {
        Box::pin(async move {
            <AuthStorage as bb_app::issues::IssueStore>::update_issue(
                tx,
                &issue,
                Version::new(version),
            )
            .await
            .map(drop)
        })
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn priv_05_the_trash_empties_saved_searches_dashboards_and_releases_after_its_period()
-> TestResult {
    each_database("priv_05_trash_records", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let place = world(storage, &mut source, 1).await;
        let owner = (place.person, place.project);
        let old_search = trashed_search(storage, &mut source, owner, 10).await?;
        let new_search = trashed_search(storage, &mut source, owner, 100).await?;
        let old_board = trashed_dashboard(storage, &mut source, owner, 10).await?;
        let new_board = trashed_dashboard(storage, &mut source, owner, 100).await?;
        let old_release = trashed_release(storage, &mut source, owner, 10).await?;
        let named = trashed_release(storage, &mut source, owner, 11).await?;
        let new_release = trashed_release(storage, &mut source, owner, 100).await?;
        // An issue still names one of the old releases.
        plan_for(storage, &mut source, place.issues[0].clone(), named).await?;
        // The count of a changed period counts what the purge deletes.
        assert_eq!(storage.count_past(KeepKind::Trash, at(50)).await?, 3);
        assert_eq!(storage.purge_trashed_records(at(50), 100).await?, 3);
        let gone = [
            rows_of(
                SavedSearchRow::Table,
                SavedSearchRow::Id,
                old_search.to_bytes(),
            ),
            rows_of(
                SearchColumnRow::Table,
                SearchColumnRow::Search,
                old_search.to_bytes(),
            ),
            rows_of(
                SearchShareRow::Table,
                SearchShareRow::Search,
                old_search.to_bytes(),
            ),
            rows_of(
                SearchMailRow::Table,
                SearchMailRow::Search,
                old_search.to_bytes(),
            ),
            rows_of(DashboardRow::Table, DashboardRow::Id, old_board.to_bytes()),
            rows_of(
                DashboardBoxRow::Table,
                DashboardBoxRow::Dashboard,
                old_board.to_bytes(),
            ),
            rows_of(
                DashboardShareRow::Table,
                DashboardShareRow::Dashboard,
                old_board.to_bytes(),
            ),
            rows_of(ReleaseRow::Table, ReleaseRow::Id, old_release.to_bytes()),
        ];
        assert_rows(storage, gone, 0).await?;
        for id in [
            old_search.to_bytes(),
            old_board.to_bytes(),
            old_release.to_bytes(),
        ] {
            assert_eq!(
                rows(storage, Event::Table, Event::EntityId, id.to_vec()).await?,
                0
            );
        }
        // What went into the trash later, and the release an issue names, stay with their events.
        let kept = [
            rows_of(
                SavedSearchRow::Table,
                SavedSearchRow::Id,
                new_search.to_bytes(),
            ),
            rows_of(
                SearchColumnRow::Table,
                SearchColumnRow::Search,
                new_search.to_bytes(),
            ),
            rows_of(DashboardRow::Table, DashboardRow::Id, new_board.to_bytes()),
            rows_of(
                DashboardBoxRow::Table,
                DashboardBoxRow::Dashboard,
                new_board.to_bytes(),
            ),
            rows_of(ReleaseRow::Table, ReleaseRow::Id, new_release.to_bytes()),
            rows_of(ReleaseRow::Table, ReleaseRow::Id, named.to_bytes()),
            rows_of(Event::Table, Event::EntityId, named.to_bytes()),
        ];
        assert_rows(storage, kept, 1).await?;
        assert_eq!(storage.purge_trashed_records(at(50), 100).await?, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn priv_05_a_purge_of_the_other_records_of_the_trash_keeps_to_its_limit() -> TestResult {
    each_database("priv_05_trash_records_limit", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let place = world(storage, &mut source, 1).await;
        let owner = (place.person, place.project);
        trashed_search(storage, &mut source, owner, 10).await?;
        trashed_dashboard(storage, &mut source, owner, 10).await?;
        trashed_release(storage, &mut source, owner, 10).await?;
        assert_eq!(storage.purge_trashed_records(at(50), 2).await?, 2);
        assert_eq!(storage.purge_trashed_records(at(50), 2).await?, 1);
        assert_eq!(storage.purge_trashed_records(at(50), 2).await?, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_step_of_the_purge_of_documents_holds_for_its_projects_with_their_own_periods()
-> TestResult {
    use bb_app::documents::{DocumentStore as _, PURGE_PROJECTS};
    each_database("doc_08_purge_step_of_projects", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        // A step names its projects, each with a keep period of its own or none: the condition
        // grows with the periods and the bound values with the projects of the step.
        let projects = (0..i64::try_from(PURGE_PROJECTS)?)
            .map(|index| {
                let cutoff = (index % 3 != 0).then(|| at(10 + index));
                Ok((bb_core::id::ProjectId::generate(&mut source)?, cutoff))
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        assert_eq!(
            storage
                .purge_trashed_documents(at(50), &projects, 10)
                .await?,
            0
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_09_a_page_deleted_for_good_leaves_no_mark_of_how_it_was_written() -> TestResult {
    use crate::schema::TextMarkRow;
    use bb_app::documents::DocumentStore as _;
    use bb_core::document::{Document, DocumentAddress, EntryKind};
    use bb_core::id::DocumentId;

    each_database("doc_09_purged_page_mark", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let place = world(storage, &mut source, 0).await;
        let page = Document {
            id: DocumentId::generate(&mut source)?,
            address: DocumentAddress::from_random([7; 16]),
            project: place.project,
            folder: None,
            kind: EntryKind::Page,
            name: "Written by an agent".to_owned(),
            made_by: place.person,
            made_at: at(1),
            changed_by: place.person,
            changed_at: at(1),
            deleted_at: Some(at(2)),
            deleted_with: None,
            version: FIRST_VERSION,
        };
        let (stored, id) = (page.clone(), page.id);
        about(
            storage,
            &mut source,
            (RecordKind::Document, id.into()),
            move |tx| {
                Box::pin(async move {
                    AuthStorage::insert_document(tx, &stored).await?;
                    let mut mark = sea_query::Query::insert();
                    mark.into_table(TextMarkRow::Table)
                        .columns([
                            TextMarkRow::EntityKind,
                            TextMarkRow::EntityId,
                            TextMarkRow::Part,
                            TextMarkRow::WrittenBy,
                        ])
                        .values([
                            sea_query::Expr::val(RecordKind::Document.code()),
                            sea_query::Expr::val(id.to_bytes().to_vec()),
                            sea_query::Expr::val("text"),
                            sea_query::Expr::val(bb_core::mark::WrittenBy::Agent.code()),
                        ])
                        .map_err(|_| crate::error::StoreError::Corrupt("a row of the test"))?;
                    tx.execute(&mark).await.map(drop)
                })
            },
        )
        .await?;
        let mark = || rows_of(TextMarkRow::Table, TextMarkRow::EntityId, id.to_bytes());
        assert_rows(storage, [mark()], 1).await?;
        let gone = storage
            .purge_trashed_documents(at(50), &[(place.project, None)], 10)
            .await?;
        assert_eq!(gone, 1);
        assert_rows(storage, [mark()], 0).await?;
        Ok(())
    })
    .await
}
