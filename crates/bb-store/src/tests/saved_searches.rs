//! Saved searches on both databases (QRY-06): a search keeps its columns in order, a version that
//! moved stops a change, a share is made once, a person is reached through a group or a project,
//! and what is in the trash or made by the person is not in a list of what others shared.

use bb_app::ports::{BoxFuture, ChangeStore};
use bb_core::id::{GroupId, IdSource, ProjectId, RelationKindId, SavedSearchId, UserId};
use bb_core::saved_search::{
    BoardOptions, CalendarOptions, CalendarSpan, CardLimit, Column, MapOptions, Presentation,
    ProjectDefaultList, SavedSearch, SearchColumn, SearchShare, ShareTarget, TimelineOptions, Zoom,
};
use bb_core::version::FIRST_VERSION;
use bb_testing::{TestResult, each_database};

use super::*;
use crate::test_support::{at, event, fixture, ids, world};

async fn changed<T: Send>(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    write: impl for<'t> FnOnce(&'t mut Transaction) -> BoxFuture<'t, Result<T, StoreError>> + Send,
) -> Result<T, StoreError> {
    ChangeStore::record_change(storage, &event(source, 5), write).await
}

fn presentation() -> Presentation {
    // The same two kinds of relation each time.
    let mut kinds = ids();
    Presentation {
        columns: vec![
            Column {
                field: "title".to_owned(),
                width: Some(300),
            },
            Column {
                field: "status".to_owned(),
                width: None,
            },
        ],
        group_by: Some("statusGroup".to_owned()),
        timeline: Some(TimelineOptions {
            dates: Some(("Kick-off".to_owned(), "Launch".to_owned())),
            plan_by_effort: true,
            zoom: Zoom::Month,
            deadline_drivers: true,
        }),
        board: Some(BoardOptions {
            columns: Some("Size".to_owned()),
            rows: Some("priority".to_owned()),
            only_this_project: true,
            limits: vec![
                CardLimit {
                    column: Some("Large".to_owned()),
                    limit: 3,
                },
                CardLimit {
                    column: None,
                    limit: 12,
                },
            ],
        }),
        calendar: Some(CalendarOptions {
            dates: Some("Launch".to_owned()),
            span: CalendarSpan::Week,
        }),
        map: Some(MapOptions {
            hidden_kinds: vec![
                RelationKindId::generate(&mut kinds).unwrap(),
                RelationKindId::generate(&mut kinds).unwrap(),
            ],
            part_of: false,
        }),
        ..Presentation::default()
    }
}

fn search(source: &mut impl IdSource, maker: UserId, name: &str, seconds: i64) -> SavedSearch {
    let presentation = presentation();
    let mut made = SavedSearch {
        id: SavedSearchId::generate(source).unwrap(),
        name: name.to_owned(),
        text: "status is open".to_owned(),
        maker,
        view: presentation.view,
        group_by: None,
        timeline: TimelineOptions::default(),
        board: BoardOptions::default(),
        calendar: CalendarOptions::default(),
        map: MapOptions::default(),
        created_at: at(seconds),
        updated_at: at(seconds),
        deleted_at: None,
        version: FIRST_VERSION,
    };
    // The options of a timeline, a board, a calendar and a map are kept with every view.
    made.take_presentation(&presentation);
    made
}

async fn insert(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    search: &SavedSearch,
) -> Result<(), StoreError> {
    let (stored, columns) = (search.clone(), presentation().rows(search.id));
    changed(storage, source, move |tx| {
        Box::pin(async move { AuthStorage::insert_saved_search(tx, &stored, &columns).await })
    })
    .await
}

async fn share(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    search: SavedSearchId,
    target: ShareTarget,
) -> Result<bool, StoreError> {
    let share = SearchShare {
        search,
        target,
        shared_at: at(10),
    };
    changed(storage, source, move |tx| {
        Box::pin(async move { AuthStorage::insert_search_share(tx, &share).await })
    })
    .await
}

async fn shared_with(
    storage: &AuthStorage,
    reader: UserId,
    groups: &[GroupId],
    projects: &[ProjectId],
    after: Option<SavedSearchId>,
) -> Result<Vec<SavedSearch>, StoreError> {
    storage
        .saved_searches_shared_with(
            Reach {
                person: reader,
                groups,
                projects,
            },
            after,
            0,
            10,
        )
        .await
}

fn ids_of(found: &[SavedSearch]) -> Vec<SavedSearchId> {
    found.iter().map(|search| search.id).collect()
}

#[tokio::test]
async fn plan_06_a_saved_search_keeps_its_columns_its_board_and_its_calendar_and_is_changed_from_its_version()
-> TestResult {
    each_database("qry_06_store_round_trip", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let maker = UserId::generate(&mut source);
        let made = search(&mut source, maker, "Open bugs", 1);
        insert(storage, &mut source, &made).await?;
        assert_eq!(storage.saved_search(made.id).await?, Some(made.clone()));
        let columns = storage.columns_of_searches(&[made.id]).await?;
        assert_eq!(Presentation::of(&made, &columns), presentation());
        // A change from the version it has is written and counts the version up; from any other, not.
        let mut changed_search = made.clone();
        changed_search.name = "Bugs".to_owned();
        // The card limits are written again in their new order, one fewer.
        changed_search.board.limits.reverse();
        changed_search.board.limits.pop();
        changed_search.version = made.version + 1;
        let fewer: Vec<SearchColumn> = presentation().rows(made.id).into_iter().take(1).collect();
        let (new, kept) = (changed_search.clone(), fewer.clone());
        let applied = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::update_saved_search(tx, &new, &kept, 1).await })
        })
        .await?;
        assert!(applied);
        assert_eq!(
            storage.saved_search(made.id).await?,
            Some(changed_search.clone())
        );
        assert_eq!(storage.columns_of_searches(&[made.id]).await?, fewer);
        let (stale, kept) = (changed_search.clone(), fewer.clone());
        let applied = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::update_saved_search(tx, &stale, &kept, 1).await })
        })
        .await?;
        assert!(!applied, "a change from an old version is not written");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_the_kinds_shown_are_kept_with_a_saved_map() -> TestResult {
    each_database("qry_06_store_map_kinds", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let maker = UserId::generate(&mut source);
        let made = search(&mut source, maker, "Map of bugs", 1);
        insert(storage, &mut source, &made).await?;
        let kept = storage.saved_search(made.id).await?.ok_or("gone")?;
        assert_eq!(kept.map, presentation().map.ok_or("no map")?);
        // Every kind shown again, *part of* too: the options go back to the start.
        let mut every = kept.clone();
        every.map = MapOptions::default();
        every.version = kept.version + 1;
        let (new, columns) = (every.clone(), presentation().rows(made.id));
        let applied = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::update_saved_search(tx, &new, &columns, 1).await })
        })
        .await?;
        assert!(applied);
        assert_eq!(
            storage
                .saved_search(made.id)
                .await?
                .map(|search| search.map),
            Some(MapOptions::default())
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_the_trash_hides_a_search_from_the_lists_and_keeps_it_for_undo() -> TestResult {
    each_database("qry_06_store_trash", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let maker = UserId::generate(&mut source);
        let made = search(&mut source, maker, "Open bugs", 1);
        insert(storage, &mut source, &made).await?;
        let id = made.id;
        let deleted = changed(storage, &mut source, move |tx| {
            Box::pin(
                async move { AuthStorage::set_saved_search_deleted(tx, id, Some(at(20)), 1).await },
            )
        })
        .await?;
        assert!(deleted);
        let in_trash = storage.saved_search(id).await?.ok_or("gone")?;
        assert_eq!((in_trash.deleted_at, in_trash.version), (Some(at(20)), 2));
        assert!(
            storage
                .saved_searches_made_by(maker, None, 10)
                .await?
                .is_empty()
        );
        // From a version it does not have, nothing is written.
        let again = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::set_saved_search_deleted(tx, id, None, 1).await })
        })
        .await?;
        assert!(!again);
        let back = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::set_saved_search_deleted(tx, id, None, 2).await })
        })
        .await?;
        assert!(back);
        assert_eq!(
            ids_of(&storage.saved_searches_made_by(maker, None, 10).await?),
            [id]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_a_search_is_reached_through_a_group_or_a_project_and_never_by_its_maker_twice()
-> TestResult {
    each_database("qry_06_store_reach", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let world = world(storage, &mut source, 1).await;
        let (maker, reader) = (UserId::generate(&mut source), UserId::generate(&mut source));
        let group = GroupId::generate(&mut source).unwrap();
        let (first, second, third, trashed) = (
            search(&mut source, maker, "One", 1),
            search(&mut source, maker, "Two", 2),
            search(&mut source, maker, "Three", 3),
            search(&mut source, maker, "Trashed", 4),
        );
        for each in [&first, &second, &third, &trashed] {
            insert(storage, &mut source, each).await?;
        }
        assert!(share(storage, &mut source, first.id, ShareTarget::Group(group)).await?);
        assert!(!share(storage, &mut source, first.id, ShareTarget::Group(group)).await?);
        share(
            storage,
            &mut source,
            second.id,
            ShareTarget::Project(world.project),
        )
        .await?;
        share(
            storage,
            &mut source,
            trashed.id,
            ShareTarget::Project(world.project),
        )
        .await?;
        let trashed_id = trashed.id;
        changed(storage, &mut source, move |tx| {
            Box::pin(async move {
                AuthStorage::set_saved_search_deleted(tx, trashed_id, Some(at(20)), 1).await
            })
        })
        .await?;
        let groups = [group];
        let projects = [world.project];
        assert_eq!(
            ids_of(&shared_with(storage, reader, &groups, &projects, None).await?),
            [first.id, second.id]
        );
        assert_eq!(
            ids_of(&shared_with(storage, reader, &groups, &[], None).await?),
            [first.id]
        );
        assert_eq!(
            ids_of(&shared_with(storage, reader, &[], &projects, None).await?),
            [second.id]
        );
        assert!(
            shared_with(storage, reader, &[], &[], None)
                .await?
                .is_empty()
        );
        // After a search, the rest.
        assert_eq!(
            ids_of(&shared_with(storage, reader, &groups, &projects, Some(first.id)).await?),
            [second.id]
        );
        // Not the maker's own: that is their own list.
        let own = storage
            .saved_searches_shared_with(
                Reach {
                    person: maker,
                    groups: &groups,
                    projects: &projects,
                },
                None,
                0,
                10,
            )
            .await?;
        assert!(own.is_empty());
        // The columns and shares of a page come in one read each, in order.
        let ids = [first.id, second.id, third.id];
        assert_eq!(storage.columns_of_searches(&ids).await?.len(), 6);
        let shares = storage.shares_of_searches(&ids).await?;
        assert_eq!(
            shares.iter().map(|share| share.target).collect::<Vec<_>>(),
            [
                ShareTarget::Group(group),
                ShareTarget::Project(world.project)
            ]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_stopping_a_share_and_deleting_a_group_take_the_share_rows_away() -> TestResult {
    each_database("qry_06_store_shares_go", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let (maker, reader) = (UserId::generate(&mut source), UserId::generate(&mut source));
        let group = GroupId::generate(&mut source).unwrap();
        let (first, third) = (
            search(&mut source, maker, "One", 1),
            search(&mut source, maker, "Three", 3),
        );
        insert(storage, &mut source, &first).await?;
        insert(storage, &mut source, &third).await?;
        let (id, target) = (first.id, ShareTarget::Group(group));
        share(storage, &mut source, id, target).await?;
        let stopped = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::delete_search_share(tx, id, target).await })
        })
        .await?;
        assert!(stopped);
        let again = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::delete_search_share(tx, id, target).await })
        })
        .await?;
        assert!(!again, "a share that is not there is not stopped");
        // A group that is deleted takes its shares along.
        share(storage, &mut source, id, target).await?;
        share(storage, &mut source, third.id, target).await?;
        let removed = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::delete_shares_with_group(tx, group).await })
        })
        .await?;
        assert_eq!(removed, [first.id, third.id]);
        let reaching = shared_with(storage, reader, &[group], &[], None).await?;
        assert!(reaching.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_a_project_has_one_list_and_a_search_that_is_a_list_cannot_go() -> TestResult {
    each_database("qry_06_store_default_list", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let world = world(storage, &mut source, 1).await;
        let maker = UserId::generate(&mut source);
        let (first, second) = (
            search(&mut source, maker, "One", 1),
            search(&mut source, maker, "Two", 2),
        );
        insert(storage, &mut source, &first).await?;
        insert(storage, &mut source, &second).await?;
        let project = world.project;
        assert_eq!(storage.project_default_list(project).await?, None);
        for chosen in [first.id, second.id] {
            let list = ProjectDefaultList {
                project,
                search: chosen,
            };
            changed(storage, &mut source, move |tx| {
                Box::pin(async move { AuthStorage::put_project_default_list(tx, &list).await })
            })
            .await?;
        }
        // The second replaced the first.
        assert_eq!(
            storage
                .project_default_list(project)
                .await?
                .map(|list| list.search),
            Some(second.id)
        );
        let (other, mine) = (first.id, second.id);
        let kept = changed(storage, &mut source, move |tx| {
            Box::pin(async move {
                AuthStorage::clear_project_default_list(tx, project, Some(other)).await
            })
        })
        .await?;
        assert!(!kept, "only the search that is the list is taken away");
        let cleared = changed(storage, &mut source, move |tx| {
            Box::pin(async move {
                AuthStorage::clear_project_default_list(tx, project, Some(mine)).await
            })
        })
        .await?;
        assert!(cleared);
        assert_eq!(storage.project_default_list(project).await?, None);
        // A project or a search that is not there is refused.
        let nowhere = ProjectId::generate(&mut source).unwrap();
        let refused = changed(storage, &mut source, move |tx| {
            Box::pin(async move {
                AuthStorage::put_project_default_list(
                    tx,
                    &ProjectDefaultList {
                        project: nowhere,
                        search: mine,
                    },
                )
                .await
            })
        })
        .await;
        assert!(refused.is_err());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_a_person_who_is_removed_takes_the_searches_shared_with_nobody_along() -> TestResult
{
    each_database("qry_06_store_removal", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let world = world(storage, &mut source, 1).await;
        let (maker, other) = (UserId::generate(&mut source), UserId::generate(&mut source));
        let (private, shared, theirs) = (
            search(&mut source, maker, "Private", 1),
            search(&mut source, maker, "Shared", 2),
            search(&mut source, other, "Theirs", 3),
        );
        for each in [&private, &shared, &theirs] {
            insert(storage, &mut source, each).await?;
        }
        share(
            storage,
            &mut source,
            shared.id,
            ShareTarget::Project(world.project),
        )
        .await?;
        let gone = changed(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::delete_private_searches_of(tx, maker).await })
        })
        .await?;
        assert_eq!(gone, [private.id]);
        assert_eq!(storage.saved_search(private.id).await?, None);
        assert!(storage.columns_of_searches(&[private.id]).await?.is_empty());
        assert!(storage.saved_search(shared.id).await?.is_some());
        assert!(storage.saved_search(theirs.id).await?.is_some());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_06_the_shared_list_leaves_out_a_number_of_searches_after_a_search() -> TestResult {
    each_database("qry_06_store_offset", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let world = world(storage, &mut source, 1).await;
        let (maker, reader) = (UserId::generate(&mut source), UserId::generate(&mut source));
        let mut made = Vec::new();
        for number in 0..6 {
            let each = search(&mut source, maker, &format!("Search {number}"), number);
            insert(storage, &mut source, &each).await?;
            share(
                storage,
                &mut source,
                each.id,
                ShareTarget::Project(world.project),
            )
            .await?;
            made.push(each.id);
        }
        let projects = [world.project];
        let page = |after: Option<SavedSearchId>, skip: u64, limit: u64| {
            storage.saved_searches_shared_with(
                Reach {
                    person: reader,
                    groups: &[],
                    projects: &projects,
                },
                after,
                skip,
                limit,
            )
        };
        // Past a number from the start, and past a number after a search: the offset counts the
        // rows after the search.
        assert_eq!(ids_of(&page(None, 2, 2).await?), made[2..4]);
        assert_eq!(ids_of(&page(Some(made[0]), 2, 10).await?), made[3..]);
        assert_eq!(ids_of(&page(Some(made[4]), 0, 10).await?), made[5..]);
        assert!(page(Some(made[4]), 5, 10).await?.is_empty());
        Ok(())
    })
    .await
}
