//! 마우스와 창 크기 이벤트에 창이 어떻게 반응하는지 앱을 띄워 고정해 둔다.
//! `app.rs`의 구조를 바꿔도 이 동작은 그대로여야 한다.
#![cfg(target_os = "macos")]

use growterm_integration_tests::driver::{down, drag, up, Driver, State};

const NEW_TAB: &str = "key 17 cmd";

/// 마우스를 쓰는 프로그램처럼, 받은 마우스 신호를 글자로 화면에 보여 준다.
/// 탭 바가 생기면 맨 윗줄이 스크롤백으로 올라가므로 몇 줄 아래에 쓴다.
/// 따옴표로 나눠 두어 입력한 명령줄 자체는 `LETTERS`와 일치하지 않는다.
const MOUSE_PROGRAM: &str = "clear; stty -echo -icanon; printf '\\033[?1002h\\033[?1006h\\n\\n'; echo ABCDE''FGHIJ; cat -v\n";
const LETTERS: &str = "ABCDEFGHIJ";

fn mouse_program_ready(s: &State) -> bool {
    s.row_of(LETTERS).is_some() && s.text("mouse_mode") != "0"
}

/// 탭을 `count`개로 늘린다.
fn open_tabs(app: &mut Driver, count: usize) -> State {
    let mut state = app.wait("the first tab", |s| s.tabs().len() == 1);
    for opened in 2..=count {
        app.send(&[NEW_TAB.into()]);
        state = app.wait("a new tab", |s| s.tabs().len() == opened);
    }
    state
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn dragging_selects_text() {
    let mut app = Driver::launch("select", "clear; echo ABCDE''FGHIJ\n");
    let s = app.wait("the letters", |s| s.row_of(LETTERS).is_some());
    let row = s.row_of(LETTERS).unwrap();

    app.send(&[down(s.cell_at(row, 2), ""), drag(s.cell_at(row, 4)), up(s.cell_at(row, 5))]);
    app.wait("the selection", |s| s.text("selection") == "CDEF");

    app.send(&[down(s.cell_at(row, 7), ""), up(s.cell_at(row, 7))]);
    app.wait("a click to clear it", |s| s.text("selection").is_empty());
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_program_using_the_mouse_gets_the_drag_unless_shift_is_held() {
    let mut app = Driver::launch("program", MOUSE_PROGRAM);
    let s = app.wait("the program", mouse_program_ready);
    let row = s.row_of(LETTERS).unwrap();

    // Shift를 누르고 시작하면 터미널이 선택하고 프로그램은 아무것도 받지 않는다.
    app.send(&[down(s.cell_at(row, 2), "shift"), drag(s.cell_at(row, 4)), up(s.cell_at(row, 5))]);
    let shifted = app.wait("the selection", |s| s.text("selection") == "CDEF");
    assert!(!shifted.screen.join("").contains("[<"), "{shifted:#?}");

    // Shift 없이 끌면 누름, 끌기, 떼기를 모두 프로그램이 받고 선택은 지워진다.
    app.send(&[down(s.cell_at(row, 2), ""), drag(s.cell_at(row, 4)), up(s.cell_at(row, 5))]);
    let line = row + 1;
    let reports = format!("^[[<0;3;{line}M^[[<32;5;{line}M^[[<0;6;{line}m");
    let plain = app.wait("the reports", |s| s.screen.join("").contains(&reports));
    assert_eq!(plain.text("selection"), "");
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_program_hears_a_release_over_the_tab_bar() {
    let mut app = Driver::launch("release", MOUSE_PROGRAM);
    app.wait("the program", mouse_program_ready);
    let s = open_tabs(&mut app, 2);
    // 프로그램이 있는 첫 탭으로 돌아간다.
    let first = s.tabs()[0].clone();
    app.send(&[down(s.tab_at(0, 0.5), ""), up(s.tab_at(0, 0.5))]);
    let s = app.wait("the program again", |s| s.text("active") == first && mouse_program_ready(s));
    let row = s.row_of(LETTERS).unwrap();

    app.send(&[down(s.cell_at(row, 2), ""), up(s.tab_at(1, 0.5))]);
    let s = app.wait("the release", |s| s.screen.join("").contains('m'));
    assert_eq!(s.text("active"), first, "탭 바 위에서 떼도 탭은 바뀌지 않는다");
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn tabs_switch_move_and_close_with_the_mouse() {
    let mut app = Driver::launch("tabs", "clear\n");
    let s = open_tabs(&mut app, 3);
    let ids = s.tabs();
    let [a, b, c] = [&ids[0], &ids[1], &ids[2]];

    // 누르면 그 탭으로 바뀐다.
    app.send(&[down(s.tab_at(0, 0.5), ""), up(s.tab_at(0, 0.5))]);
    app.wait("the first tab", |s| s.text("active") == a);

    // 끌면 자리가 바뀐다.
    app.send(&[down(s.tab_at(0, 0.5), ""), drag(s.tab_at(2, 0.5)), up(s.tab_at(2, 0.5))]);
    let moved = [b.clone(), c.clone(), a.clone()];
    app.wait("the new order", |s| s.tabs() == moved);

    // 닫기 버튼은 그 위에서 떼야 닫힌다. 뒤이은 탭 전환으로 처리가 끝났음을 안다.
    let hover = |at: (f64, f64)| format!("move {} {}", at.0, at.1);
    let close = s.tab_at(0, 0.02);
    app.send(&[hover(close), down(close, ""), up(s.tab_at(1, 0.5))]);
    app.send(&[down(s.tab_at(1, 0.5), ""), up(s.tab_at(1, 0.5))]);
    let kept = app.wait("the switch", |s| s.text("active") == c);
    assert_eq!(kept.tabs(), moved);
    app.send(&[hover(close), down(close, ""), up(close)]);
    app.wait("the tab to close", |s| s.tabs() == [c.clone(), a.clone()]);
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_tab_dropped_outside_the_bar_leaves_the_window() {
    let mut app = Driver::launch("tear", "clear\n");
    let s = open_tabs(&mut app, 2);
    let ids = s.tabs();

    app.send(&[down(s.tab_at(1, 0.5), ""), up(s.cell_at(5, 5))]);
    app.wait("the tab to leave", |s| s.tabs() == ids[..1]);
    assert!(app.is_running());
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn the_grid_follows_the_window_size() {
    let mut app = Driver::launch("resize", "clear\n");
    let s = app.wait("the grid", |s| s.numbers("grid")[0] > 0.0);
    let cell = s.numbers("cell");
    let above = s.numbers("content_y")[0];

    for (cols, rows) in [(50.0, 12.0), (90.0, 30.0)] {
        let (w, h) = ((cols + 0.5) * cell[0], above + (rows + 0.5) * cell[1]);
        app.send(&[format!("resize {} {}", w as u32, h as u32)]);
        app.wait("the new grid", |s| s.numbers("grid") == [cols, rows]);
    }
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_second_tab_does_not_push_the_top_line_away() {
    let mut app = Driver::launch("topline", "clear; echo ABCDE''FGHIJ\n");
    app.wait("the letters", |s| s.row_of(LETTERS) == Some(0));
    let s = open_tabs(&mut app, 2);
    let first = s.tabs()[0].clone();

    app.send(&[down(s.tab_at(0, 0.5), ""), up(s.tab_at(0, 0.5))]);
    let s = app.wait("the first tab", |s| s.text("active") == first);
    assert_eq!(s.row_of(LETTERS), Some(0), "{s:#?}");
}
