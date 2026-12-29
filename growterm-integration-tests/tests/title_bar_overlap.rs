//! 투명 탭바에서 화면을 지워도 프롬프트가 메뉴바에 가려지지 않는지 앱을 띄워 검증한다.

use std::time::Duration;

use growterm_integration_tests::{
    build_binary, cleanup, parse_dump, parse_layout, spawn_command, wait_for_dump_matching,
};

// 앱은 덤프 파일이 없을 때만 새로 쓰므로, 테스트가 이전 파일을 지우기 전에
// 그려진 화면은 놓친다. 확인할 화면마다 sleep 뒤에 한 줄을 더 출력해 다시 쓰게 한다.
// 따옴표로 나눠 두어 입력한 명령줄 자체는 FULL, DONE과 일치하지 않는다.
const FILL: &str = "seq 200; sleep 1; echo FU''LL; sleep 2";
const THEN: &str = "sleep 1; echo DO''NE\n";

fn has_row(dump: &str, text: &str) -> bool {
    parse_dump(dump).2.iter().any(|row| row == text)
}

fn assert_visible_after(name: &str, input: &str) {
    let bin = build_binary();
    let id = format!("growterm_title_bar_{name}_{}", std::process::id());
    let dump_path = std::env::temp_dir().join(format!("{id}.txt"));
    let _ = std::fs::remove_file(&dump_path);

    // 사용자의 설정 대신 투명 탭바만 켠 설정을 쓴다.
    let home = std::env::temp_dir().join(format!("{id}_home"));
    let config_dir = home.join(".config/growterm");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(config_dir.join("config.toml"), "transparent_tab_bar = true\n").unwrap();

    let mut child = spawn_command(&bin)
        .env("HOME", &home)
        .env("GROWTERM_GRID_DUMP", &dump_path)
        .env("GROWTERM_TEST_INPUT", input)
        .spawn()
        .expect("failed to launch growterm");

    let filled = wait_for_dump_matching(&dump_path, Duration::from_secs(10), &mut child, |d| {
        has_row(d, "FULL")
    });
    let _ = std::fs::remove_file(&dump_path);
    let cleared = wait_for_dump_matching(&dump_path, Duration::from_secs(10), &mut child, |d| {
        has_row(d, "DONE")
    });

    cleanup(&mut child, &dump_path);
    let _ = std::fs::remove_dir_all(&home);

    let filled = filled.expect("no dump after filling the screen");
    assert!(has_row(&filled, "200") && has_row(&filled, "FULL"), "screen was not filled:\n{filled}");
    let (content_y, covered_h) = parse_layout(&filled);
    assert!(covered_h > 0.0, "title bar should cover something");
    assert!(
        content_y < covered_h,
        "a full screen should slide under the title bar: {content_y} vs {covered_h}"
    );

    let cleared = cleared.expect("no dump after clearing the screen");
    assert!(has_row(&cleared, "DONE"), "command did not run:\n{cleared}");
    assert!(!has_row(&cleared, "200"), "screen was not cleared:\n{cleared}");
    let (content_y, covered_h) = parse_layout(&cleared);
    assert!(
        content_y >= covered_h,
        "first row starts at {content_y}, under the title bar ({covered_h}):\n{cleared}"
    );
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn prompt_is_visible_after_clear() {
    assert_visible_after("clear", &format!("{FILL}; clear; {THEN}"));
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn prompt_is_visible_after_ctrl_l() {
    // sleep 중에 미리 입력된 Ctrl+L을 셸이 다음 프롬프트에서 처리한다.
    assert_visible_after("ctrl_l", &format!("{FILL}\n\x0c{THEN}"));
}
