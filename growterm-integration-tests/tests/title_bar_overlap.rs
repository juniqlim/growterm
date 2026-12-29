//! 투명 탭바에서 화면을 지워도 프롬프트가 메뉴바에 가려지지 않는지,
//! 앱을 띄워 실제로 그려진 픽셀로 검증한다.

use std::path::Path;
use std::time::Duration;

use growterm_integration_tests::frame::{Frame, Ink};
use growterm_integration_tests::{
    build_binary, cleanup, parse_dump, parse_layout, spawn_command, wait_for_dump_matching,
};

const TIMEOUT: Duration = Duration::from_secs(10);

// 따옴표로 나눠 두어 입력한 명령줄 자체는 FULL, DONE과 일치하지 않는다.
const THEN: &str = "echo DO''NE\n";

struct Screen {
    cursor: (u16, u16),
    rows: Vec<String>,
    covered_h: f32,
    frame: Frame,
}

impl Screen {
    fn row_of(&self, text: &str) -> Option<usize> {
        self.rows.iter().position(|row| row == text)
    }
}

/// `text`만 있는 줄이 나올 때까지 기다린다. `prompt_after`면 그 아래에
/// 다음 프롬프트까지 떠서 화면이 더 바뀌지 않을 때까지 기다린다.
fn wait_for_row(
    dump: &Path,
    frame: &Path,
    child: &mut std::process::Child,
    text: &str,
    prompt_after: bool,
) -> Option<Screen> {
    let content = wait_for_dump_matching(dump, TIMEOUT, child, |d| {
        let ((row, col), rows) = split(d);
        rows.iter()
            .position(|r| r == text)
            .is_some_and(|at| !prompt_after || (row as usize > at && col > 0))
    })?;
    let ((row, col), rows) = split(&content);
    Some(Screen {
        cursor: (row, col),
        rows,
        covered_h: parse_layout(&content).1,
        frame: Frame::parse(&std::fs::read(frame).ok()?),
    })
}

fn split(dump: &str) -> ((u16, u16), Vec<String>) {
    let (row, col, rows) = parse_dump(dump);
    ((row, col), rows)
}

/// `input`은 화면을 채운 뒤 셸이 기다리는 동안 미리 입력해 둘 명령을 만든다.
fn assert_visible_after(name: &str, input: impl Fn(&str) -> String) {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_title_bar_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // 사용자의 설정 대신 이 테스트에 맞춘 설정을 쓴다. 비활성 창을 물들이는
    // 색은 픽셀 밝기를 바꾸므로 끈다.
    let config_dir = dir.join(".config/growterm");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("config.toml"),
        "transparent_tab_bar = true\nheader_opacity = 0.8\nunfocused_tint = 0.0\n",
    )
    .unwrap();

    let (dump, frame, go) = (dir.join("grid"), dir.join("frame"), dir.join("go"));
    // 채워진 화면을 확인할 때까지 셸을 붙잡아 둔다.
    let fill = "seq 200; echo FU''LL; until [ -e ~/go ]; do sleep 0.05; done";
    let mut child = spawn_command(&bin)
        .env("HOME", &dir)
        .env("GROWTERM_GRID_DUMP", &dump)
        .env("GROWTERM_FRAME_DUMP", &frame)
        .env("GROWTERM_TEST_INPUT", input(fill))
        .spawn()
        .expect("failed to launch growterm");

    let filled = wait_for_row(&dump, &frame, &mut child, "FULL", false);
    std::fs::write(&go, "").unwrap();
    let cleared = wait_for_row(&dump, &frame, &mut child, "DONE", true);

    cleanup(&mut child, &dump);
    let _ = std::fs::remove_dir_all(&dir);

    let filled = filled.expect("no dump after filling the screen");
    let full_row = filled.row_of("FULL").expect("screen was not filled");
    assert!(filled.covered_h > 0.0, "title bar should cover something");
    // 꽉 찬 화면은 메뉴바 밑으로 지나간다: 맨 윗줄은 덮이고 마지막 출력은 또렷하다.
    assert_eq!(filled.frame.cell(0.0, 0, 0), Ink::Dimmed, "top row of a full screen");
    assert_eq!(filled.frame.cell(0.0, full_row, 0), Ink::Clear, "last output");

    let cleared = cleared.expect("no dump after clearing the screen");
    assert!(cleared.row_of("DONE").is_some(), "command did not run: {:?}", cleared.rows);
    assert!(cleared.row_of("200").is_none(), "screen was not cleared: {:?}", cleared.rows);
    assert_eq!(
        cleared.frame.ink_above(cleared.covered_h),
        Ink::Blank,
        "something is drawn under the title bar"
    );
    let wrong = cleared.frame.mismatches(cleared.covered_h, &cleared.rows, cleared.cursor);
    assert!(wrong.is_empty(), "drawn cells differ from the text:\n{}", wrong.join("\n"));
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn prompt_is_visible_after_clear() {
    assert_visible_after("clear", |fill| format!("{fill}; clear; {THEN}"));
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn prompt_is_visible_after_ctrl_l() {
    // 미리 입력된 Ctrl+L은 셸이 다음 프롬프트에서 처리한다.
    assert_visible_after("ctrl_l", |fill| format!("{fill}\n\x0c{THEN}"));
}
