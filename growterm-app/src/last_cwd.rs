//! 마지막으로 쓰던 경로. 앱을 다시 켤 때 그 폴더에서 시작하기 위해 파일에 남긴다.
//!
//! macOS에는 포커스 이벤트가 없으므로 마지막으로 입력을 받은 창을 "쓰던 창"으로 본다.

use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::lock::LockRecover;
use crate::window_registry::WindowId;

pub fn last_cwd() -> &'static LastCwd {
    static LAST: OnceLock<LastCwd> = OnceLock::new();
    LAST.get_or_init(|| {
        // 통합 테스트가 사용자의 실제 기록을 읽거나 덮어쓰지 않게 한다.
        let file = std::env::var_os("GROWTERM_LAST_CWD_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::config::config_dir().join("last_cwd"));
        LastCwd::new(file)
    })
}

pub struct LastCwd {
    file: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    active: Option<WindowId>,
    /// 창마다 두면 다른 창이 덮어쓴 것을 모르므로 창들이 함께 쓴다.
    saved: Option<PathBuf>,
}

impl LastCwd {
    pub fn new(file: PathBuf) -> Self {
        Self { file, state: Mutex::default() }
    }

    /// 저장된 경로. 없거나 더는 폴더가 아니면 None.
    pub fn load(&self) -> Option<PathBuf> {
        let bytes = std::fs::read(&self.file).ok()?;
        let path = PathBuf::from(OsStr::from_bytes(&bytes));
        path.is_dir().then_some(path)
    }

    /// 이 창이 방금 쓰였다.
    pub fn touch(&self, id: WindowId) {
        self.state.lock_recover().active = Some(id);
    }

    pub fn is_active(&self, id: WindowId) -> bool {
        self.state.lock_recover().active == Some(id)
    }

    /// 마지막으로 쓰인 창의 경로만, 바뀌었을 때만 저장한다.
    pub fn record(&self, id: WindowId, cwd: &Path) {
        let mut state = self.state.lock_recover();
        if state.active != Some(id) || state.saved.as_deref() == Some(cwd) {
            return;
        }
        match self.write(cwd) {
            Ok(()) => state.saved = Some(cwd.to_path_buf()),
            Err(e) => eprintln!("growterm: cannot save the last directory: {e}"),
        }
    }

    /// 쓰는 도중 앱이 끝나도 반쪽 경로가 남지 않도록 옆에 쓰고 바꿔치기한다.
    fn write(&self, cwd: &Path) -> io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, cwd.as_os_str().as_bytes())?;
        std::fs::rename(&tmp, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// 테스트마다 고유한 임시 폴더. 끝나면 지운다.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("growterm-last-cwd-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn sub(&self, name: &str) -> PathBuf {
            let dir = self.0.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn store(&self) -> LastCwd {
            LastCwd::new(self.0.join("config/last_cwd"))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_saved_loads_none() {
        assert_eq!(Dir::new().store().load(), None);
    }

    #[test]
    fn saved_path_survives_a_restart() {
        let dir = Dir::new();
        let work = dir.sub("한글 폴더");
        let store = dir.store();
        store.touch(1);
        store.record(1, &work);
        assert_eq!(dir.store().load(), Some(work));
    }

    #[test]
    fn deleted_folder_loads_none() {
        let dir = Dir::new();
        let work = dir.sub("gone");
        let store = dir.store();
        store.touch(1);
        store.record(1, &work);
        std::fs::remove_dir(&work).unwrap();
        assert_eq!(store.load(), None);
    }

    #[test]
    fn window_not_in_use_does_not_overwrite() {
        let dir = Dir::new();
        let (a, b) = (dir.sub("a"), dir.sub("b"));
        let store = dir.store();
        store.touch(1);
        store.record(1, &a);
        store.record(2, &b);
        assert!(store.is_active(1) && !store.is_active(2));
        assert_eq!(store.load(), Some(a));
    }

    #[test]
    fn returning_to_a_window_saves_its_unchanged_path_again() {
        let dir = Dir::new();
        let (a, b) = (dir.sub("a"), dir.sub("b"));
        let store = dir.store();
        for (id, cwd) in [(1, &a), (2, &b), (1, &a)] {
            store.touch(id);
            store.record(id, cwd);
        }
        assert_eq!(store.load(), Some(a));
    }

    #[test]
    fn unchanged_path_is_not_written_again() {
        let dir = Dir::new();
        let work = dir.sub("a");
        let store = dir.store();
        store.touch(1);
        store.record(1, &work);
        std::fs::remove_file(&store.file).unwrap();
        store.record(1, &work);
        assert!(!store.file.exists());
    }
}
