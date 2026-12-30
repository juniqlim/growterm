//! 기울임 글자가 화면에 실제로 기울어져 그려지는지 확인한다.
#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use growterm_integration_tests::{build_binary, spawn_command};

/// `channel` 색이 뚜렷한 픽셀들의 가로 폭. 파일은 "너비,높이,…\n" 뒤에 RGBA가 이어진다.
fn colour_span(frame: &[u8], channel: usize) -> Option<usize> {
    let header = frame.iter().position(|&b| b == b'\n')?;
    let width: usize = std::str::from_utf8(&frame[..header]).ok()?.split(',').next()?.parse().ok()?;
    let columns = frame[header + 1..]
        .chunks_exact(4)
        .enumerate()
        .filter(|(_, p)| (0..3).all(|i| if i == channel { p[i] > 150 } else { p[i] < 80 }))
        .map(|(i, _)| i % width);
    let (min, max) = columns.fold((usize::MAX, 0), |(lo, hi), x| (lo.min(x), hi.max(x)));
    (min <= max).then(|| max - min + 1)
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn italic_bar_leans_wider_than_an_upright_one() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_italic_{}", std::process::id()));
    let config = dir.join(".config/growterm");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("config.toml"), "unfocused_tint = 0.0\n").unwrap();
    let frame = dir.join("frame");

    // 똑바른 막대는 빨강, 기울인 막대는 초록이다.
    let mut child = spawn_command(&bin)
        .env("HOME", &dir)
        .env("GROWTERM_GRID_DUMP", dir.join("grid"))
        .env("GROWTERM_FRAME_DUMP", &frame)
        .env(
            "GROWTERM_TEST_INPUT",
            "printf '\\033[38;2;255;0;0m|\\033[0m  \\033[3;38;2;0;255;0m|\\033[0m\\n'\n",
        )
        .spawn()
        .expect("failed to launch growterm");

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut spans = None;
    while spans.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
        spans = std::fs::read(&frame)
            .ok()
            .and_then(|f| Some((colour_span(&f, 0)?, colour_span(&f, 1)?)));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);

    let (upright, italic) = spans.expect("the bars were never drawn");
    assert!(italic > upright + 1, "italic spans {italic}px, upright {upright}px");
}
