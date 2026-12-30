//! 닫기 버튼은 창을 바로 닫지 않고 앱에 알린다. 앱이 탭을 정리한 뒤 닫는다.
//! 들어줄 앱이 없으면 그냥 닫힌다.

#[cfg(target_os = "macos")]
mod imp {
    use growterm_macos::{AppEvent, MacWindow};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("must run on main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);

        let window = MacWindow::new(mtm, "test", 200.0, 100.0, None);
        let (tx, rx) = std::sync::mpsc::channel();
        window.set_sender(tx);
        window.show();
        let ns_window = app.windows().firstObject().expect("the window is open");

        ns_window.performClose(None);
        assert!(
            rx.try_iter().any(|event| matches!(event, AppEvent::CloseRequested)),
            "the app hears the close button"
        );
        assert!(ns_window.isVisible(), "the app closes the window itself");

        drop(rx);
        ns_window.performClose(None);
        assert!(!ns_window.isVisible(), "a window nobody listens to still closes");
        println!("PASS: the close button asks the app");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    imp::run();
}
