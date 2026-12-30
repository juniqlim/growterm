mod config_watch;
mod window;
mod winit_keys;

pub use growterm_types::event::{AppEvent, Modifiers};
pub use growterm_types::key_convert::{self, convert_key};
pub use growterm_types::KeyEventType;
pub use window::{run, spawn_window, MacWindow};

/// What to show before tab and window numbers. The keys are fixed here, so the
/// hints are too.
/// Tabs are switched with Alt+1~9, so labels carry the Alt key symbol.
/// The bundled Fira Code Nerd Font has U+2387; the Hangul fallback does not,
/// but it never gets asked for this one.
/// No shortcut picks a window by number.
pub const FIXED_SHORTCUT_HINTS: Option<(&str, Option<&str>)> = Some(("\u{2387}", None));

/// The desktop's URL handler.
pub const URL_OPENER: &str = "xdg-open";
