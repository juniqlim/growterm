use std::sync::atomic::Ordering;

use growterm_gpu_draw::TabHover;

use crate::frame::FrameView;
use crate::header::Header;
use crate::lock::LockRecover;
use crate::platform::Modifiers;
use crate::tab::{hit_test_tab_bar, TabManager};

const SCROLLBAR_HIT_WIDTH: f32 = 20.0;
/// 탭 폭의 이만큼도 움직이지 않고 떼면 끌기가 아니라 클릭이다.
const CLICK_DISTANCE: f32 = 0.3;

/// 마우스가 무엇 위에 있는지 알아내는 데 필요한 것. 길이는 물리 픽셀이다.
pub struct Layout<'a> {
    pub tabs: &'a TabManager,
    pub header: &'a Header,
    pub screen_width: f32,
    pub tab_bar_height: f32,
}

impl Layout<'_> {
    fn in_tab_bar(&self, y: f32) -> bool {
        self.tabs.show_tab_bar()
            && hit_test_tab_bar(y, self.tab_bar_height, self.tabs.tab_bar_y(self.header.covering_height()))
    }

    fn tab_at(&self, x: f32) -> Option<usize> {
        self.tabs.tab_index_at_x(x, self.screen_width)
    }

    fn program_uses_mouse(&self) -> bool {
        self.tabs.active_tab().is_some_and(|tab| tab.mouse_mode.load(Ordering::Relaxed) > 0)
    }

    fn on_scrollbar(&self, x: f32) -> bool {
        x >= self.screen_width - SCROLLBAR_HIT_WIDTH
            && self
                .tabs
                .active_tab()
                .is_some_and(|tab| tab.terminal.lock_recover().grid.scrollback_len() > 0)
    }
}

/// 누르면 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// 탭이나 닫기 버튼을 눌렀다. 무엇을 할지는 뗄 때 정해진다.
    TabBar,
    ToProgram,
    Scroll,
    OpenLink,
    SelectText,
}

/// 끌면 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    Nothing,
    MoveTab { from: usize, to: usize },
    ToProgram,
    Scroll,
    /// 선택하는 중이었다면 이어 간다.
    SelectText,
}

/// 떼면 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Release {
    Nothing,
    /// 누른 것이 취소되거나 이미 끝나 모양만 되돌린다.
    Redraw,
    CloseTab(usize),
    SwitchTab(usize),
    /// 탭을 새 창으로 떼어 낸다.
    TearOffTab(usize),
    ToProgram,
    /// 선택하는 중이었다면 끝낸다.
    SelectText,
}

/// 누른 채인 것. 드래그와 떼기는 누를 때의 결정을 따른다.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Nothing,
    /// 닫기 버튼을 누른 탭의 id. 버튼 위에서 떼야 닫힌다.
    CloseButton(u64),
    Tab { index: usize, start_x: f32 },
    /// 탭 안의 프로그램이 받았다.
    Program,
    Scrollbar,
}

/// 마우스로 무엇을 할지 정한다. 실행은 부르는 쪽이 한다.
pub struct Pointer {
    position: (f32, f32),
    held: Held,
}

impl Default for Pointer {
    fn default() -> Self {
        // 음수 좌표는 창 밖이라는 뜻이다.
        Self { position: (-1.0, -1.0), held: Held::Nothing }
    }
}

impl Pointer {
    pub fn press(&mut self, x: f32, y: f32, modifiers: Modifiers, layout: &Layout) -> Press {
        let shown = self.hovered_tab(layout);
        self.position = (x, y);
        self.held = Held::Nothing;

        // 화면에 보이던 닫기 버튼만 눌린다.
        if let Some(hover) = self.hovered_tab(layout) {
            if hover.on_close && shown.is_some_and(|s| s.index == hover.index) {
                self.held = Held::CloseButton(layout.tabs.tabs()[hover.index].id);
                return Press::TabBar;
            }
        }
        if layout.in_tab_bar(y) {
            if let Some(index) = layout.tab_at(x) {
                self.held = Held::Tab { index, start_x: x };
            }
            return Press::TabBar;
        }
        // Shift를 누르고 있으면 터미널이 글자 선택에 쓴다.
        if layout.program_uses_mouse() && !modifiers.contains(Modifiers::SHIFT) {
            self.held = Held::Program;
            return Press::ToProgram;
        }
        if layout.on_scrollbar(x) {
            self.held = Held::Scrollbar;
            return Press::Scroll;
        }
        if modifiers.contains(Modifiers::SUPER) {
            return Press::OpenLink;
        }
        Press::SelectText
    }

    pub fn drag(&mut self, x: f32, layout: &Layout) -> Drag {
        match self.held {
            Held::CloseButton(_) => Drag::Nothing,
            Held::Tab { index: from, start_x } => match layout.tab_at(x) {
                Some(to) if to != from => {
                    self.held = Held::Tab { index: to, start_x };
                    Drag::MoveTab { from, to }
                }
                _ => Drag::Nothing,
            },
            Held::Program => Drag::ToProgram,
            Held::Scrollbar => Drag::Scroll,
            Held::Nothing => Drag::SelectText,
        }
    }

    pub fn release(&mut self, x: f32, y: f32, layout: &Layout) -> Release {
        self.position = (x, y);
        match std::mem::replace(&mut self.held, Held::Nothing) {
            Held::CloseButton(id) => {
                let released_on = self.hovered_tab(layout).filter(|h| h.on_close).map(|h| h.index);
                match layout.tabs.index_of(id) {
                    Some(index) if Some(index) == released_on => Release::CloseTab(index),
                    _ => Release::Redraw,
                }
            }
            Held::Tab { index, start_x } => {
                let count = layout.tabs.tab_count();
                // 마지막 탭은 떼어 내지 않는다. 원래 창이 비게 된다.
                if !layout.in_tab_bar(y) && count > 1 {
                    return Release::TearOffTab(index);
                }
                let tab_width = layout.screen_width / count.max(1) as f32;
                if (x - start_x).abs() < tab_width * CLICK_DISTANCE {
                    Release::SwitchTab(index)
                } else {
                    Release::Redraw
                }
            }
            Held::Scrollbar => Release::Nothing,
            Held::Program => Release::ToProgram,
            Held::Nothing if layout.in_tab_bar(y) => Release::Nothing,
            Held::Nothing => Release::SelectText,
        }
    }

    /// 위치를 기억한다. 가리키는 탭이나 버튼이 달라졌으면 true.
    pub fn hover(&mut self, x: f32, y: f32, layout: &Layout) -> bool {
        let shown = self.hovered_tab(layout);
        self.position = (x, y);
        self.hovered_tab(layout) != shown
    }

    fn hovered_tab(&self, layout: &Layout) -> Option<TabHover> {
        if self.dragged_tab().is_some() {
            return None;
        }
        let (x, y) = self.position;
        layout.tabs.tab_hover_at(
            x,
            y,
            layout.screen_width,
            layout.tab_bar_height,
            layout.header.covering_height(),
        )
    }

    fn dragged_tab(&self) -> Option<usize> {
        match self.held {
            Held::Tab { index, .. } => Some(index),
            _ => None,
        }
    }

    /// 탭의 순번이 달라졌을 수 있으니 끌던 탭을 놓는다.
    pub fn forget_tab(&mut self) {
        if self.dragged_tab().is_some() {
            self.held = Held::Nothing;
        }
    }

    fn scrolling(&self) -> bool {
        self.held == Held::Scrollbar
    }

    /// 끌거나 가리키는 탭을 화면에 담는다. 스크롤바는 잡고 있는 동안 계속 보인다.
    pub fn show_on(&self, view: &mut FrameView, layout: &Layout) {
        if self.scrolling() {
            view.show_scrollbar();
        }
        if let Some(tab_bar) = &mut view.tab_bar {
            tab_bar.dragging_index = self.dragged_tab();
            tab_bar.hover = self.hovered_tab(layout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;
    use crate::tab::tests::dummy_tab;

    // 탭 바는 y 0..30, 탭이 둘이면 폭은 400씩, 닫기 버튼은 탭 왼쪽 30px.
    const BAR_Y: f32 = 10.0;
    const BODY_Y: f32 = 300.0;

    struct Window {
        tabs: TabManager,
        header: Header,
    }

    impl Window {
        fn new(tab_count: usize) -> Self {
            let mut tabs = TabManager::new();
            for _ in 0..tab_count {
                tabs.add_tab(dummy_tab());
            }
            Self { tabs, header: Header::new(false, 1.0) }
        }

        fn using_mouse(self) -> Self {
            self.tabs.active_tab().unwrap().mouse_mode.store(2, Ordering::Relaxed);
            self
        }

        fn with_scrollback(self) -> Self {
            {
                let mut state = self.tabs.active_tab().unwrap().terminal.lock_recover();
                for cmd in growterm_vt_parser::VtParser::new().parse(&b"\r\n".repeat(50)) {
                    state.grid.apply(&cmd);
                }
                assert!(state.grid.scrollback_len() > 0);
            }
            self
        }

        fn layout(&self) -> Layout<'_> {
            Layout { tabs: &self.tabs, header: &self.header, screen_width: 800.0, tab_bar_height: 30.0 }
        }
    }

    const NONE: Modifiers = Modifiers::empty();

    #[test]
    fn dragging_over_the_text_selects_it() {
        let window = Window::new(1);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.press(100.0, BODY_Y, NONE, &layout), Press::SelectText);
        assert_eq!(pointer.drag(200.0, &layout), Drag::SelectText);
        assert_eq!(pointer.release(200.0, BODY_Y, &layout), Release::SelectText);
    }

    #[test]
    fn cmd_click_opens_a_link() {
        let window = Window::new(1);
        assert_eq!(
            Pointer::default().press(100.0, BODY_Y, Modifiers::SUPER, &window.layout()),
            Press::OpenLink
        );
    }

    #[test]
    fn a_program_that_tracks_the_mouse_gets_the_whole_drag() {
        let window = Window::new(2).using_mouse();
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.press(100.0, BODY_Y, NONE, &layout), Press::ToProgram);
        assert_eq!(pointer.drag(200.0, &layout), Drag::ToProgram);
        // 탭 바 위에서 떼도 프로그램은 알아야 한다.
        assert_eq!(pointer.release(200.0, BAR_Y, &layout), Release::ToProgram);
        assert_eq!(pointer.release(200.0, BODY_Y, &layout), Release::SelectText);
    }

    #[test]
    fn shift_keeps_the_drag_in_the_terminal() {
        let window = Window::new(1).using_mouse();
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.press(100.0, BODY_Y, Modifiers::SHIFT, &layout), Press::SelectText);
        assert_eq!(pointer.drag(200.0, &layout), Drag::SelectText);
        assert_eq!(pointer.release(200.0, BODY_Y, &layout), Release::SelectText);
    }

    #[test]
    fn cmd_click_still_goes_to_the_program() {
        let window = Window::new(1).using_mouse();
        assert_eq!(
            Pointer::default().press(100.0, BODY_Y, Modifiers::SUPER, &window.layout()),
            Press::ToProgram
        );
    }

    #[test]
    fn the_right_edge_scrolls_when_there_is_something_to_scroll() {
        let window = Window::new(1).with_scrollback();
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.press(779.0, BODY_Y, NONE, &layout), Press::SelectText);
        assert!(!pointer.scrolling());
        assert_eq!(pointer.press(780.0, BODY_Y, NONE, &layout), Press::Scroll);
        assert!(pointer.scrolling());
        assert_eq!(pointer.drag(100.0, &layout), Drag::Scroll);
        assert_eq!(pointer.release(100.0, BODY_Y, &layout), Release::Nothing);
        assert!(!pointer.scrolling());

        let empty = Window::new(1);
        assert_eq!(pointer.press(790.0, BODY_Y, NONE, &empty.layout()), Press::SelectText);
    }

    #[test]
    fn a_click_on_a_tab_switches_to_it() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.press(500.0, BAR_Y, NONE, &layout), Press::TabBar);
        assert_eq!(pointer.dragged_tab(), Some(1));
        assert_eq!(pointer.release(600.0, BAR_Y, &layout), Release::SwitchTab(1));
        assert_eq!(pointer.dragged_tab(), None);
    }

    #[test]
    fn a_tab_follows_the_drag() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.press(100.0, BAR_Y, NONE, &layout);
        assert_eq!(pointer.drag(200.0, &layout), Drag::Nothing);
        assert_eq!(pointer.drag(500.0, &layout), Drag::MoveTab { from: 0, to: 1 });
        assert_eq!(pointer.dragged_tab(), Some(1));
        assert_eq!(pointer.release(500.0, BAR_Y, &layout), Release::Redraw);
    }

    #[test]
    fn a_tab_dropped_outside_the_bar_is_torn_off() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.press(500.0, BAR_Y, NONE, &layout);
        assert_eq!(pointer.release(500.0, BODY_Y, &layout), Release::TearOffTab(1));
    }

    #[test]
    fn a_drag_ends_when_the_tabs_are_no_longer_in_the_same_order() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.press(500.0, BAR_Y, NONE, &layout);
        pointer.forget_tab();
        assert_eq!(pointer.dragged_tab(), None);
        assert_eq!(pointer.release(500.0, BAR_Y, &layout), Release::Nothing);

        // 프로그램이 받은 누름은 탭과 상관없다.
        let window = Window::new(1).using_mouse();
        pointer.press(500.0, BODY_Y, NONE, &window.layout());
        pointer.forget_tab();
        assert_eq!(pointer.release(500.0, BODY_Y, &window.layout()), Release::ToProgram);
    }

    #[test]
    fn the_close_button_closes_when_released_on_it() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.hover(410.0, BAR_Y, &layout);
        assert_eq!(pointer.press(410.0, BAR_Y, NONE, &layout), Press::TabBar);
        assert_eq!(pointer.dragged_tab(), None);
        assert_eq!(pointer.drag(420.0, &layout), Drag::Nothing);
        assert_eq!(pointer.release(420.0, BAR_Y, &layout), Release::CloseTab(1));
    }

    #[test]
    fn leaving_the_close_button_before_release_keeps_the_tab() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        for (x, y) in [(500.0, BAR_Y), (10.0, BAR_Y), (410.0, BODY_Y)] {
            pointer.hover(410.0, BAR_Y, &layout);
            pointer.press(410.0, BAR_Y, NONE, &layout);
            assert_eq!(pointer.release(x, y, &layout), Release::Redraw);
        }
    }

    #[test]
    fn a_close_button_that_was_not_shown_cannot_be_pressed() {
        let window = Window::new(2);
        let mut pointer = Pointer::default();
        pointer.press(410.0, BAR_Y, NONE, &window.layout());
        assert_eq!(pointer.dragged_tab(), Some(1));
    }

    #[test]
    fn hover_tells_whether_another_tab_is_pointed_at() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(pointer.hovered_tab(&layout), None);
        assert!(pointer.hover(500.0, BAR_Y, &layout));
        assert_eq!(pointer.hovered_tab(&layout), Some(TabHover { index: 1, on_close: false }));
        assert!(!pointer.hover(510.0, BAR_Y, &layout));
        assert!(pointer.hover(410.0, BAR_Y, &layout));
        assert!(pointer.hover(410.0, BODY_Y, &layout));
        assert_eq!(pointer.hovered_tab(&layout), None);
    }

    #[test]
    fn no_tab_is_hovered_while_one_is_dragged() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.press(500.0, BAR_Y, NONE, &layout);
        assert_eq!(pointer.hovered_tab(&layout), None);
    }

    fn frame(pointer: &Pointer, layout: &Layout) -> FrameView<'static> {
        let mut view = FrameView::new(layout, &Selection::default(), "").unwrap();
        pointer.show_on(&mut view, layout);
        view
    }

    #[test]
    fn a_frame_shows_the_tab_under_the_pointer_or_the_one_being_dragged() {
        let window = Window::new(2);
        let layout = window.layout();
        let mut pointer = Pointer::default();
        pointer.hover(500.0, BAR_Y, &layout);
        let bar = frame(&pointer, &layout).tab_bar.unwrap();
        assert_eq!((bar.dragging_index, bar.hover.map(|h| h.index)), (None, Some(1)));

        pointer.press(500.0, BAR_Y, NONE, &layout);
        let bar = frame(&pointer, &layout).tab_bar.unwrap();
        assert_eq!((bar.dragging_index, bar.hover), (Some(1), None));
    }

    #[test]
    fn the_scrollbar_stays_while_it_is_held() {
        let window = Window::new(1).with_scrollback();
        let layout = window.layout();
        let mut pointer = Pointer::default();
        assert_eq!(frame(&pointer, &layout).scrollbar(), None);
        pointer.press(790.0, BODY_Y, NONE, &layout);
        assert!(frame(&pointer, &layout).scrollbar().is_some());
    }
}
