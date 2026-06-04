mod app;
mod config;
mod copy_mode;
mod search_mode;
mod pomodoro;
mod platform;
mod response_timer;
#[allow(dead_code)]
mod selection;
mod tab;
mod url;
mod zoom;

fn main() {
    // Install panic hook to log panics with backtrace to file
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let log_path = config::config_dir().join("panic.log");
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("<unnamed>");
        let content = format!(
            "[unix:{timestamp}] thread '{thread_name}' {info}\n\nBacktrace:\n{backtrace}\n"
        );
        let _ = std::fs::OpenOptions::new()
            .create(true).append(true).open(&log_path)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(content.as_bytes())
            });
        default_hook(info);
    }));

    let config = config::Config::load();
    let window_size = config.window_size();
    let window_position = config.window_position();

    crate::platform::run(window_size, window_position, move |window, rx| {
        // launch_window는 메인 스레드(setup 콜백) 컨텍스트에서 호출되어야 한다
        // (GpuDrawer 생성이 UI 스레드를 요구).
        app::launch_window(window, rx, config, None);
    });
}
