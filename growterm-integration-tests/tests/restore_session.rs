//! 앱을 끝냈다가 다시 켜면 탭마다 폴더와 지난 화면이 돌아오는지 확인한다.

use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use growterm_integration_tests::{build_binary, cleanup, spawn_command};

fn wait_until(what: &str, done: impl FnMut() -> bool) {
    wait_up_to(Duration::from_secs(20), what, done);
}

fn wait_up_to(timeout: Duration, what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct App<'a> {
    child: Child,
    dir: &'a Path,
}

impl<'a> App<'a> {
    fn start(bin: &str, dir: &'a Path, input: &str) -> Self {
        let _ = std::fs::remove_file(dir.join("state"));
        std::fs::write(dir.join("events"), "").unwrap();
        let child = spawn_command(bin)
            .env("HOME", dir)
            .env("GROWTERM_SESSION_FILE", dir.join("session.toml"))
            // 셸 입력은 화면을 덤프할 때 보낸다.
            .env("GROWTERM_GRID_DUMP", dir.join("grid"))
            .env("GROWTERM_TEST_INPUT", input)
            .env("GROWTERM_TEST_EVENTS", dir.join("events"))
            .env("GROWTERM_TEST_STATE", dir.join("state"))
            .spawn()
            .expect("failed to launch growterm");
        Self { child, dir }
    }

    fn press(&self, key: &str) {
        std::fs::write(self.dir.join("events"), format!("{key}\n")).unwrap();
    }

    fn wait_for_state(&self, what: &str, ready: impl Fn(&str) -> bool) {
        wait_until(what, || std::fs::read_to_string(self.dir.join("state")).is_ok_and(|s| ready(&s)));
    }

    /// 창마다 탭이 하나일 때는 창의 개수이기도 하다.
    fn wait_for_shells(&self, count: usize) {
        wait_until(&format!("{count} shells"), || {
            let out = Command::new("pgrep").args(["-P", &self.child.id().to_string()]).output().unwrap();
            String::from_utf8_lossy(&out.stdout).lines().count() == count
        });
    }

    fn wait_for_exit(&mut self) {
        wait_until("the app ends", || self.child.try_wait().unwrap().is_some());
    }

    /// Cmd+Q가 하는 일.
    #[cfg(target_os = "macos")]
    fn quit(&mut self) {
        let script = format!(
            "ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationWithProcessIdentifier({}).terminate",
            self.child.id()
        );
        let status = Command::new("osascript").args(["-l", "JavaScript", "-e", &script]).status().unwrap();
        assert!(status.success());
        self.wait_for_exit();
    }
}

impl Drop for App<'_> {
    fn drop(&mut self) {
        cleanup(&mut self.child, &self.dir.join("grid"));
    }
}

fn tab_count(state: &str) -> usize {
    state.lines().find_map(|l| l.strip_prefix("tabs:")).map_or(0, |tabs| tabs.split(',').count())
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn quitting_and_starting_again_brings_back_every_tab() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_session_{}", std::process::id()));
    let work = dir.join("work dir");
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();

    {
        let mut app = App::start(&bin, &dir, &format!("cd '{}'; echo first-$((40+2))\n", work.display()));
        app.wait_for_state("the first tab's output", |s| s.contains("first-42"));
        app.press("key 17 cmd");
        app.wait_for_state("a second tab", |s| tab_count(s) == 2 && !s.contains("first-42"));
        app.quit();
    }

    {
        let mut app = App::start(&bin, &dir, "pwd -P > started_here\n");
        app.wait_for_state("both tabs", |s| tab_count(s) == 2);
        wait_until("the shell starts in its folder", || work.join("started_here").exists());
        app.press("key 18 cmd");
        app.wait_for_state("the first tab's past output", |s| s.contains("first-42"));
        app.quit();
    }

    // 되살린 기록은 한 번 더 껐다 켜도 남는다.
    {
        let app = App::start(&bin, &dir, "");
        app.wait_for_state("the output again", |s| tab_count(s) == 2 && s.contains("first-42"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn windows_come_back_as_windows_except_the_closed_one() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_session_windows_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    {
        // 입력은 새 창에도 들어가므로 먼저 받은 창만 출력하게 한다.
        let mut app = App::start(&bin, &dir, "mkdir ~/taken 2>/dev/null && echo first-$((40+2))\n");
        app.wait_for_state("the first window's output", |s| s.contains("first-42"));
        app.press("key 45 cmd");
        app.wait_for_shells(2);
        app.quit();
    }

    {
        let mut app = App::start(&bin, &dir, "");
        app.wait_for_shells(2);
        app.wait_for_state("one tab in the first window", |s| tab_count(s) == 1 && s.contains("first-42"));
        app.press("close");
        app.wait_for_shells(1);
        app.quit();
    }

    {
        let app = App::start(&bin, &dir, "");
        app.wait_for_state("the window left open", |s| tab_count(s) == 1);
        std::thread::sleep(Duration::from_secs(1));
        app.wait_for_shells(1);
        app.wait_for_state("no output of the closed window", |s| !s.contains("first-42"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// 닫은 탭의 내용은 없어지지만, 다음 실행은 그 폴더에서 시작한다.
#[test]
#[cfg(target_os = "macos")]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_tab_closed_with_the_shortcut_keeps_only_its_folder() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_session_cmd_w_{}", std::process::id()));
    let work = dir.join("work dir");
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();

    {
        let input = format!("cd '{}'; echo first-$((40+2))\n", work.display());
        let mut app = App::start(&bin, &dir, &input);
        app.wait_for_state("the output", |s| s.contains("first-42"));
        app.press("key 13 cmd");
        app.wait_for_exit();
    }
    let saved = std::fs::read_to_string(dir.join("session.toml")).unwrap();
    assert!(!saved.contains("first-42"), "{saved}");

    {
        let _app = App::start(&bin, &dir, "pwd -P > started_here\n");
        wait_until("the new shell starts there", || work.join("started_here").exists());
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_tab_whose_shell_ended_leaves_no_output() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_session_exit_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let mut app = App::start(&bin, &dir, "echo first-$((40+2)); sleep 1; exit\n");
    app.wait_for_state("the output", |s| s.contains("first-42"));
    app.wait_for_exit();
    let saved = std::fs::read_to_string(dir.join("session.toml")).unwrap();
    assert!(!saved.contains("first-42"), "{saved}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn a_killed_app_still_restarts_in_the_last_directory() {
    let bin = build_binary();
    let dir = std::env::temp_dir().join(format!("growterm_session_killed_{}", std::process::id()));
    let work = dir.join("work dir");
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();

    {
        let _app = App::start(&bin, &dir, &format!("cd '{}'\n", work.display()));
        // 쓰는 동안에는 60초마다 저장한다.
        wait_up_to(Duration::from_secs(80), "the directory is saved", || {
            std::fs::read_to_string(dir.join("session.toml"))
                .is_ok_and(|s| s.contains(&format!("cwd = \"{}\"", work.display())))
        });
    }

    {
        let _app = App::start(&bin, &dir, "pwd -P > started_here\n");
        wait_until("the new shell starts there", || work.join("started_here").exists());
    }

    let _ = std::fs::remove_dir_all(&dir);
}
