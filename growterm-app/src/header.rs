use growterm_grid::Grid;

use crate::tab::{slides_under_title_bar, TabManager};

/// 본문 위의 제목 줄과 탭 바: 투명한지, 본문이 어디서 시작하는지.
/// 위치와 높이는 모두 물리 픽셀이다.
pub struct Header {
    transparent: bool,
    opacity: f32,
    title_height: f32,
}

impl Header {
    pub fn new(transparent: bool, opacity: f32) -> Self {
        Self { transparent, opacity, title_height: 0.0 }
    }

    pub fn set_transparent(&mut self, transparent: bool) {
        self.transparent = transparent;
    }

    pub fn transparent(&self) -> bool {
        self.transparent
    }

    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity;
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn set_title_height(&mut self, height: f32) {
        self.title_height = height;
    }

    /// 본문을 덮는 제목 줄의 높이. 투명할 때만 덮는다.
    pub fn covering_height(&self) -> f32 {
        if self.transparent { self.title_height } else { 0.0 }
    }

    /// 본문의 첫 줄이 시작하는 위치. 꽉 찬 화면은 투명한 제목 줄 밑까지 올라간다.
    pub fn content_top(&self, tabs: &TabManager, tab_bar_height: f32, grid: &Grid) -> f32 {
        tabs.mouse_y_offset(tab_bar_height, self.covering_height(), slides_under_title_bar(grid))
    }

    /// 제목 줄과 탭 바가 끝나는 위치. 본문이 그 밑으로 올라가도 그대로다.
    pub fn bottom(&self, tabs: &TabManager, tab_bar_height: f32) -> f32 {
        tabs.mouse_y_offset(tab_bar_height, self.covering_height(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab::tests::dummy_tab;

    const TITLE_H: f32 = 56.0;
    const TAB_BAR_H: f32 = 38.0;

    fn header(transparent: bool) -> Header {
        let mut header = Header::new(transparent, 0.8);
        header.set_title_height(TITLE_H);
        header
    }

    fn tabs(count: usize) -> TabManager {
        let mut tabs = TabManager::new();
        for _ in 0..count {
            tabs.add_tab(dummy_tab());
        }
        tabs
    }

    /// 지나간 줄이 있고 화면이 꽉 찬 격자.
    fn full_grid() -> Grid {
        let mut grid = Grid::new(20, 4);
        for cmd in growterm_vt_parser::VtParser::new().parse(b"1\r\n2\r\n3\r\n4\r\n5\r\n6") {
            grid.apply(&cmd);
        }
        grid
    }

    #[test]
    fn only_a_transparent_title_bar_covers_the_content() {
        assert_eq!(header(false).covering_height(), 0.0);
        assert_eq!(header(true).covering_height(), TITLE_H);
    }

    #[test]
    fn the_title_height_survives_switching_modes() {
        let mut header = header(true);
        header.set_transparent(false);
        assert!(!header.transparent());
        assert_eq!(header.covering_height(), 0.0);
        header.set_transparent(true);
        assert!(header.transparent());
        assert_eq!(header.covering_height(), TITLE_H);
    }

    #[test]
    fn content_starts_below_the_bars() {
        let grid = Grid::new(20, 4);
        assert_eq!(header(false).content_top(&tabs(1), TAB_BAR_H, &grid), 0.0);
        assert_eq!(header(false).content_top(&tabs(2), TAB_BAR_H, &grid), TAB_BAR_H);
        assert_eq!(header(true).content_top(&tabs(1), TAB_BAR_H, &grid), TITLE_H);
        assert_eq!(header(true).content_top(&tabs(2), TAB_BAR_H, &grid), TITLE_H + TAB_BAR_H);
    }

    #[test]
    fn a_full_screen_runs_up_under_the_transparent_title_bar() {
        let grid = full_grid();
        assert_eq!(header(true).content_top(&tabs(1), TAB_BAR_H, &grid), 0.0);
        assert_eq!(header(true).content_top(&tabs(2), TAB_BAR_H, &grid), TAB_BAR_H);
        assert_eq!(header(false).content_top(&tabs(2), TAB_BAR_H, &grid), TAB_BAR_H);
    }

    #[test]
    fn the_bars_reach_as_far_down_whatever_the_screen_holds() {
        assert_eq!(header(false).bottom(&tabs(1), TAB_BAR_H), 0.0);
        assert_eq!(header(true).bottom(&tabs(1), TAB_BAR_H), TITLE_H);
        assert_eq!(header(true).bottom(&tabs(2), TAB_BAR_H), TITLE_H + TAB_BAR_H);
    }

    #[test]
    fn opacity_follows_the_settings() {
        let mut header = header(true);
        assert_eq!(header.opacity(), 0.8);
        header.set_opacity(0.3);
        assert_eq!(header.opacity(), 0.3);
    }
}
