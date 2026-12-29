//! 창 닫기 처리 없이 앱이 끝나도 다음 실행이 마지막 경로에서 시작하는지 확인한다.

use std::path::Path;
use std::time::{Duration, Instant};

use growterm_integration_tests::{build_binary, spawn_command};

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct App(std::process::Child);

impl App {
    fn start(bin: &str, dir: &Path, input: &str) -> Self {
        let child = spawn_command(bin)
            .env("GROWTERM_LAST_CWD_FILE", dir.join("last_cwd"))
            .env("GROWTERM_GRID_DUMP", dir.join("grid"))
            .env("GROWTERM_TEST_INPUT", input)
            .spawn()
            .expect("failed to launch growterm");
        Self(child)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn restarts_in_the_last_directory() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_last_cwd_{}", std::process::id()));
    let work = dir.join("work dir");
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();

    {
        let _app = App::start(&bin, &dir, &format!("cd '{}'\n", work.display()));
        wait_until("the directory is saved", || {
            std::fs::read_to_string(dir.join("last_cwd")).is_ok_and(|p| Path::new(&p) == work)
        });
    }

    {
        let _app = App::start(&bin, &dir, "pwd -P > \"$PWD/started_here\"\n");
        wait_until("the new shell starts there", || work.join("started_here").exists());
    }

    let _ = std::fs::remove_dir_all(&dir);
}
