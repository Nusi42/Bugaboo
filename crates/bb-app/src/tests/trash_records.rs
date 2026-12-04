//! The daily clean-up empties the saved searches, dashboards and releases of the trash after its
//! period, like its issues and files (PRIV-05, ADR-0045, amendment 2026-11-24); the store's part,
//! with the parts and the events of each, is tested on both databases in `bb-store`.

use bb_core::id::{ProjectId, ReleaseId, SavedSearchId, UserId};
use bb_core::project_release::{Release, ReleaseState};
use bb_core::saved_search::{
    BoardOptions, CalendarOptions, MapOptions, SavedSearch, TimelineOptions, ViewKind,
};
use bb_core::version::FIRST_VERSION;

use super::world::{Outcome, World};

#[tokio::test]
async fn priv_05_the_clean_up_empties_saved_searches_and_releases_of_the_trash() -> Outcome {
    let world = World::new().await?;
    let now = world.ctx().now();
    let ctx = world.ctx();
    let mut ids = ctx.ids();
    let person = UserId::generate(&mut ids);
    let search = SavedSearch {
        id: SavedSearchId::generate(&mut ids).map_err(|error| error.to_string())?,
        name: "Open bugs".to_owned(),
        text: "status is open".to_owned(),
        maker: person,
        view: ViewKind::List,
        group_by: None,
        timeline: TimelineOptions::default(),
        board: BoardOptions::default(),
        calendar: CalendarOptions::default(),
        map: MapOptions::default(),
        created_at: now,
        updated_at: now,
        deleted_at: Some(now),
        version: FIRST_VERSION,
    };
    let release = Release {
        id: ReleaseId::generate(&mut ids).map_err(|error| error.to_string())?,
        project: ProjectId::generate(&mut ids).map_err(|error| error.to_string())?,
        name: "1.0".to_owned(),
        release_date: None,
        state: ReleaseState::Planned,
        released_on: None,
        made_by: person,
        made_at: now,
        changed_by: person,
        changed_at: now,
        deleted_at: Some(now),
        version: FIRST_VERSION,
    };
    drop(ids);
    {
        let mut shared = world.store.lock();
        shared.state.saved_searches.push(search);
        shared.state.releases.push(release);
    }
    // The trash keeps them for *Undo* during its period.
    assert_eq!(world.ctx().clean_up_files().await?.records, 0);
    let period = bb_core::keeping::rule(bb_core::keeping::KeepKind::Trash)
        .length(&bb_core::settings::Layers::default());
    world
        .clock
        .advance(bb_core::time::days(period.count).as_secs() + 1);
    assert_eq!(world.ctx().clean_up_files().await?.records, 2);
    let shared = world.store.lock();
    assert!(shared.state.saved_searches.is_empty());
    assert!(shared.state.releases.is_empty());
    Ok(())
}
