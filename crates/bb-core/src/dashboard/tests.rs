use super::*;

const fn place(column: u32, row: u32, width: u32, height: u32) -> BoxPlace {
    BoxPlace {
        column,
        row,
        width,
        height,
    }
}

fn timer_at(place: BoxPlace) -> BoxSpec {
    BoxSpec {
        kind: BoxKind::MyTimer,
        place,
        title: "Timer".to_owned(),
        source: None,
        options: BoxOptions::default(),
    }
}

#[test]
fn cfg_03_a_box_is_at_least_three_by_two_inside_twelve_columns() {
    assert!(place(0, 0, 3, 2).is_valid());
    assert!(place(9, 0, 3, 2).is_valid());
    assert!(place(0, 0, GRID_COLUMNS, BOX_HEIGHT_MAX).is_valid());
    for bad in [
        place(0, 0, 2, 2),
        place(0, 0, 3, 1),
        place(10, 0, 3, 2),
        place(0, 0, 13, 2),
        place(0, 0, 3, BOX_HEIGHT_MAX + 1),
        place(0, GRID_ROWS_MAX, 3, 2),
    ] {
        assert!(!bad.is_valid(), "{bad:?}");
    }
}

#[test]
fn cfg_03_boxes_may_not_overlap_and_a_dashboard_holds_twenty() {
    let side_by_side = [timer_at(place(0, 0, 6, 2)), timer_at(place(6, 0, 6, 2))];
    assert!(boxes_are_valid(&side_by_side));
    let over = [timer_at(place(0, 0, 6, 2)), timer_at(place(5, 1, 6, 2))];
    assert!(!boxes_are_valid(&over));
    let row_of = |at: u32| timer_at(place(0, at * 2, 3, 2));
    let full: Vec<BoxSpec> = (0..20).map(row_of).collect();
    assert!(boxes_are_valid(&full));
    let more: Vec<BoxSpec> = (0..21).map(row_of).collect();
    assert!(!boxes_are_valid(&more));
}

#[test]
fn cfg_03_each_kind_takes_its_own_options_and_none_sorts_by_size() {
    let chart = |by: Option<&str>, shape: Option<ChartShape>| BoxSpec {
        kind: BoxKind::NumbersAndChart,
        place: place(0, 0, 6, 4),
        title: "Open bugs".to_owned(),
        source: Some(BoxSource::Text(String::new())),
        options: BoxOptions {
            by: by.map(str::to_owned),
            shape,
            span: None,
        },
    };
    assert!(chart(Some("assignedTo"), Some(ChartShape::Bars)).is_valid());
    assert!(chart(None, Some(ChartShape::Number)).is_valid());
    assert!(!chart(Some("assignedTo"), Some(ChartShape::Number)).is_valid());
    assert!(!chart(None, None).is_valid());
    let mut timer = timer_at(place(0, 0, 3, 2));
    assert!(timer.is_valid());
    timer.source = Some(BoxSource::Text(String::new()));
    assert!(!timer.is_valid(), "a timer reads no search");
    let mut week = timer_at(place(0, 0, 3, 2));
    week.kind = BoxKind::TimeTotals;
    week.options.span = Some(TimeSpan::MyWeek);
    assert!(week.is_valid());
    week.options.span = Some(TimeSpan::Search);
    assert!(!week.is_valid(), "the time of a search needs a search");
}

#[test]
fn cfg_03_packing_closes_every_gap_and_depends_only_on_the_boxes_kept() {
    let top = place(0, 0, 6, 2);
    let hidden = place(6, 0, 6, 4);
    let under_hidden = place(6, 4, 6, 2);
    let under_top = place(0, 6, 12, 2);
    let all = [top, hidden, under_hidden, under_top];
    assert_eq!(
        pack(&all),
        [top, hidden, under_hidden, place(0, 6, 12, 2)],
        "a packed grid stays as it is"
    );
    let kept = [top, under_hidden, under_top];
    let packed = pack(&kept);
    assert_eq!(
        packed,
        [top, place(6, 0, 6, 2), place(0, 2, 12, 2)],
        "the box under the hidden one moves up, and so does the one below"
    );
    assert_eq!(pack(&packed), packed);
}

#[test]
fn cfg_03_the_ready_made_boxes_are_valid_and_named_once() {
    let mut row = 0;
    for entry in READY_MADE_BOXES {
        let spec = entry.spec("Title".to_owned(), 0, row);
        assert!(spec.is_valid(), "{:?}", entry.which);
        row += entry.height;
    }
    assert_eq!(READY_MADE_BOXES.len(), ReadyMade::ALL.len());
    assert!(
        READY_MADE_BOXES
            .iter()
            .all(|entry| entry.asks.is_none() || entry.text.is_some()),
        "a box that asks something reads a search the answers are written into"
    );
    for which in ReadyMade::ALL {
        assert!(ready_made(*which).is_some(), "{which:?}");
    }
    for start in HomeStart::ALL {
        let boxes = home_boxes(*start);
        assert!(boxes.iter().all(|(which, _)| ready_made(*which).is_some()));
        let home: Vec<BoxPlace> = boxes.iter().map(|(_, place)| *place).collect();
        assert_eq!(pack(&home), home, "the places of Home are packed");
    }
}

#[test]
fn cfg_03_a_dashboard_shared_with_one_project_and_nothing_else_reads_that_project() {
    use crate::id::{GroupId, ProjectId, SequentialIds};
    let mut source = SequentialIds::default();
    let (Ok(dashboard), Ok(web), Ok(ops), Ok(team)) = (
        DashboardId::generate(&mut source),
        ProjectId::generate(&mut source),
        ProjectId::generate(&mut source),
        GroupId::generate(&mut source),
    ) else {
        panic!("ids");
    };
    let shared = |targets: &[ShareTarget]| -> Vec<DashboardShare> {
        targets
            .iter()
            .map(|target| DashboardShare {
                dashboard,
                target: *target,
                shared_at: Timestamp::UNIX_EPOCH,
            })
            .collect()
    };
    assert_eq!(project_read(&shared(&[])), None);
    assert_eq!(
        project_read(&shared(&[ShareTarget::Project(web)])),
        Some(web)
    );
    assert_eq!(project_read(&shared(&[ShareTarget::Group(team)])), None);
    assert_eq!(
        project_read(&shared(&[
            ShareTarget::Project(web),
            ShareTarget::Group(team)
        ])),
        None
    );
    assert_eq!(
        project_read(&shared(&[
            ShareTarget::Project(web),
            ShareTarget::Project(ops)
        ])),
        None
    );
}

#[test]
fn cfg_03_home_starts_with_my_timer_only_where_no_sidebar_shows_the_timer() {
    let has_timer = |start| {
        home_boxes(start)
            .iter()
            .any(|(which, _)| *which == ReadyMade::MyTimer)
    };
    assert!(has_timer(HomeStart::WithTimer));
    assert!(!has_timer(HomeStart::WithoutTimer));
    assert!(
        home_boxes(HomeStart::WithoutTimer)
            .iter()
            .all(|(_, place)| place.width == GRID_COLUMNS)
    );
}
