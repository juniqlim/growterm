use growterm_gpu_draw::{GpuDrawer, TabBarInfo};
use growterm_types::{CellFlags, RenderCommand, Rgb};

use crate::lock::LockRecover;
use crate::pointer::Layout;
use crate::selection::Selection;

const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };
const MATCH_BG: Rgb = Rgb { r: 100, g: 100, b: 0 };
const CURRENT_MATCH_BG: Rgb = Rgb { r: 200, g: 120, b: 0 };
const SEARCH_BAR_BG: Rgb = Rgb { r: 40, g: 40, b: 40 };
const SEARCH_BAR_FG: Rgb = Rgb { r: 200, g: 200, b: 200 };

/// 스크롤백까지 센 줄, 시작 칸, 끝 칸(포함하지 않음).
type Range = (u32, u16, u16);

/// 맨 아랫줄에 보일 검색 상태.
pub struct SearchBar<'a> {
    pub query: &'a str,
    pub count: usize,
    pub current: usize,
}

impl SearchBar<'_> {
    fn text(&self) -> String {
        if self.count > 0 {
            format!("/{} [{}/{}]", self.query, self.current + 1, self.count)
        } else if self.query.is_empty() {
            "/".to_string()
        } else {
            format!("/{} [no match]", self.query)
        }
    }
}

/// 화면 한 장에 필요한 값. 탭에서 읽는 것은 `new`가 채우고, 나머지는 그 값을 아는
/// 타입이 `show_on`에서 스스로 담는다.
pub struct FrameView<'a> {
    /// 글자, 커서, 선택 영역, 조합 중인 글자. 아직 꾸미기 전이다.
    commands: Vec<RenderCommand>,
    /// 맨 윗줄이 스크롤백까지 세어 몇 번째 줄인지.
    first_row: u32,
    rows: u16,

    transparent: bool,
    opacity: f32,
    title_height: f32,
    content_top: f32,

    /// 스크롤바 손잡이의 위치와 높이. 전체에 대한 비율이다.
    thumb: Option<(f32, f32)>,
    scrollbar_shown: bool,
    pub tab_bar: Option<TabBarInfo>,
    pub underlined: &'a [Range],
    pub flashing_rows: Option<(u16, u16)>,
    pub search_matches: Vec<Range>,
    pub current_match: Option<Range>,
    pub search_bar: Option<SearchBar<'a>>,
    pub is_break: bool,
    pub break_text: Option<Vec<String>>,
    pub unfocused_tint: [f32; 4],
}

impl<'a> FrameView<'a> {
    /// 활성 탭의 지금 모습. 탭이 없으면 보일 것도 없다.
    pub fn new(layout: &Layout, selection: &Selection, preedit: &str) -> Option<Self> {
        let state = layout.tabs.active_tab()?.terminal.lock_recover();
        let grid = &state.grid;
        let scrolled = grid.scroll_offset() > 0;
        let first_row = grid.scrollback_len().saturating_sub(grid.scroll_offset());
        let total = (grid.scrollback_len() + grid.cells().len()) as f32;
        let cursor = (!scrolled).then(|| grid.cursor_pos());
        // 글자를 복사하지 않으려고 탭을 잡고 있는 동안 그릴 목록까지 만든다.
        let cells = grid.visible_cells();
        let rows = cells.len() as u16;
        let commands = growterm_render_cmd::generate_with_offset(
            &cells,
            cursor.filter(|_| grid.cursor_visible()),
            (!scrolled && !preedit.is_empty()).then_some(preedit),
            selection.screen_normalized(first_row as u32, rows),
            0,
            state.palette,
            None,
            cursor,
        );
        let mut view = Self {
            commands,
            first_row: first_row as u32,
            rows,
            transparent: layout.header.transparent(),
            opacity: layout.header.opacity(),
            title_height: layout.header.covering_height(),
            content_top: layout.header.content_top(layout.tabs, layout.tab_bar_height, grid),
            thumb: (grid.scrollback_len() > 0)
                .then(|| (first_row as f32 / total, grid.cells().len() as f32 / total)),
            scrollbar_shown: false,
            tab_bar: None,
            underlined: &[],
            flashing_rows: None,
            search_matches: Vec::new(),
            current_match: None,
            search_bar: None,
            is_break: false,
            break_text: None,
            unfocused_tint: [0.0; 4],
        };
        drop(state);
        if layout.tabs.show_tab_bar() {
            let info = layout.tabs.tab_bar_info();
            view.tab_bar = Some(TabBarInfo {
                titles: info.titles,
                active_index: info.active_index,
                dragging_index: None,
                hover: None,
            });
        }
        Some(view)
    }

    pub fn show_scrollbar(&mut self) {
        self.scrollbar_shown = true;
    }

    /// 보일 스크롤바. 지나간 줄이 없으면 보이라고 해도 없다.
    pub fn scrollbar(&self) -> Option<(f32, f32)> {
        self.thumb.filter(|_| self.scrollbar_shown)
    }

    /// 그릴 목록을 꾸며서 꺼낸다. 한 번 꺼내면 비므로 한 장에 한 번만 부른다.
    fn take_commands(&mut self) -> Vec<RenderCommand> {
        let mut commands = std::mem::take(&mut self.commands);
        decorate(&mut commands, self);
        commands
    }

    /// 범위에 든 글자의 모양을 바꾼다. 화면 밖의 줄은 건너뛴다.
    fn restyle(&self, commands: &mut [RenderCommand], range: Range, style: impl Fn(&mut RenderCommand)) {
        let (abs_row, start, end) = range;
        let Some(row) = abs_row.checked_sub(self.first_row) else { return };
        if row >= self.rows as u32 {
            return;
        }
        for cmd in commands {
            if cmd.row as u32 == row && (start..end).contains(&cmd.col) {
                style(cmd);
            }
        }
    }
}

/// 밑줄, 깜빡임, 검색 표시를 글자에 입힌다. 나중에 입힌 것이 앞의 것을 덮는다.
fn decorate(commands: &mut [RenderCommand], view: &FrameView) {
    for &range in view.underlined {
        view.restyle(commands, range, |cmd| cmd.flags |= CellFlags::UNDERLINE);
    }
    if let Some((first, last)) = view.flashing_rows {
        for cmd in commands.iter_mut().filter(|cmd| (first..=last).contains(&cmd.row)) {
            std::mem::swap(&mut cmd.fg, &mut cmd.bg);
        }
    }
    for &range in &view.search_matches {
        view.restyle(commands, range, |cmd| (cmd.fg, cmd.bg) = (WHITE, MATCH_BG));
    }
    if let Some(range) = view.current_match {
        view.restyle(commands, range, |cmd| (cmd.fg, cmd.bg) = (WHITE, CURRENT_MATCH_BG));
    }
    if let Some(bar) = &view.search_bar {
        write_search_bar(commands, view.rows.saturating_sub(1), &bar.text());
    }
}

fn write_search_bar(commands: &mut [RenderCommand], row: u16, text: &str) {
    for cmd in commands.iter_mut().filter(|cmd| cmd.row == row) {
        cmd.character = ' ';
        (cmd.fg, cmd.bg) = (SEARCH_BAR_FG, SEARCH_BAR_BG);
    }
    for (col, c) in text.chars().enumerate() {
        if let Some(cmd) = commands.iter_mut().find(|cmd| cmd.row == row && cmd.col == col as u16) {
            cmd.character = c;
            cmd.fg = WHITE;
        }
    }
}

/// 화면 한 장을 그린다.
pub fn paint(drawer: &mut GpuDrawer, mut view: FrameView) {
    let commands = view.take_commands();
    drawer.draw(
        &commands,
        view.scrollbar(),
        view.tab_bar.as_ref(),
        view.is_break,
        view.break_text.as_deref(),
        view.transparent,
        view.content_top,
        view.title_height,
        view.opacity,
        view.unfocused_tint,
    );
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::header::Header;
    use crate::tab::tests::dummy_tab;
    use crate::tab::TabManager;
    use growterm_render_cmd::TerminalPalette;

    const TAB_BAR_H: f32 = 30.0;

    pub(crate) fn tabs_showing(count: usize, output: &[u8]) -> TabManager {
        let mut tabs = TabManager::new();
        for _ in 0..count {
            tabs.add_tab(dummy_tab());
        }
        let mut state = tabs.active_tab().unwrap().terminal.lock_recover();
        for cmd in growterm_vt_parser::VtParser::new().parse(output) {
            state.grid.apply(&cmd);
        }
        drop(state);
        tabs
    }

    pub(crate) fn view<'a>(tabs: &TabManager, preedit: &'a str) -> FrameView<'a> {
        let header = Header::new(false, 1.0);
        let layout = Layout { tabs, header: &header, screen_width: 800.0, tab_bar_height: TAB_BAR_H };
        FrameView::new(&layout, &Selection::default(), preedit).unwrap()
    }

    /// 0부터 99까지 한 줄에 하나씩. 화면은 24줄이고 맨 위는 76이다.
    pub(crate) fn hundred_lines() -> Vec<u8> {
        (0..100).map(|n| n.to_string()).collect::<Vec<_>>().join("\r\n").into_bytes()
    }

    fn at(commands: &[RenderCommand], row: u16, col: u16) -> &RenderCommand {
        commands.iter().find(|c| (c.row, c.col) == (row, col)).unwrap()
    }

    fn row_text(commands: &[RenderCommand], row: u16) -> String {
        let mut cells: Vec<_> = commands.iter().filter(|c| c.row == row).collect();
        cells.sort_by_key(|c| c.col);
        cells.iter().map(|c| c.character).collect::<String>().trim_end().to_string()
    }

    #[test]
    fn there_is_nothing_to_show_without_a_tab() {
        let tabs = TabManager::new();
        let header = Header::new(false, 1.0);
        let layout = Layout { tabs: &tabs, header: &header, screen_width: 800.0, tab_bar_height: TAB_BAR_H };
        assert!(FrameView::new(&layout, &Selection::default(), "").is_none());
    }

    #[test]
    fn the_cursor_shows_only_when_the_program_wants_it() {
        let colors_at_cursor = |output: &[u8]| {
            let commands = view(&tabs_showing(1, output), "").take_commands();
            let cursor = at(&commands, 0, 2);
            (cursor.fg, cursor.bg)
        };
        let TerminalPalette { default_fg, default_bg } = TerminalPalette::DEFAULT;
        assert_eq!(colors_at_cursor(b"ab"), (default_bg, default_fg));
        assert_eq!(colors_at_cursor(b"ab\x1b[?25l"), (default_fg, default_bg));
    }

    #[test]
    fn scrolling_back_hides_the_cursor_and_the_text_being_composed() {
        let tabs = tabs_showing(1, &hundred_lines());
        let bottom = view(&tabs, "한").take_commands();
        assert!(bottom.iter().any(|c| c.character == '한' && (c.row, c.col) == (23, 2)));

        tabs.active_tab().unwrap().terminal.lock_recover().grid.set_scroll_offset(10);
        let back = view(&tabs, "한").take_commands();
        assert_eq!(row_text(&back, 0), "66");
        assert_eq!(row_text(&back, 23), "89");
        assert!(back.iter().all(|c| c.bg == TerminalPalette::DEFAULT.default_bg));
    }

    #[test]
    fn the_scrollbar_tells_where_the_screen_is() {
        let scrollbar = |tabs: &TabManager| {
            let mut view = view(tabs, "");
            view.show_scrollbar();
            view.scrollbar()
        };
        assert_eq!(scrollbar(&tabs_showing(1, b"ab")), None);

        let tabs = tabs_showing(1, &hundred_lines());
        assert_eq!(scrollbar(&tabs), Some((0.76, 0.24)));
        tabs.active_tab().unwrap().terminal.lock_recover().grid.set_scroll_offset(76);
        assert_eq!(scrollbar(&tabs), Some((0.0, 0.24)));
    }

    #[test]
    fn the_scrollbar_stays_hidden_until_asked_for() {
        assert_eq!(view(&tabs_showing(1, &hundred_lines()), "").scrollbar(), None);
    }

    #[test]
    fn the_tab_bar_shows_from_the_second_tab() {
        let one = view(&tabs_showing(1, b""), "");
        assert!(one.tab_bar.is_none());
        assert_eq!(one.content_top, 0.0);
        let two = view(&tabs_showing(2, b""), "");
        assert_eq!(two.tab_bar.unwrap().active_index, 1);
        assert_eq!(two.content_top, TAB_BAR_H);
    }

    #[test]
    fn a_link_is_underlined_where_it_is_on_the_screen() {
        let tabs = tabs_showing(1, &hundred_lines());
        let mut view = view(&tabs, "");
        // 화면 밖에 있는 줄은 건너뛴다.
        view.underlined = &[(78, 0, 1), (75, 0, 2), (100, 0, 2)];
        let commands = view.take_commands();
        let underlined: Vec<_> = commands
            .iter()
            .filter(|c| c.flags.contains(CellFlags::UNDERLINE))
            .map(|c| (c.row, c.col))
            .collect();
        assert_eq!(underlined, [(2, 0)]);
    }

    #[test]
    fn copied_rows_swap_their_colors() {
        let tabs = tabs_showing(1, b"a\r\nb\r\nc\r\nd");
        let plain = view(&tabs, "").take_commands();
        let mut view = view(&tabs, "");
        view.flashing_rows = Some((1, 2));
        let flashing = view.take_commands();
        for row in 0..4 {
            let (before, after) = (at(&plain, row, 0), at(&flashing, row, 0));
            if row == 1 || row == 2 {
                assert_eq!((after.fg, after.bg), (before.bg, before.fg));
            } else {
                assert_eq!((after.fg, after.bg), (before.fg, before.bg));
            }
        }
    }

    #[test]
    fn the_current_match_stands_out_from_the_others() {
        let tabs = tabs_showing(1, b"foo foo\r\nx");
        let mut view = view(&tabs, "");
        view.search_matches = vec![(0, 0, 3), (0, 4, 7)];
        view.current_match = Some((0, 4, 7));
        let commands = view.take_commands();
        assert_eq!(at(&commands, 0, 2).bg, MATCH_BG);
        assert_eq!(at(&commands, 0, 4).bg, CURRENT_MATCH_BG);
        assert_eq!(at(&commands, 0, 6).fg, WHITE);
        assert_ne!(at(&commands, 0, 3).bg, MATCH_BG);
        assert_ne!(at(&commands, 1, 0).bg, MATCH_BG);
    }

    #[test]
    fn a_match_covers_the_flash() {
        let tabs = tabs_showing(1, b"foo");
        let mut view = view(&tabs, "");
        view.flashing_rows = Some((0, 0));
        view.search_matches = vec![(0, 0, 3)];
        assert_eq!(at(&view.take_commands(), 0, 0).bg, MATCH_BG);
    }

    #[test]
    fn the_search_bar_takes_the_last_row() {
        let tabs = tabs_showing(1, &hundred_lines());
        for (query, count, current, shown) in [
            ("", 0, 0, "/"),
            ("foo", 0, 0, "/foo [no match]"),
            ("foo", 5, 1, "/foo [2/5]"),
        ] {
            let mut view = view(&tabs, "");
            view.search_bar = Some(SearchBar { query, count, current });
            let commands = view.take_commands();
            assert_eq!(row_text(&commands, 23), shown);
            assert_eq!(row_text(&commands, 22), "98");
            assert_eq!(at(&commands, 23, 0).fg, WHITE);
            assert_eq!(at(&commands, 23, 70).bg, SEARCH_BAR_BG);
        }
    }
}
