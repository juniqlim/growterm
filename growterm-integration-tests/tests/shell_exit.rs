use std::time::{Duration, Instant};

use growterm_integration_tests::{build_binary, cleanup, spawn_with_dump_and_input};

/// 하나뿐인 탭의 셸이 끝나면 창이 닫히고, 마지막 창이므로 앱도 끝난다.
#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn exit_in_the_only_tab_closes_the_app() {
    let bin = build_binary();
    let dump_path = std::env::temp_dir().join(format!("growterm_exit_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&dump_path);
    let mut child = spawn_with_dump_and_input(&bin, &dump_path, "exit\n");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut status = None;
    while status.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        status = child.try_wait().unwrap();
    }
    cleanup(&mut child, &dump_path);

    let status = status.expect("셸이 끝났는데 앱이 그대로 남아 있음");
    assert!(status.success(), "앱이 비정상 종료함: {status}");
}
