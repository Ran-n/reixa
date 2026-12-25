/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.634638
+ Revised: 	2026/12/25 16:57:41.459219
*/

use reixa_layout::{Cell, Columns, Grid, Layout, Place, Point, Rect, Rule, WindowInfo};

const LEFT: Rect = Rect::new(-2560, 0, 0, 1400);
const fn at(row: usize, col: usize) -> Cell {
    Cell { row, col }
}
fn grid() -> Grid {
    Grid::new(1, "Terminals", "left", (3, 4))
}

#[test]
fn cells_tile_the_monitor_without_gaps() {
    let g = grid();
    for columns in [Columns::Normal, Columns::WithExtra] {
        let mut cells = g.cells();
        if columns == Columns::WithExtra {
            cells.extend(g.extra_cells());
        }
        let area: i64 =
            cells.iter().map(|c| g.rect(*c, LEFT, columns)).map(|r| i64::from(r.width()) * i64::from(r.height())).sum();
        assert_eq!(area, 2560 * 1400);
    }
    assert_eq!(g.rect(at(0, 0), LEFT, Columns::Normal), Rect::new(-2560, 0, -1920, 467));
    assert_eq!(g.rect(at(2, 4), LEFT, Columns::WithExtra), Rect::new(-512, 933, 0, 1400));
}

#[test]
fn merging_takes_in_the_merged_cells_it_touches() {
    let mut g = grid();
    g.merge(at(0, 0), at(0, 1));
    g.merge(at(0, 1), at(1, 1));
    assert_eq!(g.merged.len(), 1);
    assert_eq!(g.cells().len(), 9);
    assert_eq!(g.owner(at(1, 0)), at(0, 0));
    assert_eq!(g.rect(at(0, 0), LEFT, Columns::Normal), Rect::new(-2560, 0, -1280, 933));
    g.split(at(1, 1));
    assert_eq!(g.cells().len(), 12);
    g.merge(at(0, 3), at(0, 4));
    assert!(g.merged.is_empty(), "the added column isn't the grid's own");
}

#[test]
fn a_dragged_line_moves_only_its_neighbours_and_never_closes_a_cell() {
    let mut g = grid();
    g.move_col_line(0, 0.4);
    assert!((g.cols[0] - 0.4).abs() < 1e-6 && (g.cols[1] - 0.1).abs() < 1e-6 && (g.cols[2] - 0.25).abs() < 1e-6);
    g.move_col_line(0, 0.9);
    assert!((g.cols[1] - 0.05).abs() < 1e-6);
    let before = g.clone();
    g.move_col_line(3, 0.5);
    assert_eq!(g, before, "the right edge of the monitor isn't a line");
}

#[test]
fn resizing_keeps_the_other_side_and_drops_what_no_longer_fits() {
    let mut g = grid();
    g.move_row_line(0, 0.5);
    g.merge(at(0, 2), at(0, 3));
    g.remember(Place { cell: at(0, 3), app: "a".into(), title: "t".into(), window: 1 }, &[1]);
    let rows = g.rows.clone();
    g.resize(3, 3);
    assert_eq!((g.rows == rows, g.merged.len(), g.places.len()), (true, 0, 0));
    g.resize(0, 99);
    assert_eq!((g.rows.len(), g.cols.len()), (1, 12));
}

#[test]
fn rules_match_every_part_they_fill_in() {
    let w = WindowInfo {
        app: "alacritty.exe".into(),
        title: "sw 1".into(),
        running: vec!["powershell.exe".into(), "claude.exe".into()],
    };
    let rule =
        |app: &str, title: &str, running: &str| Rule { app: app.into(), title: title.into(), running: running.into() };
    assert!(rule("Alacritty", "", "claude").matches(&w));
    assert!(rule("", "SW", "").matches(&w));
    assert!(!rule("alacritty", "", "vim").matches(&w));
    assert!(!rule("lacritty", "", "").matches(&w));
    assert!(!rule(" ", "", "").matches(&w), "an empty rule collects nothing");
}

#[test]
fn a_window_has_one_place_and_a_cell_only_the_windows_stacked_in_it() {
    let mut g = grid();
    let place = |cell, window| Place { cell, app: "a".into(), title: "New tab".into(), window };
    g.remember(place(at(0, 0), 1), &[1]);
    g.remember(place(at(0, 1), 1), &[1]);
    g.remember(place(at(1, 1), 3), &[3]);
    g.remember(place(at(0, 1), 2), &[2]);
    assert_eq!(g.places, vec![place(at(1, 1), 3), place(at(0, 1), 2)]);
    g.remember(place(at(1, 1), 4), &[3, 4]);
    g.remember(Place { title: "Mail".into(), ..place(at(1, 1), 3) }, &[3, 4]);
    let windows = |g: &Grid| g.places.iter().map(|p| p.window).collect::<Vec<_>>();
    assert_eq!(windows(&g), [3, 2, 4], "a new title doesn't change which one is on top");
    g.forget(3);
    assert_eq!(windows(&g), [2, 4]);
}

#[test]
fn the_right_and_bottom_edges_belong_to_the_next_cell() {
    let r = Rect::new(0, 0, 10, 10);
    assert!(r.contains(Point { x: 0, y: 9 }) && !r.contains(Point { x: 10, y: 0 }));
}

#[test]
fn a_grid_moves_to_another_monitor_and_swaps_with_the_one_there() {
    let grids = vec![grid(), Grid::new(2, "Reading", "tall", (2, 1))];
    let mut l = Layout { grids, hidden_monitors: vec!["main".into()], ..Layout::default() };
    let monitors = |l: &Layout| l.grids.iter().map(|g| g.monitor.clone()).collect::<Vec<_>>();
    l.move_grid(1, "main");
    assert_eq!((monitors(&l), l.hidden_monitors.len()), (vec!["main".into(), "tall".into()], 0));
    l.move_grid(1, "tall");
    assert_eq!(monitors(&l), ["tall", "main"]);
    l.move_grid(1, "tall");
    assert_eq!(monitors(&l), ["tall", "main"], "already there");
}
