//! 단축키를 설정 파일에 적는 표기와 화면에 보이는 표기

use crate::event::Modifiers;
use crate::key_convert::char_to_keycode;

/// A key together with the modifiers held down for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub keycode: u16,
    pub modifiers: Modifiers,
}

/// The View menu items that can show a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Pomodoro,
    ResetPomodoro,
    ResponseTimer,
    Coaching,
    TransparentMode,
    ReloadConfig,
}

impl Chord {
    /// Read `cmd+shift+d`: modifiers first, the key last.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (modifiers, key) = match text.rsplit_once('+') {
            Some((modifiers, key)) => (parse_modifiers(modifiers)?, key.trim()),
            None => (Modifiers::empty(), text.trim()),
        };
        let keycode = char_to_keycode(key).ok_or_else(|| format!("unknown key \"{key}\""))?;
        Ok(Self { keycode, modifiers })
    }
}

/// Read `cmd+option`.
pub fn parse_modifiers(text: &str) -> Result<Modifiers, String> {
    text.split('+').map(str::trim).try_fold(Modifiers::empty(), |all, name| {
        let one = match name.to_ascii_lowercase().as_str() {
            "cmd" | "command" => Modifiers::SUPER,
            "shift" => Modifiers::SHIFT,
            "ctrl" | "control" => Modifiers::CONTROL,
            "option" | "opt" | "alt" => Modifiers::ALT,
            _ => return Err(format!("unknown modifier \"{name}\"")),
        };
        Ok(all | one)
    })
}

/// The symbols macOS shows for modifiers, in the order it shows them.
pub fn modifier_symbols(modifiers: Modifiers) -> String {
    [
        (Modifiers::CONTROL, '⌃'),
        (Modifiers::ALT, '⌥'),
        (Modifiers::SHIFT, '⇧'),
        (Modifiers::SUPER, '⌘'),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.contains(*modifier))
    .map(|(_, symbol)| symbol)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_convert::keycode as kc;

    #[test]
    fn a_chord_is_its_modifiers_and_a_key() {
        let chord = |keycode, modifiers| Ok(Chord { keycode, modifiers });
        assert_eq!(Chord::parse("cmd+t"), chord(kc::ANSI_T, Modifiers::SUPER));
        assert_eq!(Chord::parse(" Cmd + Shift + D "), chord(kc::ANSI_D, Modifiers::SUPER | Modifiers::SHIFT));
        assert_eq!(Chord::parse("ctrl+option+PageUp"), chord(kc::PAGE_UP, Modifiers::CONTROL | Modifiers::ALT));
        assert_eq!(Chord::parse("cmd+="), chord(kc::ANSI_EQUAL, Modifiers::SUPER));
        assert_eq!(Chord::parse("f5"), chord(kc::F5, Modifiers::empty()));
    }

    #[test]
    fn a_chord_that_cannot_be_read_says_why() {
        assert_eq!(Chord::parse("cmd+foo"), Err("unknown key \"foo\"".into()));
        assert_eq!(Chord::parse("cdm+t"), Err("unknown modifier \"cdm\"".into()));
        assert_eq!(Chord::parse("cmd+shift"), Err("unknown key \"shift\"".into()));
        assert_eq!(Chord::parse("cmd++"), Err("unknown modifier \"\"".into()));
    }

    #[test]
    fn symbols_come_in_the_order_macos_uses() {
        assert_eq!(modifier_symbols(Modifiers::SUPER), "⌘");
        assert_eq!(modifier_symbols(Modifiers::SUPER | Modifiers::ALT), "⌥⌘");
        assert_eq!(modifier_symbols(Modifiers::all()), "⌃⌥⇧⌘");
    }
}
