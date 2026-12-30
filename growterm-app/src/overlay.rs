use std::time::{Duration, Instant};

use crate::frame::FrameView;

const SCROLLBAR_DURATION: Duration = Duration::from_millis(1500);
pub const FLASH_DURATION: Duration = Duration::from_millis(150);

/// 본문 위에 잠깐 덧그리는 것: 스크롤바, 복사한 줄의 깜빡임, 링크 밑줄.
/// 시각은 호출하는 쪽이 준다.
#[derive(Default)]
pub struct Overlay {
    scrollbar_until: Option<Instant>,
    /// 화면 줄의 처음과 끝, 깜빡임이 끝나는 시각.
    flash: Option<(u16, u16, Instant)>,
    /// (절대 줄, 시작 칸, 끝 칸). 여러 줄에 걸친 링크는 줄마다 하나씩이다.
    underlined: Vec<(u32, u16, u16)>,
}

impl Overlay {
    pub fn show_scrollbar(&mut self, now: Instant) {
        self.scrollbar_until = Some(now + SCROLLBAR_DURATION);
    }

    fn scrollbar_visible(&self, now: Instant) -> bool {
        self.scrollbar_until.is_some_and(|until| now < until)
    }

    pub fn flash_rows(&mut self, first: u16, last: u16, now: Instant) {
        self.flash = Some((first, last, now + FLASH_DURATION));
    }

    fn flashing_rows(&self, now: Instant) -> Option<(u16, u16)> {
        self.flash.filter(|&(_, _, until)| now < until).map(|(first, last, _)| (first, last))
    }

    /// 밑줄 그을 곳을 바꾼다. 전과 달라졌으면 true.
    pub fn underline(&mut self, ranges: Vec<(u32, u16, u16)>) -> bool {
        let changed = self.underlined != ranges;
        self.underlined = ranges;
        changed
    }

    pub fn underlined(&self) -> &[(u32, u16, u16)] {
        &self.underlined
    }

    /// 지금 보일 것을 화면에 담는다.
    pub fn show_on<'a>(&'a self, view: &mut FrameView<'a>, now: Instant) {
        if self.scrollbar_visible(now) {
            view.show_scrollbar();
        }
        view.flashing_rows = self.flashing_rows(now);
        view.underlined = &self.underlined;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::tests::{hundred_lines, tabs_showing, view};

    #[test]
    fn nothing_is_shown_at_first() {
        let overlay = Overlay::default();
        let now = Instant::now();
        assert!(!overlay.scrollbar_visible(now));
        assert_eq!(overlay.flashing_rows(now), None);
        assert!(overlay.underlined().is_empty());
    }

    #[test]
    fn the_scrollbar_hides_after_a_while() {
        let mut overlay = Overlay::default();
        let now = Instant::now();
        overlay.show_scrollbar(now);
        assert!(overlay.scrollbar_visible(now));
        assert!(overlay.scrollbar_visible(now + Duration::from_millis(1499)));
        assert!(!overlay.scrollbar_visible(now + Duration::from_millis(1500)));
    }

    #[test]
    fn scrolling_again_keeps_the_scrollbar_longer() {
        let mut overlay = Overlay::default();
        let now = Instant::now();
        overlay.show_scrollbar(now);
        overlay.show_scrollbar(now + Duration::from_millis(1000));
        assert!(overlay.scrollbar_visible(now + Duration::from_millis(2499)));
        assert!(!overlay.scrollbar_visible(now + Duration::from_millis(2500)));
    }

    #[test]
    fn copied_rows_flash_briefly() {
        let mut overlay = Overlay::default();
        let now = Instant::now();
        overlay.flash_rows(3, 5, now);
        assert_eq!(overlay.flashing_rows(now + Duration::from_millis(149)), Some((3, 5)));
        assert_eq!(overlay.flashing_rows(now + FLASH_DURATION), None);
    }

    #[test]
    fn underline_tells_whether_it_changed() {
        let mut overlay = Overlay::default();
        assert!(!overlay.underline(vec![]));
        assert!(overlay.underline(vec![(7, 2, 9)]));
        assert_eq!(overlay.underlined(), &[(7, 2, 9)]);
        assert!(!overlay.underline(vec![(7, 2, 9)]));
        assert!(overlay.underline(vec![]));
        assert!(overlay.underlined().is_empty());
    }

    #[test]
    fn a_frame_shows_what_has_not_ended_yet() {
        let tabs = tabs_showing(1, &hundred_lines());
        let now = Instant::now();
        let mut overlay = Overlay::default();
        overlay.show_scrollbar(now);
        overlay.flash_rows(3, 5, now);
        overlay.underline(vec![(7, 2, 9)]);

        let mut during = view(&tabs, "");
        overlay.show_on(&mut during, now);
        assert!(during.scrollbar().is_some());
        assert_eq!(during.flashing_rows, Some((3, 5)));
        assert_eq!(during.underlined, &[(7, 2, 9)]);

        let mut after = view(&tabs, "");
        overlay.show_on(&mut after, now + Duration::from_secs(2));
        assert_eq!(after.scrollbar(), None);
        assert_eq!(after.flashing_rows, None);
        assert_eq!(after.underlined, &[(7, 2, 9)]);
    }
}
