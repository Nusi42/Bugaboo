//! The saved searches as tables of cases: shares, presentations and the options of the views.

use super::*;

fn column(field: &str, width: Option<u32>) -> Column {
    Column {
        field: field.to_owned(),
        width,
    }
}

#[test]
fn qry_06_the_starting_presentation_is_a_list_with_the_columns_of_the_project() {
    let starting = Presentation::default();
    assert_eq!(starting.view, ViewKind::List);
    assert!(starting.columns.is_empty() && starting.group_by.is_none());
    assert!(starting.is_valid());
}

#[test]
fn qry_06_a_share_tells_a_group_from_a_project_by_a_word_and_an_id() {
    let mut ids = crate::id::SequentialIds::default();
    let group = GroupId::generate(&mut ids).unwrap();
    let project = ProjectId::generate(&mut ids).unwrap();
    assert_eq!(ShareTarget::Group(group).kind().code(), "group");
    assert_eq!(ShareTarget::Project(project).kind().code(), "project");
    let named = |kind: ShareKind, id: String| ShareTarget::parse(kind, &id);
    assert_eq!(
        named(ShareKind::Group, group.to_string()),
        Some(ShareTarget::Group(group))
    );
    assert_eq!(ShareTarget::parse(ShareKind::Group, "not an id"), None);
    assert_eq!(ShareTarget::Group(group).id_text(), group.to_string());
    assert_eq!(ShareTarget::Project(project).id_text(), project.to_string());
}

#[test]
fn qry_06_a_presentation_is_kept_as_rows_and_read_back_in_order() {
    let presentation = Presentation {
        columns: vec![column("title", Some(300)), column("status", None)],
        group_by: Some("statusGroup".to_owned()),
        // Read back, a search always names the options of its timeline, board and calendar.
        timeline: Some(TimelineOptions::default()),
        board: Some(BoardOptions::default()),
        calendar: Some(CalendarOptions::default()),
        map: Some(MapOptions::default()),
        ..Presentation::default()
    };
    let mut ids = crate::id::SequentialIds::default();
    let id = SavedSearchId::generate(&mut ids).unwrap();
    let mut rows = presentation.rows(id);
    assert_eq!(
        rows.iter().map(|row| row.position).collect::<Vec<_>>(),
        [0, 1]
    );
    rows.reverse();
    let search = SavedSearch {
        id,
        name: "Mine".to_owned(),
        text: String::new(),
        maker: UserId::generate(&mut ids),
        view: presentation.view,
        group_by: presentation.group_by.clone(),
        timeline: TimelineOptions::default(),
        board: BoardOptions::default(),
        calendar: CalendarOptions::default(),
        map: MapOptions::default(),
        created_at: Timestamp::UNIX_EPOCH,
        updated_at: Timestamp::UNIX_EPOCH,
        deleted_at: None,
        version: 1,
    };
    assert_eq!(Presentation::of(&search, &rows), presentation);
}

#[test]
fn qry_06_a_presentation_keeps_columns_once_in_range_and_words_only() {
    let presentation = |columns: Vec<Column>, group_by: Option<&str>| Presentation {
        columns,
        group_by: group_by.map(str::to_owned),
        ..Presentation::default()
    };
    let good = presentation(
        vec![column("status", None), column("Due-date (2)", Some(120))],
        Some("statusGroup"),
    );
    assert!(good.is_valid());
    assert_eq!(
        good.fields().collect::<Vec<_>>(),
        ["status", "Due-date (2)", "statusGroup"]
    );
    for bad in [
        presentation(
            vec![column("status", None), column("status", Some(90))],
            None,
        ),
        presentation(
            vec![column("status", Some(*COLUMN_WIDTH_RANGE.start() - 1))],
            None,
        ),
        presentation(
            vec![column("status", Some(*COLUMN_WIDTH_RANGE.end() + 1))],
            None,
        ),
        presentation(vec![column("", None)], None),
        presentation(vec![column(" padded ", None)], None),
        presentation(
            vec![column("status", None)],
            Some(
                "two
lines",
            ),
        ),
        presentation(vec![column(&"w".repeat(WORD_MAX + 1), None)], None),
        presentation(
            (0..=COLUMNS_MAX)
                .map(|at| column(&format!("field{at}"), None))
                .collect(),
            None,
        ),
    ] {
        assert!(!bad.is_valid(), "{bad:?}");
    }
    let widest = presentation(
        (0..COLUMNS_MAX)
            .map(|at| column(&format!("field{at}"), None))
            .collect(),
        None,
    );
    assert!(widest.is_valid());
}

#[test]
fn plan_01_a_timeline_keeps_two_different_date_fields_by_their_words() {
    let timeline = |dates: Option<(&str, &str)>| Presentation {
        view: ViewKind::Timeline,
        timeline: Some(TimelineOptions {
            dates: dates.map(|(start, end)| (start.to_owned(), end.to_owned())),
            plan_by_effort: true,
            zoom: Zoom::Month,
            deadline_drivers: false,
        }),
        ..Presentation::default()
    };
    assert!(timeline(None).is_valid());
    let own = timeline(Some(("Kick-off", "Launch")));
    assert!(own.is_valid());
    assert_eq!(own.fields().collect::<Vec<_>>(), ["Kick-off", "Launch"]);
    for bad in [Some(("Launch", "Launch")), Some(("", "Launch"))] {
        assert!(!timeline(bad).is_valid(), "{bad:?}");
    }
    assert_eq!(Zoom::from_code("quarter"), Some(Zoom::Quarter));
}

#[test]
fn qry_06_a_map_turns_each_kind_off_once_and_names_no_field() {
    let mut ids = crate::id::SequentialIds::default();
    let kinds: Vec<RelationKindId> = (0..=MAP_HIDDEN_KINDS_MAX)
        .map(|_| RelationKindId::generate(&mut ids).unwrap())
        .collect();
    let map = |hidden: &[RelationKindId]| Presentation {
        view: ViewKind::Map,
        map: Some(MapOptions {
            hidden_kinds: hidden.to_vec(),
            part_of: false,
        }),
        ..Presentation::default()
    };
    let two = map(&kinds[..2]);
    assert!(two.is_valid());
    assert_eq!(two.fields().count(), 0);
    assert!(map(&kinds[..MAP_HIDDEN_KINDS_MAX]).is_valid());
    assert!(!map(&kinds).is_valid());
    assert!(!map(&[kinds[0], kinds[0]]).is_valid());
    // Taken into a search, and read back.
    let mut search = SavedSearch {
        id: SavedSearchId::generate(&mut ids).unwrap(),
        name: "Map".to_owned(),
        text: String::new(),
        maker: UserId::generate(&mut ids),
        view: ViewKind::List,
        group_by: None,
        timeline: TimelineOptions::default(),
        board: BoardOptions::default(),
        calendar: CalendarOptions::default(),
        map: MapOptions::default(),
        created_at: Timestamp::UNIX_EPOCH,
        updated_at: Timestamp::UNIX_EPOCH,
        deleted_at: None,
        version: 1,
    };
    search.take_presentation(&two);
    assert_eq!(Presentation::of(&search, &[]).map, two.map);
    // A presentation that does not name the map keeps it.
    search.take_presentation(&Presentation::default());
    assert_eq!(Presentation::of(&search, &[]).map, two.map);
}
