//! 테스트가 실제 마우스와 키보드 없이 앱을 움직이는 장치.
//!
//! `GROWTERM_TEST_EVENTS` 파일에 한 줄씩 덧붙이면 창이 보낸 이벤트와 같은 통로로
//! 들어가고, `GROWTERM_TEST_STATE` 파일에 그 결과가 적힌다. 둘 다 처음 뜬 창에만
//! 붙으며, 환경 변수가 없으면 아무 일도 하지 않는다.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use growterm_types::KeyEventType;

use crate::platform::{AppEvent, Modifiers};

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// 창의 이벤트에 테스트가 쓴 이벤트를 섞는다.
pub fn attach(window_events: mpsc::Receiver<AppEvent>) -> mpsc::Receiver<AppEvent> {
    static TAKEN: AtomicBool = AtomicBool::new(false);
    let Some(path) = path_for_first_window("GROWTERM_TEST_EVENTS", &TAKEN) else {
        return window_events;
    };
    let (tx, merged) = mpsc::channel();
    let from_test = tx.clone();
    std::thread::spawn(move || {
        for event in window_events {
            if tx.send(event).is_err() {
                return;
            }
        }
    });
    std::thread::spawn(move || {
        let mut read = 0;
        loop {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for line in take_new_lines(&text, &mut read) {
                let Some(event) = parse_event(line) else {
                    eprintln!("growterm: bad test event: {line}");
                    continue;
                };
                if from_test.send(event).is_err() {
                    return;
                }
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    });
    merged
}

/// 이 창의 상태를 적을 파일.
pub fn state_path() -> Option<PathBuf> {
    static TAKEN: AtomicBool = AtomicBool::new(false);
    path_for_first_window("GROWTERM_TEST_STATE", &TAKEN)
}

fn path_for_first_window(variable: &str, taken: &AtomicBool) -> Option<PathBuf> {
    let path = std::env::var_os(variable).filter(|p| !p.is_empty())?;
    (!taken.swap(true, Ordering::Relaxed)).then(|| path.into())
}

/// `read` 바이트 뒤에 새로 온 줄. 아직 줄바꿈이 없는 줄은 다음에 읽는다.
fn take_new_lines<'a>(text: &'a str, read: &mut usize) -> Vec<&'a str> {
    let new = text.get(*read..).unwrap_or_default();
    let whole = &new[..new.rfind('\n').map_or(0, |end| end + 1)];
    *read += whole.len();
    whole.lines().filter(|line| !line.trim().is_empty()).collect()
}

/// `down 100 200 shift`, `resize 800 600`, `key 17 cmd` 같은 한 줄.
fn parse_event(line: &str) -> Option<AppEvent> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, args) = words.split_first()?;
    let number = |i: usize| args.get(i)?.parse::<f64>().ok();
    let held = |from: usize| {
        args.get(from..)?.iter().try_fold(Modifiers::empty(), |held, word| {
            Some(held | match *word {
                "shift" => Modifiers::SHIFT,
                "ctrl" => Modifiers::CONTROL,
                "alt" => Modifiers::ALT,
                "cmd" => Modifiers::SUPER,
                _ => return None,
            })
        })
    };
    match (*name, args.len()) {
        ("down", 2..) => Some(AppEvent::MouseDown(number(0)?, number(1)?, held(2)?)),
        ("move", 2..) => Some(AppEvent::MouseMoved(number(0)?, number(1)?, held(2)?)),
        ("drag", 2) => Some(AppEvent::MouseDragged(number(0)?, number(1)?)),
        ("up", 2) => Some(AppEvent::MouseUp(number(0)?, number(1)?)),
        ("scroll", 1) => Some(AppEvent::ScrollWheel(number(0)?)),
        ("resize", 2) => Some(AppEvent::Resize(args[0].parse().ok()?, args[1].parse().ok()?)),
        ("close", 0) => Some(AppEvent::CloseRequested),
        ("key", 1..) => Some(AppEvent::KeyInput {
            keycode: args[0].parse().ok()?,
            characters: None,
            modifiers: held(1)?,
            event_type: KeyEventType::Press,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> String {
        format!("{:?}", parse_event(line))
    }

    #[test]
    fn mouse_lines_become_mouse_events() {
        let shift = Modifiers::SHIFT;
        assert_eq!(parsed("down 10 20.5 shift"), format!("{:?}", Some(AppEvent::MouseDown(10.0, 20.5, shift))));
        assert_eq!(parsed("move 1 2"), format!("{:?}", Some(AppEvent::MouseMoved(1.0, 2.0, Modifiers::empty()))));
        assert_eq!(parsed("drag 3 4"), format!("{:?}", Some(AppEvent::MouseDragged(3.0, 4.0))));
        assert_eq!(parsed("up 5 6"), format!("{:?}", Some(AppEvent::MouseUp(5.0, 6.0))));
        assert_eq!(parsed("scroll -40"), format!("{:?}", Some(AppEvent::ScrollWheel(-40.0))));
    }

    #[test]
    fn a_window_size_and_a_key_with_modifiers_are_understood() {
        assert_eq!(parsed("close"), format!("{:?}", Some(AppEvent::CloseRequested)));
        assert_eq!(parsed("resize 800 600"), format!("{:?}", Some(AppEvent::Resize(800, 600))));
        let key = AppEvent::KeyInput {
            keycode: 17,
            characters: None,
            modifiers: Modifiers::SUPER | Modifiers::SHIFT,
            event_type: KeyEventType::Press,
        };
        assert_eq!(parsed("key 17 cmd shift"), format!("{:?}", Some(key)));
    }

    #[test]
    fn a_line_that_makes_no_sense_is_refused() {
        for line in ["", "jump 1 2", "down 1", "down a b", "down 1 2 hyper", "resize -1 5", "up 1 2 3"] {
            assert!(parse_event(line).is_none(), "{line}");
        }
    }

    #[test]
    fn each_line_is_taken_once_and_only_when_it_is_whole() {
        let mut read = 0;
        assert_eq!(take_new_lines("up 1 2\nup 3", &mut read), ["up 1 2"]);
        assert_eq!(take_new_lines("up 1 2\nup 3 4\n", &mut read), ["up 3 4"]);
        assert!(take_new_lines("up 1 2\nup 3 4\n", &mut read).is_empty());
    }
}
