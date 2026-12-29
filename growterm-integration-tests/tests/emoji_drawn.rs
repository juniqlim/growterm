//! 이모지가 빈칸이나 글자색이 아니라 제 색으로 화면에 그려지는지 확인한다.
#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use growterm_integration_tests::{build_binary, spawn_command};

/// 프레임에서 뚜렷한 빨강 픽셀 수. 파일은 "너비,높이,…\n" 뒤에 RGBA가 이어진다.
fn red_pixels(frame: &[u8]) -> usize {
    let Some(header) = frame.iter().position(|&b| b == b'\n') else {
        return 0;
    };
    frame[header + 1..]
        .chunks_exact(4)
        .filter(|p| p[0] > 180 && p[1] < 100 && p[2] < 100)
        .count()
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn tomato_is_red() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_emoji_{}", std::process::id()));
    let config = dir.join(".config/growterm");
    std::fs::create_dir_all(&config).unwrap();
    // 창을 물들이는 색도 빨강이라 끈다.
    std::fs::write(config.join("config.toml"), "unfocused_tint = 0.0\n").unwrap();
    let frame = dir.join("frame");

    // 명령에는 이모지를 직접 쓰지 않아, 출력된 것만 센다.
    let mut child = spawn_command(&bin)
        .env("HOME", &dir)
        .env("GROWTERM_GRID_DUMP", dir.join("grid"))
        .env("GROWTERM_FRAME_DUMP", &frame)
        .env("GROWTERM_TEST_INPUT", "printf '\\360\\237\\215\\205\\n'\n")
        .spawn()
        .expect("failed to launch growterm");

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut red = 0;
    while red < 100 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
        red = std::fs::read(&frame).map_or(0, |f| red_pixels(&f));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(red >= 100, "only {red} red pixels");
}
