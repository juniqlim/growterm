mod lock;
mod app;
mod config;
mod copy_mode;
mod frame;
mod header;
mod history;
mod search_mode;
mod overlay;
mod pointer;
mod pomodoro;
mod platform;
mod response_timer;
mod selection;
mod session;
mod shortcuts;
mod tab;
mod test_driver;
mod url;
mod window_registry;
mod zoom;

/// The desktop's menu runs a command and leaves — `growterm --toggle pomodoro`,
/// `growterm --reset pomodoro`. Each one writes a file the running windows
/// already watch, so there is no talking to a window. This reads the word
/// after the flag.
fn flag_argument(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    let first = args.next()?;
    if first == flag {
        return args.next();
    }
    first.strip_prefix(&format!("{flag}=")).map(str::to_string)
}

/// `growterm --reset pomodoro` touches a file the windows watch, and each one
/// starts its work timer over.
fn reset_pomodoro() {
    let path = config::pomodoro_reset_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, "") {
        eprintln!("growterm: cannot reset the pomodoro: {e}");
        std::process::exit(1);
    }
}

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

    if let Some(name) = flag_argument("--reset") {
        if name != "pomodoro" {
            eprintln!("growterm: nothing named '{name}' can be reset");
            std::process::exit(1);
        }
        reset_pomodoro();
        return;
    }

    if let Some(name) = flag_argument("--toggle") {
        let mut config = config::Config::load();
        if !config.toggle(&name) {
            eprintln!("growterm: unknown setting '{name}'");
            std::process::exit(1);
        }
        config.save();
        return;
    }

    // Off by default. In the app bundle:
    // `open -n -a growTerm --args --debug-log`
    if std::env::args().skip(1).any(|arg| arg == "--debug-log") {
        let path = config::config_dir().join("debug.log");
        if let Err(e) = growterm_grid::debug_log::enable(&path) {
            eprintln!("growterm: cannot open {}: {e}", path.display());
        }
    }

    let config = config::Config::load();
    let window_size = config.window_size();
    let window_position = config.window_position();

    let session = session::session();
    session.set_keep_history(config.restore_history);
    let saved = session.load();
    session.start_saving();

    crate::platform::run(window_size, window_position, move |window, rx| {
        // launch_window는 메인 스레드(setup 콜백) 컨텍스트에서 호출되어야 한다
        // (GpuDrawer 생성이 UI 스레드를 요구).
        app::launch_window(window, rx, config, app::Opening::Restored(saved));
    });
}
