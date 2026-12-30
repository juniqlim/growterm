//! Which key does what. Running the action is up to the event loop.

use crate::platform::key_convert::keycode as kc;
use crate::platform::{KeyEventType, Modifiers};

/// What a Cmd shortcut asks for. On Linux the platform crate maps its own
/// combinations onto the same Cmd ones before they get here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NewWindow,
    /// Move the active tab to a window of its own.
    DetachTab,
    /// Spread the tabs over tiled windows.
    SplitTabs,
    /// Bring the tabs of every window into this one.
    GatherTabs,
    NewTab,
    CloseTab,
    NextWindow,
    PrevWindow,
    NextTab,
    PrevTab,
    /// Counted from zero.
    SelectTab(usize),
    /// Counted from zero.
    SelectWindow(usize),
    PageUp,
    PageDown,
    ScrollToTop,
    ScrollToBottom,
    CopyInputLine,
    ToggleCopyMode,
    Copy,
    Paste,
    Search,
    ZoomIn,
    ZoomOut,
}

impl Action {
    /// Whether holding the key down keeps running the action.
    fn repeats(self) -> bool {
        !matches!(self, Action::SplitTabs | Action::GatherTabs)
    }
}

/// The action for a key pressed together with Cmd, if it has one.
pub fn action_for(keycode: u16, modifiers: Modifiers, event_type: KeyEventType) -> Option<Action> {
    let action = lookup(keycode, modifiers)?;
    match event_type {
        KeyEventType::Press => Some(action),
        KeyEventType::Repeat => Some(action).filter(|a| a.repeats()),
        KeyEventType::Release => None,
    }
}

fn lookup(keycode: u16, modifiers: Modifiers) -> Option<Action> {
    let shift = modifiers.contains(Modifiers::SHIFT);
    if let Some(index) = digit_index(keycode) {
        return Some(if modifiers.contains(Modifiers::ALT) {
            Action::SelectWindow(index)
        } else {
            Action::SelectTab(index)
        });
    }
    // Cmd+Shift+R, Cmd+P and Cmd+Q are menu items and never reach this.
    Some(match keycode {
        kc::ANSI_N if shift => Action::DetachTab,
        kc::ANSI_N => Action::NewWindow,
        kc::ANSI_D if shift => Action::SplitTabs,
        kc::ANSI_M if shift => Action::GatherTabs,
        kc::ANSI_T => Action::NewTab,
        kc::ANSI_W => Action::CloseTab,
        kc::ANSI_GRAVE if shift => Action::PrevWindow,
        kc::ANSI_GRAVE => Action::NextWindow,
        kc::ANSI_LEFT_BRACKET if shift => Action::PrevTab,
        kc::ANSI_RIGHT_BRACKET if shift => Action::NextTab,
        kc::PAGE_UP => Action::PageUp,
        kc::PAGE_DOWN => Action::PageDown,
        kc::HOME => Action::ScrollToTop,
        kc::END => Action::ScrollToBottom,
        kc::ANSI_A => Action::CopyInputLine,
        kc::ANSI_C if shift => Action::ToggleCopyMode,
        kc::ANSI_C => Action::Copy,
        kc::ANSI_V => Action::Paste,
        kc::ANSI_F => Action::Search,
        kc::ANSI_EQUAL => Action::ZoomIn,
        kc::ANSI_MINUS => Action::ZoomOut,
        _ => return None,
    })
}

/// 0 for the 1 key, up to 8 for the 9 key.
fn digit_index(keycode: u16) -> Option<usize> {
    const DIGITS: [u16; 9] = [
        kc::ANSI_1, kc::ANSI_2, kc::ANSI_3, kc::ANSI_4, kc::ANSI_5,
        kc::ANSI_6, kc::ANSI_7, kc::ANSI_8, kc::ANSI_9,
    ];
    DIGITS.iter().position(|&digit| digit == keycode)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: Modifiers = Modifiers::SUPER;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;

    fn press(keycode: u16, modifiers: Modifiers) -> Option<Action> {
        action_for(keycode, CMD | modifiers, KeyEventType::Press)
    }

    #[test]
    fn plain_cmd_keys() {
        let none = Modifiers::empty();
        for (keycode, action) in [
            (kc::ANSI_N, Action::NewWindow),
            (kc::ANSI_T, Action::NewTab),
            (kc::ANSI_W, Action::CloseTab),
            (kc::ANSI_GRAVE, Action::NextWindow),
            (kc::PAGE_UP, Action::PageUp),
            (kc::PAGE_DOWN, Action::PageDown),
            (kc::HOME, Action::ScrollToTop),
            (kc::END, Action::ScrollToBottom),
            (kc::ANSI_A, Action::CopyInputLine),
            (kc::ANSI_C, Action::Copy),
            (kc::ANSI_V, Action::Paste),
            (kc::ANSI_F, Action::Search),
            (kc::ANSI_EQUAL, Action::ZoomIn),
            (kc::ANSI_MINUS, Action::ZoomOut),
        ] {
            assert_eq!(press(keycode, none), Some(action));
        }
    }

    #[test]
    fn shift_gives_a_key_its_other_action() {
        for (keycode, action) in [
            (kc::ANSI_N, Action::DetachTab),
            (kc::ANSI_D, Action::SplitTabs),
            (kc::ANSI_M, Action::GatherTabs),
            (kc::ANSI_GRAVE, Action::PrevWindow),
            (kc::ANSI_LEFT_BRACKET, Action::PrevTab),
            (kc::ANSI_RIGHT_BRACKET, Action::NextTab),
            (kc::ANSI_C, Action::ToggleCopyMode),
        ] {
            assert_eq!(press(keycode, SHIFT), Some(action));
        }
    }

    #[test]
    fn keys_that_need_shift_do_nothing_without_it() {
        for keycode in [kc::ANSI_D, kc::ANSI_M, kc::ANSI_LEFT_BRACKET, kc::ANSI_RIGHT_BRACKET] {
            assert_eq!(press(keycode, Modifiers::empty()), None);
        }
    }

    #[test]
    fn numbers_pick_a_tab_and_with_option_a_window() {
        assert_eq!(press(kc::ANSI_1, Modifiers::empty()), Some(Action::SelectTab(0)));
        assert_eq!(press(kc::ANSI_9, Modifiers::empty()), Some(Action::SelectTab(8)));
        assert_eq!(press(kc::ANSI_3, ALT), Some(Action::SelectWindow(2)));
    }

    #[test]
    fn holding_the_key_does_not_split_or_gather_again() {
        let held = |keycode| action_for(keycode, CMD | SHIFT, KeyEventType::Repeat);
        assert_eq!(held(kc::ANSI_D), None);
        assert_eq!(held(kc::ANSI_M), None);
        assert_eq!(held(kc::ANSI_RIGHT_BRACKET), Some(Action::NextTab));
    }

    #[test]
    fn letting_go_of_a_key_does_nothing() {
        assert_eq!(action_for(kc::ANSI_T, CMD, KeyEventType::Release), None);
    }
}
