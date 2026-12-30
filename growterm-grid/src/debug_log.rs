//! Debug log, off unless the app is started with `--debug-log`.

use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

static LOG: DebugLog = DebugLog::off();

/// Append debug lines to the file at `path` from now on.
pub fn enable(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    LOG.turn_on(Box::new(file));
    LOG.write(|| format!("--- debug log on, pid {}", std::process::id()));
    Ok(())
}

/// Log a line. `line` is not even built while the log is off.
pub(crate) fn write(line: impl FnOnce() -> String) {
    LOG.write(line);
}

struct DebugLog {
    out: OnceLock<Mutex<Box<dyn Write + Send>>>,
}

impl DebugLog {
    const fn off() -> Self {
        Self { out: OnceLock::new() }
    }

    fn turn_on(&self, out: Box<dyn Write + Send>) {
        let _ = self.out.set(Mutex::new(out));
    }

    fn write(&self, line: impl FnOnce() -> String) {
        let Some(out) = self.out.get() else { return };
        let line = line();
        let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(out, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_line_is_not_built_while_the_log_is_off() {
        DebugLog::off().write(|| panic!("built a line nobody reads"));
    }

    #[test]
    fn lines_are_written_once_the_log_is_on() {
        let sink = Sink::default();
        let log = DebugLog::off();
        log.turn_on(Box::new(sink.clone()));
        log.write(|| "one".into());
        log.write(|| "two".into());
        assert_eq!(*sink.0.lock().unwrap(), b"one\ntwo\n");
    }
}
