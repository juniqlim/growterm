//! 열려 있는 창 목록.
//!
//! 창은 각자 스레드에서 자기 상태만 들고 돌기 때문에 서로의 존재를 모른다.
//! 창 전환, 창→탭 병합처럼 "다른 창을 지목해야 하는" 기능은 전부 여기를 거친다.
//!
//! 핸들 타입을 제네릭으로 둬서 플랫폼 창 없이 순서 로직을 테스트한다.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::platform::MacWindow;

pub type WindowId = u64;

/// 프로세스 전역 창 목록. `launch_window`가 등록하고, 창의 이벤트 루프가
/// 끝날 때(정상 종료든 패닉이든) 해제한다.
pub fn windows() -> &'static WindowRegistry<Arc<MacWindow>> {
    static REGISTRY: OnceLock<WindowRegistry<Arc<MacWindow>>> = OnceLock::new();
    REGISTRY.get_or_init(WindowRegistry::new)
}

pub struct WindowRegistry<H> {
    /// 등록 순서를 유지한다 — 창 전환이 예측 가능한 순서로 돌아야 한다.
    entries: Mutex<Vec<(WindowId, H)>>,
    next_id: AtomicU64,
}

impl<H: Clone> WindowRegistry<H> {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn register(&self, handle: H) -> WindowId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.entries.lock().unwrap().push((id, handle));
        id
    }

    pub fn unregister(&self, id: WindowId) {
        self.entries.lock().unwrap().retain(|(i, _)| *i != id);
    }

    pub fn get(&self, id: WindowId) -> Option<H> {
        let entries = self.entries.lock().unwrap();
        entries.iter().find(|(i, _)| *i == id).map(|(_, h)| h.clone())
    }

    pub fn ids(&self) -> Vec<WindowId> {
        self.entries.lock().unwrap().iter().map(|(i, _)| *i).collect()
    }

    /// 등록 순서에서 `id` 바로 다음 창. 끝이면 처음으로 돌아온다.
    /// 옮겨갈 다른 창이 없으면(창이 하나뿐이거나 `id`가 없는 창) None.
    pub fn next_after(&self, id: WindowId) -> Option<WindowId> {
        self.neighbor(id, 1)
    }

    /// 등록 순서에서 `id` 바로 앞 창. 처음이면 끝으로 돌아간다.
    pub fn prev_before(&self, id: WindowId) -> Option<WindowId> {
        self.neighbor(id, -1)
    }

    fn neighbor(&self, id: WindowId, step: isize) -> Option<WindowId> {
        let entries = self.entries.lock().unwrap();
        if entries.len() < 2 {
            return None;
        }
        let pos = entries.iter().position(|(i, _)| *i == id)?;
        let len = entries.len() as isize;
        let next = (pos as isize + step).rem_euclid(len) as usize;
        Some(entries[next].0)
    }
}

impl<H: Clone> Default for WindowRegistry<H> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> WindowRegistry<&'static str> {
        WindowRegistry::new()
    }

    #[test]
    fn register_keeps_insertion_order() {
        let reg = registry();
        let a = reg.register("a");
        let b = reg.register("b");
        assert_eq!(reg.ids(), vec![a, b]);
    }

    #[test]
    fn register_returns_distinct_ids() {
        let reg = registry();
        assert_ne!(reg.register("a"), reg.register("a"));
    }

    #[test]
    fn get_returns_registered_handle() {
        let reg = registry();
        let a = reg.register("a");
        assert_eq!(reg.get(a), Some("a"));
    }

    #[test]
    fn get_unknown_id_returns_none() {
        let reg = registry();
        reg.register("a");
        assert_eq!(reg.get(999), None);
    }

    #[test]
    fn unregister_removes_window() {
        let reg = registry();
        let a = reg.register("a");
        let b = reg.register("b");
        reg.unregister(a);
        assert_eq!(reg.ids(), vec![b]);
        assert_eq!(reg.get(a), None);
    }

    #[test]
    fn next_after_cycles_to_first() {
        let reg = registry();
        let a = reg.register("a");
        let b = reg.register("b");
        let c = reg.register("c");
        assert_eq!(reg.next_after(a), Some(b));
        assert_eq!(reg.next_after(b), Some(c));
        assert_eq!(reg.next_after(c), Some(a));
    }

    #[test]
    fn prev_before_cycles_to_last() {
        let reg = registry();
        let a = reg.register("a");
        let b = reg.register("b");
        let c = reg.register("c");
        assert_eq!(reg.prev_before(c), Some(b));
        assert_eq!(reg.prev_before(b), Some(a));
        assert_eq!(reg.prev_before(a), Some(c));
    }

    #[test]
    fn unregistered_window_drops_out_of_the_cycle() {
        let reg = registry();
        let a = reg.register("a");
        let b = reg.register("b");
        let c = reg.register("c");
        reg.unregister(b);
        assert_eq!(reg.next_after(a), Some(c));
        assert_eq!(reg.next_after(c), Some(a));
    }

    #[test]
    fn single_window_has_nowhere_to_go() {
        let reg = registry();
        let a = reg.register("a");
        assert_eq!(reg.next_after(a), None);
        assert_eq!(reg.prev_before(a), None);
    }

    #[test]
    fn neighbor_of_unknown_id_is_none() {
        let reg = registry();
        reg.register("a");
        reg.register("b");
        assert_eq!(reg.next_after(999), None);
        assert_eq!(reg.prev_before(999), None);
    }
}
