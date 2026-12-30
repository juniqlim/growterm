use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSEventModifierFlags, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use growterm_types::shortcut::{Chord, MenuItem};
use growterm_types::Tile;

use crate::dispatch::dispatch_async_main;

extern "C" fn set_needs_display_on_main(ctx: *mut c_void) {
    unsafe {
        let view: *mut objc2::runtime::AnyObject = ctx as *mut _;
        let _: () = objc2::msg_send![view, setNeedsDisplay: true];
    }
}
use raw_window_handle::{
    AppKitDisplayHandle, AppKitWindowHandle, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle,
};

use crate::event::{AppEvent, Modifiers};
use crate::view::TerminalView;

/// 칸에 놓인 창이 원래 자리로 돌아가기 위한 기록.
#[derive(Clone, Copy)]
struct Placement {
    tiled: NSRect,
    before: NSRect,
}

impl Placement {
    /// 되돌아갈 자리. 놓인 뒤 사용자가 옮기거나 크기를 바꿨으면 없다.
    fn before_if_untouched(&self, now: NSRect) -> Option<NSRect> {
        (now == self.tiled).then_some(self.before)
    }
}

pub struct MacWindow {
    ns_window: Retained<NSWindow>,
    view: Retained<TerminalView>,
    placement: Arc<Mutex<Option<Placement>>>,
}

impl MacWindow {
    pub fn new(mtm: MainThreadMarker, title: &str, width: f64, height: f64, position: Option<(f64, f64)>) -> Self {
        let content_rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height));
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;

        let ns_window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                content_rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };

        let view = TerminalView::new(mtm);

        ns_window.setTitlebarAppearsTransparent(true);
        ns_window.setBackgroundColor(Some(&NSColor::blackColor()));
        ns_window.setTabbingMode(objc2_app_kit::NSWindowTabbingMode::Disallowed);
        ns_window.setContentView(Some(&view));
        ns_window.makeFirstResponder(Some(&view));
        ns_window.setDelegate(Some(ProtocolObject::from_ref(&*view)));

        let title_str = NSString::from_str(title);
        ns_window.setTitle(&title_str);
        if position.is_none() {
            ns_window.center();
        }

        Self { ns_window, view, placement: Arc::default() }
    }

    /// The menu bar already carries the toggles here, so nothing watches the
    /// config file yet.
    pub fn watch_config(&self, _path: std::path::PathBuf, _reset_path: std::path::PathBuf) {}

    pub fn set_sender(&self, sender: Sender<AppEvent>) {
        self.view.set_sender(sender);
    }

    pub fn inner_size(&self) -> (u32, u32) {
        let frame = self.view.frame();
        let scale = self.backing_scale_factor();
        let w = (frame.size.width * scale) as u32;
        let h = (frame.size.height * scale) as u32;
        (w.max(1), h.max(1))
    }

    pub fn backing_scale_factor(&self) -> f64 {
        self.ns_window.backingScaleFactor()
    }

    pub fn request_redraw(&self) {
        let ptr = Retained::as_ptr(&self.view) as *mut c_void;
        unsafe {
            crate::dispatch::dispatch_raw_main(ptr, set_needs_display_on_main);
        }
    }

    pub fn set_title(&self, title: &str) {
        let raw: *const NSWindow = Retained::as_ptr(&self.ns_window);
        let title = title.to_owned();
        unsafe {
            let raw = raw as usize;
            dispatch_async_main(move || {
                let window = raw as *const NSWindow;
                let ns_title = NSString::from_str(&title);
                (*window).setTitle(&ns_title);
            });
        }
    }

    pub fn set_copy_mode(&self, enabled: bool) {
        let raw = Retained::as_ptr(&self.view) as usize;
        dispatch_async_main(move || {
            let view = unsafe { &*(raw as *const TerminalView) };
            view.set_copy_mode_bypass_ime(enabled);
        });
    }

    pub fn set_ime_cursor_rect(&self, rect: Option<(f32, f32, f32, f32)>) {
        let raw = Retained::as_ptr(&self.view) as usize;
        dispatch_async_main(move || {
            let view = unsafe { &*(raw as *const TerminalView) };
            let rect = rect.map(|(x, y, w, h)| {
                NSRect::new(
                    NSPoint::new(x as f64, y as f64),
                    NSSize::new(w as f64, h as f64),
                )
            });
            view.set_ime_cursor_rect(rect);
        });
    }

    pub fn discard_marked_text(&self) {
        let raw = Retained::as_ptr(&self.view) as usize;
        dispatch_async_main(move || {
            let view = raw as *const objc2::runtime::AnyObject;
            unsafe {
                let ctx: *const objc2::runtime::AnyObject = objc2::msg_send![view, inputContext];
                if !ctx.is_null() {
                    let _: () = objc2::msg_send![ctx, discardMarkedText];
                }
            }
        });
    }

    /// Only Linux needs this — there Ctrl+C doubles as copy and SIGINT.
    pub fn set_has_selection(&self, _has_selection: bool) {}

    pub fn set_pomodoro_checked(&self, checked: bool) {
        set_view_menu_item_checked(sel!(togglePomodoro:), checked);
    }

    pub fn set_response_timer_checked(&self, checked: bool) {
        set_view_menu_item_checked(sel!(toggleResponseTimer:), checked);
    }

    pub fn set_coaching_checked(&self, checked: bool) {
        set_view_menu_item_checked(sel!(toggleCoaching:), checked);
    }

    /// Show a View menu item's shortcut. The keys themselves are handled by the
    /// app before the menu gets to see them.
    pub fn set_menu_shortcut(&self, item: MenuItem, chord: Option<Chord>) {
        let action = match item {
            MenuItem::Pomodoro => sel!(togglePomodoro:),
            MenuItem::ResetPomodoro => sel!(resetPomodoro:),
            MenuItem::ResponseTimer => sel!(toggleResponseTimer:),
            MenuItem::Coaching => sel!(toggleCoaching:),
            MenuItem::TransparentMode => sel!(toggleTransparentTabBar:),
            MenuItem::ReloadConfig => sel!(reloadConfig:),
        };
        with_view_menu_item(action, move |item| {
            let key = chord.map(|c| key_equivalent(c.keycode)).unwrap_or_default();
            item.setKeyEquivalent(&NSString::from_str(&key));
            if let Some(chord) = chord {
                item.setKeyEquivalentModifierMask(modifier_flags(chord.modifiers));
            }
        });
    }

    pub fn set_coaching_menu_enabled(&self, enabled: bool) {
        set_view_menu_item_enabled(sel!(toggleCoaching:), enabled);
    }

    pub fn set_transparent_tab_bar_checked(&self, checked: bool) {
        set_view_menu_item_checked(sel!(toggleTransparentTabBar:), checked);
    }

    pub fn set_transparent_mode(&self, enabled: bool) {
        let raw = Retained::as_ptr(&self.ns_window) as usize;
        dispatch_async_main(move || {
            let window = unsafe { &*(raw as *const NSWindow) };
            let mut style = window.styleMask();
            if enabled {
                style |= NSWindowStyleMask::FullSizeContentView;
            } else {
                style -= NSWindowStyleMask::FullSizeContentView;
            }
            let frame = window.frame();
            window.setStyleMask(style);
            window.setFrame_display(frame, true);
        });
    }

    pub fn title_bar_height(&self) -> f64 {
        let frame = self.ns_window.frame();
        let content_rect = self.ns_window.contentLayoutRect();
        (frame.size.height - content_rect.size.height) * self.backing_scale_factor()
    }

    /// 화면 좌상단 기준 좌표(x, y)로 윈도우를 이동.
    /// macOS 좌표계(좌하단 원점)로 변환하여 적용.
    pub fn set_position(&self, x: f64, y: f64) {
        let screen_height = self.ns_window.screen()
            .map(|s| s.frame().size.height)
            .unwrap_or(900.0);
        let window_height = self.ns_window.frame().size.height;
        let flipped_y = screen_height - y - window_height;
        self.ns_window.setFrameOrigin(NSPoint::new(x, flipped_y));
    }

    /// 전체 화면인 창은 옮길 수 없다.
    pub fn can_tile(&self) -> bool {
        !self.ns_window.styleMask().contains(NSWindowStyleMask::FullScreen)
    }

    /// 지금 있는 모니터의 `tile` 칸을 채운다.
    pub fn tile(&self, tile: Tile) {
        let win = self.ns_window.clone();
        let placement = self.placement.clone();
        dispatch_async_main(move || {
            let mut placement = placement.lock().unwrap();
            // 이미 칸에 놓인 창을 또 나누면 처음 자리를 기억한다.
            let now = win.frame();
            let before = placement.and_then(|p| p.before_if_untouched(now)).unwrap_or(now);
            place_in_tile(&win, &win, tile);
            *placement = Some(Placement { tiled: win.frame(), before });
        });
    }

    /// `other`가 있는 모니터의 `tile` 칸을 채운다. 돌아갈 자리는 `other`와 같다.
    /// 메인 스레드에서 불러야 한다.
    pub fn tile_on_screen_of(&self, other: &MacWindow, tile: Tile) {
        place_in_tile(&self.ns_window, &other.ns_window, tile);
        let before = other.placement.lock().unwrap().map(|p| p.before);
        *self.placement.lock().unwrap() =
            before.map(|before| Placement { tiled: self.ns_window.frame(), before });
    }

    /// 칸에 놓이기 전 자리와 크기로 돌아간다. 놓인 뒤 사용자가 움직였으면 그대로 둔다.
    pub fn untile(&self) {
        let win = self.ns_window.clone();
        let placement = self.placement.clone();
        dispatch_async_main(move || {
            let placement = placement.lock().unwrap().take();
            if let Some(before) = placement.and_then(|p| p.before_if_untouched(win.frame())) {
                win.setFrame_display(before, true);
            }
        });
    }

    /// 이 창의 앱 스레드에 이벤트를 보낸다.
    pub fn send(&self, event: AppEvent) {
        let view = self.view.clone();
        dispatch_async_main(move || {
            view.send_event(event);
        });
    }

    /// 앱이 뜰 때의 첫 창에만 쓴다. 이미 앱이 앞에 있을 때 만든 창에 쓰면 한글이
    /// 자모로 풀릴 수 있다. 그때는 `show_without_focus` 다음에 `focus`를 부른다.
    /// 확인: growterm-integration-tests/tests/hangul_jamo_input.rs
    pub fn show(&self) {
        self.ns_window.makeKeyAndOrderFront(None);
    }

    pub(crate) fn show_without_focus(&self) {
        self.ns_window.orderFront(None);
    }

    /// 이 창으로 키보드 포커스를 옮긴다.
    /// 창 전환 단축키는 앱 스레드에서 오므로 AppKit 호출을 메인 스레드로 넘긴다.
    pub fn focus(&self) {
        let win = self.ns_window.clone();
        dispatch_async_main(move || {
            win.makeKeyAndOrderFront(None);
        });
    }

    /// 이 창만 닫는다. 마지막 창이면 AppKit이
    /// `applicationShouldTerminateAfterLastWindowClosed`에 따라 앱을 종료한다.
    /// Retained를 clone해 디스패치 실행 시점까지 NSWindow 생존을 보장한다.
    pub fn close(&self) {
        let win = self.ns_window.clone();
        dispatch_async_main(move || {
            win.close();
        });
    }

    pub fn set_pointing_hand_cursor(&self, enabled: bool) {
        use std::sync::atomic::Ordering;
        crate::view::POINTING_HAND_CURSOR.store(enabled, Ordering::Relaxed);
        if !enabled {
            dispatch_async_main(|| {
                objc2_app_kit::NSCursor::arrowCursor().set();
            });
        }
    }
}

fn place_in_tile(window: &NSWindow, on_screen_of: &NSWindow, tile: Tile) {
    if let Some(screen) = on_screen_of.screen() {
        window.setFrame_display(tile_rect(screen.visibleFrame(), tile), true);
    }
}

/// `area`에서 `tile`이 차지하는 영역. AppKit은 y가 위로 커지므로 줄을 뒤집는다.
/// 경계를 정수로 맞춰 이웃한 칸이 틈 없이 맞닿는다.
fn tile_rect(area: NSRect, tile: Tile) -> NSRect {
    let edge = |start: f64, len: f64, i: u8, n: u8| start + (len * f64::from(i) / f64::from(n)).round();
    let (x, w) = (area.origin.x, area.size.width);
    let (y, h) = (area.origin.y, area.size.height);
    let from_bottom = tile.rows - 1 - tile.row;
    let (left, right) = (edge(x, w, tile.col, tile.cols), edge(x, w, tile.col + 1, tile.cols));
    let (bottom, top) = (edge(y, h, from_bottom, tile.rows), edge(y, h, from_bottom + 1, tile.rows));
    NSRect::new(NSPoint::new(left, bottom), NSSize::new(right - left, top - bottom))
}

/// AppKit이 메뉴에서 키를 나타내는 문자. 글자가 아닌 키는 전용 유니코드를 쓴다.
fn key_equivalent(keycode: u16) -> String {
    use growterm_types::key_convert::key_name;

    let name = key_name(keycode).unwrap_or_default();
    let special = match name {
        "escape" => '\u{1B}',
        "return" => '\r',
        "tab" => '\t',
        "space" => ' ',
        "backspace" => '\u{8}',
        "delete" => '\u{F728}',
        "up" => '\u{F700}',
        "down" => '\u{F701}',
        "left" => '\u{F702}',
        "right" => '\u{F703}',
        "home" => '\u{F729}',
        "end" => '\u{F72B}',
        "pageup" => '\u{F72C}',
        "pagedown" => '\u{F72D}',
        _ => {
            // F1은 U+F704부터 차례로 놓인다.
            let number = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok());
            match number.and_then(|n| char::from_u32(0xF703 + n)) {
                Some(function_key) => function_key,
                None => return name.to_string(),
            }
        }
    };
    special.to_string()
}

fn modifier_flags(modifiers: Modifiers) -> NSEventModifierFlags {
    [
        (Modifiers::SHIFT, NSEventModifierFlags::Shift),
        (Modifiers::CONTROL, NSEventModifierFlags::Control),
        (Modifiers::ALT, NSEventModifierFlags::Option),
        (Modifiers::SUPER, NSEventModifierFlags::Command),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.contains(*modifier))
    .fold(NSEventModifierFlags::empty(), |flags, (_, flag)| flags | flag)
}

/// 항목은 순번이 아니라 동작으로 찾는다. 메뉴에 항목이 끼어들어도 어긋나지 않는다.
fn with_view_menu_item(action: Sel, f: impl FnOnce(&objc2_app_kit::NSMenuItem) + Send + 'static) {
    dispatch_async_main(move || {
        let mtm = MainThreadMarker::new().unwrap();
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        if let Some(menu) = app.mainMenu() {
            if let Some(view_menu_item) = menu.itemAtIndex(1) {
                if let Some(view_menu) = view_menu_item.submenu() {
                    if let Some(item) = (0..view_menu.numberOfItems())
                        .filter_map(|i| view_menu.itemAtIndex(i))
                        .find(|item| item.action() == Some(action))
                    {
                        f(&item);
                    }
                }
            }
        }
    });
}

fn set_view_menu_item_checked(action: Sel, checked: bool) {
    with_view_menu_item(action, move |item| {
        item.setState(if checked { 1 } else { 0 });
    });
}

fn set_view_menu_item_enabled(action: Sel, enabled: bool) {
    with_view_menu_item(action, move |item| {
        item.setEnabled(enabled);
    });
}

unsafe impl Send for MacWindow {}
unsafe impl Sync for MacWindow {}

impl HasWindowHandle for MacWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let view_ptr = Retained::as_ptr(&self.view) as *mut std::ffi::c_void;
        let non_null = NonNull::new(view_ptr).expect("view pointer should not be null");
        let handle = AppKitWindowHandle::new(non_null);
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
    }
}

impl HasDisplayHandle for MacWindow {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        let handle = AppKitDisplayHandle::new();
        Ok(unsafe {
            raw_window_handle::DisplayHandle::borrow_raw(RawDisplayHandle::AppKit(handle))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    #[test]
    fn menu_keys_are_letters_or_appkit_function_characters() {
        use growterm_types::key_convert::keycode as kc;
        assert_eq!(key_equivalent(kc::ANSI_F), "f");
        assert_eq!(key_equivalent(kc::ANSI_LEFT_BRACKET), "[");
        assert_eq!(key_equivalent(kc::PAGE_UP), "\u{F72C}");
        assert_eq!(key_equivalent(kc::F1), "\u{F704}");
        assert_eq!(key_equivalent(kc::F12), "\u{F70F}");
    }

    #[test]
    fn tiles_count_rows_from_the_top() {
        // 메뉴바와 Dock을 뺀 영역. AppKit은 아래가 원점이다.
        let area = rect(100.0, 50.0, 1000.0, 600.0);
        let tile = |col, row, rows| tile_rect(area, Tile { col, row, cols: 2, rows });
        assert_eq!(tile(0, 0, 2), rect(100.0, 350.0, 500.0, 300.0));
        assert_eq!(tile(1, 0, 2), rect(600.0, 350.0, 500.0, 300.0));
        assert_eq!(tile(0, 1, 2), rect(100.0, 50.0, 500.0, 300.0));
        assert_eq!(tile(1, 0, 1), rect(600.0, 50.0, 500.0, 600.0));
    }

    #[test]
    fn a_tiled_window_goes_back_unless_the_user_moved_it() {
        let (before, tiled) = (rect(10.0, 10.0, 800.0, 600.0), rect(0.0, 0.0, 500.0, 300.0));
        let placement = Placement { tiled, before };
        assert_eq!(placement.before_if_untouched(tiled), Some(before));
        assert_eq!(placement.before_if_untouched(rect(5.0, 0.0, 500.0, 300.0)), None);
    }

    #[test]
    fn odd_sizes_leave_no_gap_or_overlap() {
        let area = rect(0.0, 0.0, 1511.0, 945.0);
        let left = tile_rect(area, Tile { col: 0, row: 0, cols: 2, rows: 2 });
        let right = tile_rect(area, Tile { col: 1, row: 1, cols: 2, rows: 2 });
        assert_eq!(left.origin.x + left.size.width, right.origin.x);
        assert_eq!(right.origin.y + right.size.height, left.origin.y);
        assert_eq!(right.origin.x + right.size.width, 1511.0);
        assert_eq!(left.origin.y + left.size.height, 945.0);
    }
}
