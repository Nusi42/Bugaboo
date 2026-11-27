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
use bb_core::keeping::KeepKind;
use bb_core::project_release::{Release, ReleaseState};
use bb_core::saved_search::{
    BoardOptions, CalendarOptions, SavedSearch, SearchColumn, SearchShare, ShareTarget,
    TimelineOptions, ViewKind,
};
use bb_core::search_mail::{MailDays, MailHour, SearchMail};
use bb_core::version::{FIRST_VERSION, Version};
use bb_testing::{Failure, TestResult, each_database};
use sea_query::{Expr, ExprTrait as _, IntoColumnRef, IntoTableRef, Query};

use crate::AuthStorage;
use crate::schema::{
    Computed, DashboardBoxRow, DashboardRow, DashboardShareRow, Event, ReleaseRow, SavedSearchRow,
    SearchColumnRow, SearchMailRow, SearchShareRow,
};
use crate::test_support::{at, event, fixture, ids, world};

/// How many rows of `table` have `id` in `column`.
async fn rows(
    storage: &AuthStorage,
    table: impl IntoTableRef,
    column: impl IntoColumnRef,
    id: Vec<u8>,
) -> Result<i64, Failure> {
    let mut count = Query::select();
    count
        .expr_as(Expr::cust("COUNT(*)"), Computed::Total)
        .from(table)
        .and_where(Expr::col(column).eq(id));
    Ok(storage
        .database()
        .fetch_optional(&count)
        .await?
        .ok_or("no count")?
        .get(Computed::Total)?)
}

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
    let search = SavedSearch {
        id: SavedSearchId::generate(source)?,
        name: "Open bugs".to_owned(),
        text: "status is open".to_owned(),
        maker,
        view: ViewKind::List,
        group_by: None,
        timeline: TimelineOptions::default(),
        board: BoardOptions::default(),
        calendar: CalendarOptions::default(),
        created_at: at(1),
        updated_at: at(1),
        deleted_at: None,
        version: FIRST_VERSION,
    };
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
        let mut issue = place.issues[0].clone();
        let version = issue.version;
        issue.planned_for_release = Some(named);
        ChangeStore::record_change(storage, &event(&mut source, 6), move |tx| {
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
        // The count of a changed period counts what the purge deletes.
        assert_eq!(storage.count_past(KeepKind::Trash, at(50)).await?, 3);
        assert_eq!(storage.purge_trashed_records(at(50), 100).await?, 3);
        let gone = [
            (
                SavedSearchRow::Table.into_table_ref(),
                SavedSearchRow::Id.into_column_ref(),
                old_search.to_bytes().to_vec(),
            ),
            (
                SearchColumnRow::Table.into_table_ref(),
                SearchColumnRow::Search.into_column_ref(),
                old_search.to_bytes().to_vec(),
            ),
            (
                SearchShareRow::Table.into_table_ref(),
                SearchShareRow::Search.into_column_ref(),
                old_search.to_bytes().to_vec(),
            ),
            (
                SearchMailRow::Table.into_table_ref(),
                SearchMailRow::Search.into_column_ref(),
                old_search.to_bytes().to_vec(),
            ),
            (
                DashboardRow::Table.into_table_ref(),
                DashboardRow::Id.into_column_ref(),
                old_board.to_bytes().to_vec(),
            ),
            (
                DashboardBoxRow::Table.into_table_ref(),
                DashboardBoxRow::Dashboard.into_column_ref(),
                old_board.to_bytes().to_vec(),
            ),
            (
                DashboardShareRow::Table.into_table_ref(),
                DashboardShareRow::Dashboard.into_column_ref(),
                old_board.to_bytes().to_vec(),
            ),
            (
                ReleaseRow::Table.into_table_ref(),
                ReleaseRow::Id.into_column_ref(),
                old_release.to_bytes().to_vec(),
            ),
        ];
        for (table, column, id) in gone {
            assert_eq!(
                rows(storage, table.clone(), column.clone(), id).await?,
                0,
                "{table:?}"
            );
        }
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
            (
                SavedSearchRow::Table.into_table_ref(),
                SavedSearchRow::Id.into_column_ref(),
                new_search.to_bytes().to_vec(),
            ),
            (
                SearchColumnRow::Table.into_table_ref(),
                SearchColumnRow::Search.into_column_ref(),
                new_search.to_bytes().to_vec(),
            ),
            (
                DashboardRow::Table.into_table_ref(),
                DashboardRow::Id.into_column_ref(),
                new_board.to_bytes().to_vec(),
            ),
            (
                DashboardBoxRow::Table.into_table_ref(),
                DashboardBoxRow::Dashboard.into_column_ref(),
                new_board.to_bytes().to_vec(),
            ),
            (
                ReleaseRow::Table.into_table_ref(),
                ReleaseRow::Id.into_column_ref(),
                new_release.to_bytes().to_vec(),
            ),
            (
                ReleaseRow::Table.into_table_ref(),
                ReleaseRow::Id.into_column_ref(),
                named.to_bytes().to_vec(),
            ),
            (
                Event::Table.into_table_ref(),
                Event::EntityId.into_column_ref(),
                named.to_bytes().to_vec(),
            ),
        ];
        for (table, column, id) in kept {
            assert_eq!(
                rows(storage, table.clone(), column.clone(), id).await?,
                1,
                "{table:?}"
            );
        }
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
