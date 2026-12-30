//! winit 물리 키 → 앱이 쓰는 keycode

use growterm_types::key_convert::keycode;
use winit::keyboard::KeyCode;

pub fn physical_keycode_to_app_keycode(key: KeyCode) -> Option<u16> {
    match key {
        KeyCode::F1 => Some(keycode::F1),
        KeyCode::F2 => Some(keycode::F2),
        KeyCode::F3 => Some(keycode::F3),
        KeyCode::F4 => Some(keycode::F4),
        KeyCode::F5 => Some(keycode::F5),
        KeyCode::F6 => Some(keycode::F6),
        KeyCode::F7 => Some(keycode::F7),
        KeyCode::F8 => Some(keycode::F8),
        KeyCode::F9 => Some(keycode::F9),
        KeyCode::F10 => Some(keycode::F10),
        KeyCode::F11 => Some(keycode::F11),
        KeyCode::F12 => Some(keycode::F12),
        KeyCode::Enter => Some(keycode::RETURN),
        KeyCode::Tab => Some(keycode::TAB),
        KeyCode::Space => Some(keycode::SPACE),
        KeyCode::Backspace => Some(keycode::DELETE),
        KeyCode::Escape => Some(keycode::ESCAPE),
        KeyCode::Delete => Some(keycode::FORWARD_DELETE),
        KeyCode::ArrowUp => Some(keycode::UP_ARROW),
        KeyCode::ArrowDown => Some(keycode::DOWN_ARROW),
        KeyCode::ArrowLeft => Some(keycode::LEFT_ARROW),
        KeyCode::ArrowRight => Some(keycode::RIGHT_ARROW),
        KeyCode::Home => Some(keycode::HOME),
        KeyCode::End => Some(keycode::END),
        KeyCode::PageUp => Some(keycode::PAGE_UP),
        KeyCode::PageDown => Some(keycode::PAGE_DOWN),
        KeyCode::KeyA => Some(keycode::ANSI_A),
        KeyCode::KeyC => Some(keycode::ANSI_C),
        KeyCode::KeyD => Some(keycode::ANSI_D),
        KeyCode::KeyF => Some(keycode::ANSI_F),
        KeyCode::KeyH => Some(keycode::ANSI_H),
        KeyCode::KeyJ => Some(keycode::ANSI_J),
        KeyCode::KeyK => Some(keycode::ANSI_K),
        KeyCode::KeyL => Some(keycode::ANSI_L),
        KeyCode::KeyM => Some(keycode::ANSI_M),
        KeyCode::KeyN => Some(keycode::ANSI_N),
        KeyCode::KeyO => Some(keycode::ANSI_O),
        KeyCode::KeyP => Some(keycode::ANSI_P),
        KeyCode::KeyQ => Some(keycode::ANSI_Q),
        KeyCode::KeyR => Some(keycode::ANSI_R),
        KeyCode::KeyT => Some(keycode::ANSI_T),
        KeyCode::KeyU => Some(keycode::ANSI_U),
        KeyCode::KeyV => Some(keycode::ANSI_V),
        KeyCode::KeyW => Some(keycode::ANSI_W),
        KeyCode::KeyY => Some(keycode::ANSI_Y),
        KeyCode::Digit1 => Some(keycode::ANSI_1),
        KeyCode::Digit2 => Some(keycode::ANSI_2),
        KeyCode::Digit3 => Some(keycode::ANSI_3),
        KeyCode::Digit4 => Some(keycode::ANSI_4),
        KeyCode::Digit5 => Some(keycode::ANSI_5),
        KeyCode::Digit6 => Some(keycode::ANSI_6),
        KeyCode::Digit7 => Some(keycode::ANSI_7),
        KeyCode::Digit8 => Some(keycode::ANSI_8),
        KeyCode::Digit9 => Some(keycode::ANSI_9),
        KeyCode::Equal => Some(keycode::ANSI_EQUAL),
        KeyCode::Minus => Some(keycode::ANSI_MINUS),
        KeyCode::BracketLeft => Some(keycode::ANSI_LEFT_BRACKET),
        KeyCode::BracketRight => Some(keycode::ANSI_RIGHT_BRACKET),
        KeyCode::Backquote => Some(keycode::ANSI_GRAVE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_winit_letters_to_existing_app_keycodes() {
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::KeyJ),
            Some(keycode::ANSI_J)
        );
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::KeyK),
            Some(keycode::ANSI_K)
        );
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::KeyC),
            Some(keycode::ANSI_C)
        );
    }

    #[test]
    fn maps_winit_navigation_keys_to_existing_app_keycodes() {
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::Enter),
            Some(keycode::RETURN)
        );
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::ArrowUp),
            Some(keycode::UP_ARROW)
        );
        assert_eq!(
            physical_keycode_to_app_keycode(KeyCode::PageDown),
            Some(keycode::PAGE_DOWN)
        );
    }
}
