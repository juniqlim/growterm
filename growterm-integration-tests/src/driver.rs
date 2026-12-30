//! 앱을 띄워 가짜 마우스와 키 이벤트로 움직이고 상태를 읽는다.
//! 실제 마우스 커서는 움직이지 않는다.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

use crate::{build_binary, cleanup, spawn_command};

const TIMEOUT: Duration = Duration::from_secs(10);

/// 앱이 이벤트 하나를 처리한 뒤의 창.
#[derive(Debug, Clone, Default)]
pub struct State {
    fields: HashMap<String, String>,
    pub screen: Vec<String>,
}

impl State {
    fn parse(text: &str) -> Option<State> {
        let (head, screen) = text.split_once("screen:\n")?;
        let fields = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Some(State { fields, screen: screen.lines().map(str::to_string).collect() })
    }

    pub fn text(&self, name: &str) -> &str {
        self.fields.get(name).unwrap_or_else(|| panic!("no {name} in the state"))
    }

    pub fn numbers(&self, name: &str) -> Vec<f64> {
        self.text(name).split(',').map(|n| n.parse().unwrap()).collect()
    }

    pub fn tabs(&self) -> Vec<String> {
        self.text("tabs").split(',').map(str::to_string).collect()
    }

    pub fn row_of(&self, line: &str) -> Option<usize> {
        self.screen.iter().position(|row| row == line)
    }

    /// 칸 한가운데의 픽셀 위치.
    pub fn cell_at(&self, row: usize, col: usize) -> (f64, f64) {
        let cell = self.numbers("cell");
        let top = self.numbers("content_y")[0];
        ((col as f64 + 0.5) * cell[0], top + (row as f64 + 0.5) * cell[1])
    }

    /// `index`번 탭의 폭을 0~1로 볼 때 `along` 자리의 픽셀 위치.
    pub fn tab_at(&self, index: usize, along: f64) -> (f64, f64) {
        let width = self.numbers("window_width")[0] / self.tabs().len() as f64;
        let bar = self.numbers("tab_bar");
        ((index as f64 + along) * width, bar[0] + bar[1] / 2.0)
    }
}

pub struct Driver {
    child: Child,
    dir: PathBuf,
}

impl Driver {
    /// 새 설정으로 앱을 띄워 `input`을 셸에 입력한다.
    pub fn launch(name: &str, input: &str) -> Driver {
        let bin = build_binary();
        let dir = std::env::temp_dir().join(format!("growterm_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".config/growterm")).unwrap();
        std::fs::write(dir.join("events"), "").unwrap();
        let child = spawn_command(&bin)
            .env("HOME", &dir)
            .env("GROWTERM_GRID_DUMP", dir.join("grid"))
            .env("GROWTERM_TEST_INPUT", input)
            .env("GROWTERM_TEST_EVENTS", dir.join("events"))
            .env("GROWTERM_TEST_STATE", dir.join("state"))
            .spawn()
            .expect("failed to launch growterm");
        Driver { child, dir }
    }

    /// 이벤트를 한 줄씩 차례로 보낸다. 처리가 끝나기를 기다리지는 않는다.
    pub fn send(&self, events: &[String]) {
        let mut file = std::fs::OpenOptions::new().append(true).open(self.dir.join("events")).unwrap();
        file.write_all((events.join("\n") + "\n").as_bytes()).unwrap();
    }

    pub fn state(&self) -> Option<State> {
        State::parse(&std::fs::read_to_string(self.dir.join("state")).ok()?)
    }

    /// 상태가 `ready`를 만족할 때까지 기다린다.
    pub fn wait(&mut self, what: &str, ready: impl Fn(&State) -> bool) -> State {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let state = self.state();
            if let Some(state) = state.as_ref().filter(|s| ready(s)) {
                return state.clone();
            }
            if let Some(status) = self.child.try_wait().unwrap() {
                panic!("the app ended ({status}) while waiting for {what}");
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}: {state:#?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        cleanup(&mut self.child, &self.dir.join("grid"));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn down((x, y): (f64, f64), held: &str) -> String {
    format!("down {x} {y} {held}")
}

pub fn drag((x, y): (f64, f64)) -> String {
    format!("drag {x} {y}")
}

pub fn up((x, y): (f64, f64)) -> String {
    format!("up {x} {y}")
}
