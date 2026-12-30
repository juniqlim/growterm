//! 앱을 다시 켤 때 되살릴 탭들: 폴더와 지난 화면 기록.
//!
//! 창마다 자기 탭을 여기에 알리고, 저장은 한곳에서 파일 하나로 한다.
//! Cmd+Q는 창을 닫지 않고 프로세스를 끝내므로 `atexit`에서 마지막으로 저장하고,
//! 비정상 종료에 대비해 쓰는 동안에도 저장해 둔다.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::history;
use crate::lock::LockRecover;
use crate::tab::{TabManager, TerminalState};
use crate::window_registry::WindowId;

/// 탭과 폴더가 바뀌었는지 보는 간격. 바뀌었으면 바로 저장한다.
const CHECK_INTERVAL: Duration = Duration::from_secs(2);
/// 화면 기록만 바뀌었을 때 저장하는 간격. 기록은 수 MB가 될 수 있어 드물게 쓴다.
const HISTORY_INTERVAL: Duration = Duration::from_secs(60);

pub fn session() -> &'static Session {
    static SESSION: OnceLock<Session> = OnceLock::new();
    SESSION.get_or_init(|| {
        // 통합 테스트가 사용자의 실제 기록을 읽거나 덮어쓰지 않게 한다.
        let file = std::env::var_os("GROWTERM_SESSION_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::config::config_dir().join("session.toml"));
        Session::new(file)
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedSession {
    /// 마지막으로 쓰던 창
    pub active: usize,
    pub windows: Vec<SavedWindow>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedWindow {
    pub active: usize,
    pub tabs: Vec<SavedTab>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    pub cwd: Option<PathBuf>,
    #[serde(default)]
    pub history: String,
}

#[derive(Clone)]
struct LiveTab {
    terminal: Arc<Mutex<TerminalState>>,
    shell: Option<u32>,
    /// 셸이 끝난 뒤에도 남도록 마지막으로 본 폴더를 들고 있는다.
    cwd: Option<PathBuf>,
}

impl LiveTab {
    fn refresh_cwd(&mut self) {
        if let Some(cwd) = self.shell.and_then(growterm_pty::child_cwd) {
            self.cwd = Some(cwd);
        }
    }
}

struct LiveWindow {
    tabs: Vec<LiveTab>,
    active: usize,
}

#[derive(Default)]
struct Live {
    windows: BTreeMap<WindowId, LiveWindow>,
    /// 마지막으로 쓴 창. macOS에는 포커스 이벤트가 없어 입력을 받은 창으로 본다.
    current: Option<WindowId>,
}

#[derive(Default)]
struct LastSave {
    layout: u64,
    content: u64,
    at: Option<Instant>,
}

pub struct Session {
    /// 빈 경로면 저장하지 않는다.
    file: PathBuf,
    keep_history: AtomicBool,
    live: Mutex<Live>,
    last_save: Mutex<LastSave>,
}

impl Session {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            keep_history: AtomicBool::new(true),
            live: Mutex::default(),
            last_save: Mutex::default(),
        }
    }

    pub fn set_keep_history(&self, keep: bool) {
        self.keep_history.store(keep, Ordering::Relaxed);
    }

    /// 지난번에 저장한 창들. 더는 없는 폴더는 비운다.
    pub fn load(&self) -> SavedSession {
        let mut saved: SavedSession = std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        for tab in saved.windows.iter_mut().flat_map(|window| &mut window.tabs) {
            tab.cwd.take_if(|cwd| !cwd.is_dir());
            if !self.keep_history.load(Ordering::Relaxed) {
                tab.history.clear();
            }
        }
        saved
    }

    /// 쓰는 동안과 앱이 끝날 때 저장하게 한다.
    pub fn start_saving(&'static self) {
        extern "C" fn save_at_exit() {
            session().save();
        }
        unsafe { libc::atexit(save_at_exit) };
        std::thread::spawn(move || loop {
            std::thread::sleep(CHECK_INTERVAL);
            self.save_if_due(Instant::now());
        });
    }

    /// 이 창이 방금 쓰였다.
    pub fn touch(&self, id: WindowId) {
        self.live.lock_recover().current = Some(id);
    }

    /// 이 창이 지금 가진 탭들을 알린다.
    pub fn update(&self, id: WindowId, tabs: &TabManager) {
        let tabs_now = tabs
            .tabs()
            .iter()
            .map(|tab| LiveTab {
                terminal: Arc::clone(&tab.terminal),
                shell: tab.pty_writer.child_pid(),
                cwd: None,
            })
            .collect();
        self.set_tabs(id, tabs_now, tabs.active_index());
    }

    fn set_tabs(&self, id: WindowId, mut tabs: Vec<LiveTab>, active: usize) {
        let mut live = self.live.lock_recover();
        if let Some(before) = live.windows.get(&id) {
            for tab in tabs.iter_mut().filter(|tab| tab.cwd.is_none()) {
                let same = before.tabs.iter().find(|old| Arc::ptr_eq(&old.terminal, &tab.terminal));
                tab.cwd = same.and_then(|old| old.cwd.clone());
            }
        }
        live.windows.insert(id, LiveWindow { tabs, active });
    }

    /// 창의 마지막 탭을 닫는다. 내용은 버리고, 다음 실행이 시작할 폴더만 남긴다.
    /// 셸이 살아 있을 때 불러야 지금 폴더를 읽는다.
    pub fn last_tab_closed(&self, id: WindowId) {
        let mut live = self.live.lock_recover();
        let Some(window) = live.windows.get_mut(&id) else { return };
        let mut closed = window.tabs.swap_remove(window.active);
        closed.refresh_cwd();
        let folder_only = LiveTab {
            terminal: Arc::new(Mutex::new(TerminalState::new(1, 1))),
            shell: None,
            cwd: closed.cwd,
        };
        *window = LiveWindow { tabs: vec![folder_only], active: 0 };
    }

    /// 창이 닫혔다. 마지막 창은 앱을 끝낸 것이므로 다음에 되살리도록 남긴다.
    pub fn window_closed(&self, id: WindowId) {
        let mut live = self.live.lock_recover();
        if live.windows.len() > 1 {
            live.windows.remove(&id);
        }
    }

    pub fn save(&self) {
        let mut last = self.last_save.lock_recover();
        self.save_as(&mut last, Instant::now());
    }

    fn save_if_due(&self, now: Instant) {
        let mut last = self.last_save.lock_recover();
        let history_due = last.at.is_none_or(|at| now.duration_since(at) >= HISTORY_INTERVAL);
        if history_due || self.layout() != last.layout {
            self.save_as(&mut last, now);
        }
    }

    fn save_as(&self, last: &mut LastSave, now: Instant) {
        if self.file.as_os_str().is_empty() {
            return;
        }
        last.layout = self.layout();
        last.at = Some(now);
        let saved = self.snapshot();
        if saved.windows.is_empty() {
            return;
        }
        let result = toml::to_string(&saved).map_err(io::Error::other).and_then(|text| {
            let content = hash(&text);
            if content != last.content {
                write_private(&self.file, &text)?;
                last.content = content;
            }
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("growterm: cannot save the session: {e}");
        }
    }

    /// 화면 기록을 뺀 나머지. 폴더도 이때 새로 읽는다.
    fn layout(&self) -> u64 {
        let mut live = self.live.lock_recover();
        let mut parts = Vec::new();
        for tab in live.windows.values_mut().flat_map(|window| &mut window.tabs) {
            tab.refresh_cwd();
            parts.push((Arc::as_ptr(&tab.terminal) as usize, tab.cwd.clone()));
        }
        hash(&(parts, self.keep_history.load(Ordering::Relaxed)))
    }

    fn snapshot(&self) -> SavedSession {
        // 기록을 글로 바꾸는 동안 창들이 기다리지 않게 목록만 베껴 나온다.
        let (active, windows) = {
            let live = self.live.lock_recover();
            let active = live.windows.keys().position(|id| live.current == Some(*id)).unwrap_or(0);
            let windows: Vec<_> = live.windows.values().map(|w| (w.active, w.tabs.clone())).collect();
            (active, windows)
        };
        let keep_history = self.keep_history.load(Ordering::Relaxed);
        let save = |tab: LiveTab| SavedTab {
            history: if keep_history {
                history::to_ansi(&tab.terminal.lock_recover().grid)
            } else {
                String::new()
            },
            cwd: tab.cwd,
        };
        let windows = windows
            .into_iter()
            .map(|(active, tabs)| SavedWindow { active, tabs: tabs.into_iter().map(save).collect() })
            .collect();
        SavedSession { active, windows }
    }
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// 화면에는 비밀이 찍힐 수 있으므로 본인만 읽게 한다.
/// 쓰는 도중 앱이 끝나도 반쪽 파일이 남지 않도록 옆에 쓰고 바꿔치기한다.
fn write_private(file: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension(format!("tmp{}", std::process::id()));
    std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?
        .write_all(text.as_bytes())?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use growterm_grid::Grid;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::AtomicU32;

    /// 테스트마다 고유한 임시 폴더. 끝나면 지운다.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("growterm-session-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn sub(&self, name: &str) -> PathBuf {
            let dir = self.0.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn session(&self) -> Session {
            Session::new(self.0.join("config/session.toml"))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tab(text: &str, cwd: Option<&Path>) -> LiveTab {
        let mut state = TerminalState::new(20, 5);
        history::replay(&mut state.grid, text);
        LiveTab { terminal: Arc::new(Mutex::new(state)), shell: None, cwd: cwd.map(Path::to_path_buf) }
    }

    /// 창마다 탭들의 기록.
    fn histories(saved: &SavedSession) -> Vec<Vec<&str>> {
        saved
            .windows
            .iter()
            .map(|window| window.tabs.iter().map(|tab| tab.history.trim_end()).collect())
            .collect()
    }

    #[test]
    fn nothing_saved_loads_no_windows() {
        assert_eq!(Dir::new().session().load(), SavedSession::default());
    }

    #[test]
    fn tabs_survive_a_restart() {
        let dir = Dir::new();
        let work = dir.sub("한글 폴더");
        let session = dir.session();
        session.touch(1);
        session.set_tabs(1, vec![tab("one", Some(&work)), tab("\x1b[31m둘\"'\\", None)], 1);
        session.save();

        let saved = dir.session().load();
        let window = &saved.windows[0];
        assert_eq!(window.active, 1);
        assert_eq!(window.tabs[0], SavedTab { cwd: Some(work), history: "one\r\n".into() });
        assert_eq!(window.tabs[1].history, "\x1b[0;38;5;1m둘\"'\\\x1b[0m\r\n");
    }

    #[test]
    fn a_deleted_folder_is_forgotten_but_its_tab_is_not() {
        let dir = Dir::new();
        let work = dir.sub("gone");
        let session = dir.session();
        session.set_tabs(1, vec![tab("kept", Some(&work))], 0);
        session.save();
        std::fs::remove_dir(&work).unwrap();
        assert_eq!(session.load().windows[0].tabs, [SavedTab { cwd: None, history: "kept\r\n".into() }]);
    }

    #[test]
    fn every_window_is_saved_with_the_one_in_use() {
        let dir = Dir::new();
        let session = dir.session();
        session.set_tabs(1, vec![tab("a", None), tab("b", None)], 0);
        session.set_tabs(2, vec![tab("c", None), tab("d", None)], 1);
        session.touch(2);
        session.save();
        let saved = session.load();
        assert_eq!(histories(&saved), [["a", "b"], ["c", "d"]]);
        assert_eq!(saved.active, 1);
        assert_eq!([saved.windows[0].active, saved.windows[1].active], [0, 1]);
    }

    #[test]
    fn closing_a_window_drops_its_tabs_unless_it_is_the_last() {
        let dir = Dir::new();
        let session = dir.session();
        session.set_tabs(1, vec![tab("a", None)], 0);
        session.set_tabs(2, vec![tab("b", None)], 0);
        session.window_closed(1);
        session.window_closed(2);
        session.save();
        assert_eq!(histories(&session.load()), [["b"]]);
    }

    #[test]
    fn closing_the_last_tab_leaves_only_its_folder() {
        let dir = Dir::new();
        let session = dir.session();
        let closed = tab("secret", Some(&dir.0));
        session.set_tabs(1, vec![closed.clone(), tab("ended together", None)], 0);
        session.last_tab_closed(1);
        // 셸이 끝나며 남긴 출력이 늦게 와도 저장하지 않는다.
        history::replay(&mut closed.terminal.lock_recover().grid, "late");
        session.window_closed(1);
        session.save();
        let only_folder = SavedTab { cwd: Some(dir.0.clone()), history: String::new() };
        assert_eq!(session.load().windows[0].tabs, [only_folder]);
    }

    #[test]
    fn a_known_folder_is_kept_after_the_shell_ends() {
        let dir = Dir::new();
        let session = dir.session();
        let mut live = tab("a", Some(&dir.0));
        session.set_tabs(1, vec![live.clone()], 0);
        live.cwd = None;
        session.set_tabs(1, vec![live], 0);
        session.save();
        assert_eq!(session.load().windows[0].tabs[0].cwd.as_deref(), Some(dir.0.as_path()));
    }

    #[test]
    fn history_can_be_turned_off() {
        let dir = Dir::new();
        let session = dir.session();
        session.set_tabs(1, vec![tab("secret", Some(&dir.0))], 0);
        session.save();
        session.set_keep_history(false);
        assert_eq!(histories(&session.load()), [[""]]);

        // 이미 저장한 기록도 다음 확인 때 지운다.
        session.save_if_due(Instant::now());
        assert!(!std::fs::read_to_string(&session.file).unwrap().contains("secret"));
        assert_eq!(session.load().windows[0].tabs[0].cwd.as_deref(), Some(dir.0.as_path()));
    }

    #[test]
    fn a_new_tab_is_saved_at_once_but_new_output_waits() {
        let dir = Dir::new();
        let session = dir.session();
        let start = Instant::now();
        let first = tab("a", None);
        session.set_tabs(1, vec![first.clone()], 0);
        session.save_if_due(start);

        history::replay(&mut first.terminal.lock_recover().grid, "b");
        session.save_if_due(start + CHECK_INTERVAL);
        assert_eq!(histories(&session.load()), [["a"]]);
        session.save_if_due(start + HISTORY_INTERVAL);
        assert_eq!(histories(&session.load()), [["ab"]]);

        session.set_tabs(1, vec![first, tab("c", None)], 0);
        session.save_if_due(start + HISTORY_INTERVAL + CHECK_INTERVAL);
        assert_eq!(histories(&session.load()), [["ab", "c"]]);
    }

    #[test]
    fn only_the_owner_can_read_the_file() {
        let dir = Dir::new();
        let session = dir.session();
        session.set_tabs(1, vec![tab("a", None)], 0);
        session.save();
        let mode = std::fs::metadata(&session.file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    /// `cargo test --release -p growterm-app --lib full_history -- --ignored --nocapture`
    #[test]
    #[ignore = "measures time"]
    fn full_history_timing() {
        let dir = Dir::new();
        let session = dir.session();
        let line = "\x1b[32mlorem ipsum\x1b[0m dolor sit amet, 한글 consectetur adipiscing elit, sed do eiusmod\r\n";
        let make = || {
            let live = tab("", None);
            let mut grid = Grid::new(120, 40);
            history::replay(&mut grid, &line.repeat(11_000));
            live.terminal.lock_recover().grid = grid;
            live
        };
        session.set_tabs(1, (0..5).map(|_| make()).collect(), 0);
        let start = Instant::now();
        session.save();
        eprintln!("save {:?}, {} bytes", start.elapsed(), std::fs::metadata(&session.file).unwrap().len());
        let start = Instant::now();
        let saved = session.load();
        eprintln!("load {:?}", start.elapsed());
        let start = Instant::now();
        for tab in &saved.windows[0].tabs {
            history::replay(&mut Grid::new(120, 40), &tab.history);
        }
        eprintln!("replay {:?}", start.elapsed());
    }
}
