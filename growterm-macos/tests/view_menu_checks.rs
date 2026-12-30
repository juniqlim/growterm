//! View 메뉴의 체크, 활성, 단축키 표시가 이름이 같은 항목에 찍히는지 검증한다.

#[cfg(target_os = "macos")]
mod imp {
    use growterm_macos::MacWindow;
    use growterm_types::shortcut::{Chord, MenuItem};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventModifierFlags, NSMenu};

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopDefaultMode: *const std::ffi::c_void;
        fn CFRunLoopRunInMode(mode: *const std::ffi::c_void, seconds: f64, once: u8) -> i32;
    }

    /// 메뉴 변경은 메인 큐로 넘어가므로 큐를 비운다.
    fn drain_main_queue() {
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.1, 0) };
    }

    fn titles(menu: &NSMenu, keep: impl Fn(&objc2_app_kit::NSMenuItem) -> bool) -> Vec<String> {
        (0..menu.numberOfItems())
            .filter_map(|i| menu.itemAtIndex(i))
            .filter(|item| !item.isSeparatorItem() && keep(item))
            .map(|item| item.title().to_string())
            .collect()
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("must run on main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
        growterm_macos::test_support::setup_menu(&app);
        let view_menu = app.mainMenu().unwrap().itemAtIndex(1).unwrap().submenu().unwrap();
        let window = MacWindow::new(mtm, "test", 100.0, 100.0, None);

        let checks: [(&str, fn(&MacWindow, bool)); 4] = [
            ("Pomodoro Timer", MacWindow::set_pomodoro_checked),
            ("Response Timer", MacWindow::set_response_timer_checked),
            ("AI Coaching", MacWindow::set_coaching_checked),
            ("Transparent Mode", MacWindow::set_transparent_tab_bar_checked),
        ];
        for (title, set_checked) in checks {
            set_checked(&window, true);
            drain_main_queue();
            assert_eq!(titles(&view_menu, |i| i.state() == 1), [title]);
            set_checked(&window, false);
            drain_main_queue();
            assert!(titles(&view_menu, |i| i.state() == 1).is_empty(), "{title} stays checked");
        }

        window.set_coaching_menu_enabled(false);
        drain_main_queue();
        assert_eq!(titles(&view_menu, |i| !i.isEnabled()), ["AI Coaching"]);

        window.set_menu_shortcut(MenuItem::ReloadConfig, Chord::parse("cmd+shift+r").ok());
        drain_main_queue();
        assert_eq!(titles(&view_menu, |i| !i.keyEquivalent().is_empty()), ["Reload Config"]);
        let reload = view_menu.itemWithTitle(&objc2_foundation::NSString::from_str("Reload Config")).unwrap();
        assert_eq!(reload.keyEquivalent().to_string(), "r");
        assert_eq!(
            reload.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        window.set_menu_shortcut(MenuItem::ReloadConfig, None);
        drain_main_queue();
        assert!(reload.keyEquivalent().is_empty(), "the shortcut stays in the menu");
        println!("PASS: view menu marks land on their own items");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    imp::run();
}
