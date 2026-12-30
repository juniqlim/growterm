mod config_watch;
mod window;
mod winit_keys;

pub use growterm_types::event::{AppEvent, Modifiers};
pub use growterm_types::key_convert::{self, convert_key};
pub use growterm_types::KeyEventType;
pub use window::{run, spawn_window, MacWindow};

/// Tabs are switched with Alt+1~9 here, so labels carry the Alt key symbol.
/// The bundled Fira Code Nerd Font has U+2387; the Hangul fallback does not,
/// but it never gets asked for this one.
pub const TAB_SHORTCUT_PREFIX: &str = "\u{2387}";

/// No shortcut picks a window by number here.
pub const WINDOW_SHORTCUT_PREFIX: Option<&str> = None;

/// The desktop's URL handler.
pub const URL_OPENER: &str = "xdg-open";
