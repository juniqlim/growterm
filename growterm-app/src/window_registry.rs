//! 열려 있는 창 목록.
//!
//! 창은 각자 스레드에서 자기 상태만 들고 돌기 때문에 서로의 존재를 모른다.
//! 창 전환, 창→탭 병합처럼 "다른 창을 지목해야 하는" 기능은 전부 여기를 거친다.
//!
//! 핸들 타입을 제네릭으로 둬서 플랫폼 창 없이 순서 로직을 테스트한다.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::platform::MacWindow;
use crate::tab::Tab;

pub type WindowId = u64;

/// 프로세스 전역 창 목록. `launch_window`가 등록하고, 창의 이벤트 루프가
/// 끝날 때(정상 종료든 패닉이든) 해제한다.
pub fn windows() -> &'static WindowRegistry<Arc<MacWindow>, Tab> {
    static REGISTRY: OnceLock<WindowRegistry<Arc<MacWindow>, Tab>> = OnceLock::new();
    REGISTRY.get_or_init(WindowRegistry::new)
}

struct Entry<H, T> {
    id: WindowId,
    handle: H,
    /// 다른 창이 넘겼지만 아직 꺼내지 않은 것
    received: Vec<(WindowId, Vec<T>)>,
}

/// `T`는 창끼리 주고받는 것(탭)이다.
pub struct WindowRegistry<H, T = ()> {
    /// 등록 순서를 유지한다 — 창 전환이 예측 가능한 순서로 돌아야 한다.
    entries: Mutex<Vec<Entry<H, T>>>,
    next_id: AtomicU64,
}

impl<H: Clone, T> WindowRegistry<H, T> {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn register(&self, handle: H) -> WindowId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.entries.lock().unwrap().push(Entry { id, handle, received: Vec::new() });
        id
    }

    pub fn unregister(&self, id: WindowId) {
        self.entries.lock().unwrap().retain(|e| e.id != id);
    }

    pub fn get(&self, id: WindowId) -> Option<H> {
        let entries = self.entries.lock().unwrap();
        entries.iter().find(|e| e.id == id).map(|e| e.handle.clone())
    }

    pub fn ids(&self) -> Vec<WindowId> {
        self.entries.lock().unwrap().iter().map(|e| e.id).collect()
    }

    /// `from` 창이 가진 것을 `to` 창에 모두 넘기고 목록에서 빠진다.
    /// `to`가 이미 사라졌으면 그대로 돌려준다. 확인과 전달을 한 번에 해서,
    /// 사라지는 창에 넘기거나 두 창이 서로에게 넘겨 잃어버리는 일이 없다.
    pub fn hand_over(&self, from: WindowId, to: WindowId, items: Vec<T>) -> Result<(), Vec<T>> {
        let mut entries = self.entries.lock().unwrap();
        // 받은 것을 아직 꺼내지 않은 창은 빠질 수 없다.
        let can_leave = entries.iter().any(|e| e.id == from && e.received.is_empty());
        match entries.iter_mut().find(|e| e.id == to) {
            Some(receiver) if can_leave && from != to => {
                receiver.received.push((from, items));
                entries.retain(|e| e.id != from);
                Ok(())
            }
            _ => Err(items),
        }
    }

    /// 다른 창들이 `id` 창에 넘긴 것을 도착한 순서로 꺼낸다.
    pub fn take_received(&self, id: WindowId) -> Vec<(WindowId, Vec<T>)> {
        let mut entries = self.entries.lock().unwrap();
        entries
            .iter_mut()
            .find(|e| e.id == id)
            .map(|e| std::mem::take(&mut e.received))
            .unwrap_or_default()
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
        let pos = entries.iter().position(|e| e.id == id)?;
        let len = entries.len() as isize;
        let next = (pos as isize + step).rem_euclid(len) as usize;
        Some(entries[next].id)
    }
}

impl<H: Clone, T> Default for WindowRegistry<H, T> {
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
    fn handing_over_moves_the_items_and_forgets_the_giver() {
        let reg: WindowRegistry<&str, u8> = WindowRegistry::new();
        let (a, b, c) = (reg.register("a"), reg.register("b"), reg.register("c"));
        assert_eq!(reg.hand_over(c, a, vec![3]), Ok(()));
        assert_eq!(reg.hand_over(b, a, vec![1, 2]), Ok(()));
        assert_eq!(reg.ids(), vec![a]);
        assert_eq!(reg.take_received(a), vec![(c, vec![3]), (b, vec![1, 2])]);
        assert_eq!(reg.take_received(a), vec![]);
    }

    #[test]
    fn items_come_back_when_the_receiver_is_gone() {
        let reg: WindowRegistry<&str, u8> = WindowRegistry::new();
        let (a, b) = (reg.register("a"), reg.register("b"));
        reg.unregister(a);
        assert_eq!(reg.hand_over(b, a, vec![1]), Err(vec![1]));
        assert_eq!(reg.ids(), vec![b]);
    }

    #[test]
    fn two_windows_cannot_empty_into_each_other() {
        let reg: WindowRegistry<&str, u8> = WindowRegistry::new();
        let (a, b) = (reg.register("a"), reg.register("b"));
        assert_eq!(reg.hand_over(b, a, vec![2]), Ok(()));
        assert_eq!(reg.hand_over(a, b, vec![1]), Err(vec![1]));
        assert_eq!(reg.hand_over(a, a, vec![1]), Err(vec![1]));
        assert_eq!(reg.ids(), vec![a]);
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
