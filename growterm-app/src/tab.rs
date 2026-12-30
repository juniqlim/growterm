use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::lock::LockRecover;

use growterm_gpu_draw::TabHover;
use growterm_grid::Grid;
use crate::platform::{AppEvent, MacWindow};
use growterm_pty::PtyWriter;
use growterm_render_cmd::TerminalPalette;
use growterm_types::{Rgb, TerminalCommand, Tile};
use growterm_vt_parser::VtParser;

use crate::copy_mode::CopyMode;
use crate::response_timer::ResponseTimer;
use crate::selection::Selection;

pub struct Tab {
    pub id: u64,
    /// 창들을 모을 때 이 탭이 있던 창. 탭을 창 순서로 늘어놓는 데 쓴다.
    pub origin: u64,
    /// 창으로 나눌 때 칸이 모자라 첫 창에 남은 탭. 모을 때 맨 뒤로 간다.
    overflow: bool,
    pub terminal: Arc<Mutex<TerminalState>>,
    pub pty_writer: PtyWriter,
    pub dirty: Arc<AtomicBool>,
    pub sync_output: Arc<AtomicBool>,
    pub last_pty_output_at: Arc<Mutex<Option<Instant>>>,
    pub response_timer: ResponseTimer,
    pub bracketed_paste: Arc<AtomicBool>,
    pub mouse_mode: Arc<AtomicU8>,
    pub kitty_keyboard_flags: Arc<AtomicU16>,
    pub copy_mode: CopyMode,
    pub selection: Selection,
    /// 셸이 끝나 PTY가 닫혔다. 탭을 가진 창이 보고 탭을 닫는다.
    exited: Arc<AtomicBool>,
    /// io 스레드가 redraw를 보낼 현재 소속 창. tear-off로 탭을 다른 창으로
    /// 옮길 때 set_window로 교체되어, PTY 출력이 올바른 창을 갱신하게 한다.
    /// 단위 테스트에서는 창 없이 None으로 둔다(redraw는 무해하게 생략됨).
    redraw_window: Arc<Mutex<Option<Arc<MacWindow>>>>,
}

pub struct TerminalState {
    pub grid: Grid,
    pub vt_parser: VtParser,
    pub palette: TerminalPalette,
}

/// 한 번에 나란히 놓는 창의 최대 개수.
const MAX_TILES: usize = 4;

/// 탭들을 창으로 나눈 결과. 첫 칸은 원래 창이, 그다음 칸들은 `detached`가 차지한다.
pub struct TileSplit {
    pub detached: Vec<Tab>,
    /// 보던 탭이 놓일 칸
    pub focus: usize,
}

/// `count`개 창 중 `index`번째가 놓일 칸. 둘이면 좌우로, 그보다 많으면 4등분.
pub fn tile_at(index: usize, count: usize) -> Tile {
    Tile {
        col: (index % 2) as u8,
        row: (index / 2) as u8,
        cols: 2,
        rows: if count <= 2 { 1 } else { 2 },
    }
}

pub struct TabManager {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    /// Shown before the number of the first nine tabs.
    shortcut_hint: String,
}

/// Info passed to the renderer for drawing the tab bar.
pub struct TabBarInfo {
    pub titles: Vec<String>,
    pub active_index: usize,
}

/// Tab label: the switch-shortcut hint for tabs 1-9, plus the response timer.
/// `prefix` is the modifiers that switch to a tab, or empty without a shortcut.
fn tab_title(index: usize, prefix: &str, timer_text: Option<&str>) -> String {
    let num = index + 1;
    let label = if num <= 9 {
        format!("{prefix}{num}")
    } else {
        num.to_string()
    };
    match timer_text {
        Some(timer) => format!("{label} {timer}"),
        None => label,
    }
}

fn vt_capture_path_from_env_with(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let path = value?;
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

fn open_vt_capture_file() -> Option<std::fs::File> {
    let path = vt_capture_path_from_env_with(std::env::var_os("GROWTERM_VT_CAPTURE"))?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

/// Tab bar top Y position — independent of scrollback state.
pub fn tab_bar_y_position(title_bar_h: f32) -> f32 {
    title_bar_h
}

/// Returns true if the given y pixel coordinate falls within the tab bar region.
pub fn hit_test_tab_bar(y: f32, tab_bar_h: f32, tab_bar_y: f32) -> bool {
    y >= tab_bar_y && y < tab_bar_y + tab_bar_h
}

/// Whether the content runs up under the transparent title bar. It does once
/// it fills the screen and has history above it. After Ctrl+L there is history
/// but the prompt is on the top row, where the title bar would cover it.
pub fn slides_under_title_bar(grid: &Grid) -> bool {
    if grid.scrollback_len() == 0 {
        return false;
    }
    if grid.scroll_offset() > 0 {
        return true;
    }
    let cells = grid.cells();
    let cursor_on_last_row = grid.cursor_pos().0 as usize + 1 >= cells.len();
    cursor_on_last_row
        || cells.last().is_some_and(|row| {
            row.iter()
                .any(|c| c.character != ' ' || c.bg != growterm_types::Color::Default)
        })
}

/// Content Y offset for rendering — where terminal content starts.
pub fn content_y_offset(
    show_tab_bar: bool,
    tab_bar_h: f32,
    title_bar_h: f32,
    under_title_bar: bool,
) -> f32 {
    let transparent = title_bar_h > 0.0;
    if transparent && under_title_bar {
        return if show_tab_bar { tab_bar_h } else { 0.0 };
    }
    if !show_tab_bar {
        if transparent {
            title_bar_h
        } else {
            0.0
        }
    } else if transparent {
        title_bar_h + tab_bar_h
    } else {
        tab_bar_h
    }
}

fn rows_below_bars(
    show_tab_bar: bool,
    screen_h: u32,
    cell_h: f32,
    tab_bar_h: f32,
    title_bar_h: f32,
) -> u16 {
    let y_off = content_y_offset(show_tab_bar, tab_bar_h, title_bar_h, false);
    ((screen_h as f32 - y_off) / cell_h).floor().max(1.0) as u16
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            shortcut_hint: String::new(),
        }
    }

    pub fn add_tab(&mut self, mut tab: Tab) {
        tab.id = self.next_id;
        self.next_id += 1;
        let insert_at = if self.tabs.is_empty() {
            0
        } else {
            self.active + 1
        };
        self.tabs.insert(insert_at, tab);
        self.active = insert_at;
    }

    pub fn close_tab(&mut self, index: usize) -> Option<Tab> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        if self.tabs.is_empty() {
            // caller should handle exit
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if self.active > index {
            self.active -= 1;
        }
        Some(tab)
    }

    /// 2~4번 탭을 떼어낸다. 5번부터는 1번 탭과 함께 남는다.
    /// 나눌 탭이 없으면 `None`.
    pub fn split_into_tiles(&mut self) -> Option<TileSplit> {
        let count = self.tabs.len().min(MAX_TILES);
        if count < 2 {
            return None;
        }
        let focus = if self.active < count { self.active } else { 0 };
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            tab.overflow = i >= count;
        }
        let detached = self.tabs.drain(1..count).collect();
        self.active = 0;
        Some(TileSplit { detached, focus })
    }

    pub fn set_origin(&mut self, origin: u64) {
        for tab in &mut self.tabs {
            tab.origin = origin;
        }
    }

    pub fn take_all(&mut self) -> Vec<Tab> {
        self.active = 0;
        std::mem::take(&mut self.tabs)
    }

    /// `origin` 창에서 온 탭들을 창 순서에 맞는 자리에 넣는다. 보던 탭은 그대로다.
    pub fn insert_from(&mut self, origin: u64, tabs: Vec<Tab>) {
        for mut tab in tabs {
            tab.id = self.next_id;
            tab.origin = origin;
            self.next_id += 1;
            let order = |tab: &Tab| (tab.overflow, tab.origin);
            let at = self
                .tabs
                .iter()
                .position(|other| order(other) > order(&tab))
                .unwrap_or(self.tabs.len());
            if !self.tabs.is_empty() && at <= self.active {
                self.active += 1;
            }
            self.tabs.insert(at, tab);
        }
    }

    /// 셸이 끝났는데 아직 닫지 않은 탭의 순번.
    pub fn exited_tab(&self) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.exited.load(Ordering::Relaxed))
    }

    pub fn close_active(&mut self) -> Option<Tab> {
        let idx = self.active;
        self.close_tab(idx)
    }

    pub fn switch_to(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    pub fn next_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
        }
    }

    pub fn prev_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.active = if self.active == 0 {
                self.tabs.len() - 1
            } else {
                self.active - 1
            };
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    pub fn show_tab_bar(&self) -> bool {
        self.tabs.len() > 1
    }

    /// Terminal rows adjusted for title/tab bar offsets.
    /// Always uses under_title_bar=false so PTY row count stays stable.
    pub fn term_rows(&self, screen_h: u32, cell_h: f32, tab_bar_h: f32, title_bar_h: f32) -> u16 {
        rows_below_bars(self.show_tab_bar(), screen_h, cell_h, tab_bar_h, title_bar_h)
    }

    /// Rows for a layout whose tab bar is showing, even if it is not showing
    /// yet — the tab about to be added is what makes it appear.
    pub fn term_rows_with_tab_bar(
        &self,
        screen_h: u32,
        cell_h: f32,
        tab_bar_h: f32,
        title_bar_h: f32,
    ) -> u16 {
        rows_below_bars(true, screen_h, cell_h, tab_bar_h, title_bar_h)
    }

    /// Y pixel offset for mouse events — mirrors renderer y_off logic.
    pub fn mouse_y_offset(&self, tab_bar_h: f32, title_bar_h: f32, under_title_bar: bool) -> f32 {
        content_y_offset(self.show_tab_bar(), tab_bar_h, title_bar_h, under_title_bar)
    }

    pub fn tab_bar_y(&self, title_bar_h: f32) -> f32 {
        tab_bar_y_position(title_bar_h)
    }

    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if self.active == from {
            self.active = to;
        } else if from < to {
            // moved right: indices [from+1..=to] shifted left by 1
            if self.active > from && self.active <= to {
                self.active -= 1;
            }
        } else {
            // moved left: indices [to..from-1] shifted right by 1
            if self.active >= to && self.active < from {
                self.active += 1;
            }
        }
    }

    /// Returns the tab index at pixel x, given the screen width.
    /// Returns `None` if the tab bar is not shown or x is out of range.
    pub fn tab_index_at_x(&self, x: f32, screen_w: f32) -> Option<usize> {
        if !self.show_tab_bar() || self.tabs.is_empty() || screen_w <= 0.0 {
            return None;
        }
        let tab_w = screen_w / self.tabs.len() as f32;
        let index = (x / tab_w) as usize;
        if index < self.tabs.len() {
            Some(index)
        } else {
            None
        }
    }

    /// 닫기 버튼을 보여줄 탭과, 포인터가 그 버튼 위에 있는지.
    /// 탭 바 밖이거나 탭이 좁아 버튼이 없으면 `None`.
    pub fn tab_hover_at(
        &self,
        x: f32,
        y: f32,
        screen_w: f32,
        tab_bar_h: f32,
        title_bar_h: f32,
    ) -> Option<TabHover> {
        if x < 0.0 || !hit_test_tab_bar(y, tab_bar_h, self.tab_bar_y(title_bar_h)) {
            return None;
        }
        let index = self.tab_index_at_x(x, screen_w)?;
        let tab_w = screen_w / self.tabs.len() as f32;
        let close_w = growterm_gpu_draw::tab_close_button_width(tab_w, tab_bar_h)?;
        Some(TabHover { index, on_close: x - index as f32 * tab_w < close_w })
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    pub fn set_shortcut_hint(&mut self, hint: String) {
        self.shortcut_hint = hint;
    }

    pub fn tab_bar_info(&self) -> TabBarInfo {
        TabBarInfo {
            titles: self
                .tabs
                .iter()
                .enumerate()
                .map(|(idx, tab)| {
                    tab_title(
                        idx,
                        &self.shortcut_hint,
                        tab.response_timer.display_text().as_deref(),
                    )
                })
                .collect(),
            active_index: self.active,
        }
    }
}

impl Tab {
    /// 이 탭의 io 스레드가 redraw를 보낼 대상 창을 교체한다.
    /// tear-off로 탭을 다른 창으로 옮긴 직후 새 창으로 갱신해야 한다.
    pub fn set_window(&self, window: Arc<MacWindow>) {
        *self.redraw_window.lock().unwrap() = Some(window);
    }

    /// The row on screen, counted from the oldest row of the scrollback.
    pub fn abs_row(&self, screen_row: u16) -> u32 {
        self.terminal.lock_recover().grid.visible_rows().start as u32 + screen_row as u32
    }

    pub fn spawn(rows: u16, cols: u16, window: Arc<MacWindow>) -> Result<Self, std::io::Error> {
        Self::spawn_with_cwd(rows, cols, window, None)
    }

    pub fn spawn_with_cwd(
        rows: u16,
        cols: u16,
        window: Arc<MacWindow>,
        cwd: Option<&std::path::Path>,
    ) -> Result<Self, std::io::Error> {
        let grid = Grid::new(cols, rows);
        let vt_parser = VtParser::new();
        let terminal = Arc::new(Mutex::new(TerminalState {
            grid,
            vt_parser,
            palette: TerminalPalette::default(),
        }));
        let dirty = Arc::new(AtomicBool::new(false));
        let sync_output = Arc::new(AtomicBool::new(false));
        let last_pty_output_at = Arc::new(Mutex::new(None));
        let bracketed_paste = Arc::new(AtomicBool::new(false));
        let mouse_mode = Arc::new(AtomicU8::new(0));
        let mouse_sgr = Arc::new(AtomicBool::new(false));
        let kitty_keyboard_flags = Arc::new(AtomicU16::new(0));
        let redraw_window = Arc::new(Mutex::new(Some(window)));
        let exited = Arc::new(AtomicBool::new(false));
        let pty_writer = match growterm_pty::spawn_with_cwd(rows, cols, cwd) {
            Ok((reader, writer)) => {
                let responder = writer.responder();
                start_io_thread(
                    reader,
                    responder,
                    Arc::clone(&terminal),
                    Arc::clone(&dirty),
                    Arc::clone(&sync_output),
                    Arc::clone(&last_pty_output_at),
                    Arc::clone(&bracketed_paste),
                    Arc::clone(&mouse_mode),
                    Arc::clone(&mouse_sgr),
                    Arc::clone(&kitty_keyboard_flags),
                    Arc::clone(&redraw_window),
                    Arc::clone(&exited),
                );
                writer
            }
            Err(e) => return Err(e),
        };

        Ok(Tab {
            id: 0, // assigned by TabManager::add_tab
            origin: 0,
            overflow: false,
            terminal,
            pty_writer,
            dirty,
            sync_output,
            last_pty_output_at,
            response_timer: ResponseTimer::new(),
            bracketed_paste,
            mouse_mode,
            kitty_keyboard_flags,
            copy_mode: CopyMode::new(),
            selection: Selection::default(),
            exited,
            redraw_window,
        })
    }
}

fn start_io_thread(
    mut reader: growterm_pty::PtyReader,
    responder: growterm_pty::PtyResponder,
    terminal: Arc<Mutex<TerminalState>>,
    dirty: Arc<AtomicBool>,
    sync_output: Arc<AtomicBool>,
    last_pty_output_at: Arc<Mutex<Option<Instant>>>,
    bracketed_paste: Arc<AtomicBool>,
    mouse_mode: Arc<AtomicU8>,
    mouse_sgr: Arc<AtomicBool>,
    negotiated_kitty_keyboard_flags: Arc<AtomicU16>,
    redraw_window: Arc<Mutex<Option<Arc<MacWindow>>>>,
    exited: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 65536];
        let mut vt_capture = open_vt_capture_file();
        let mut pending_queries: Vec<u8> = Vec::new();
        let mut kitty_keyboard_state = KittyKeyboardState::default();
        // sync_output is now a shared Arc<AtomicBool> passed as parameter
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Some(file) = vt_capture.as_mut() {
                        let _ = file.write_all(&buf[..n]);
                        let _ = file.flush();
                    }
                    *last_pty_output_at.lock_recover() = Some(Instant::now());
                    pending_queries.extend_from_slice(&buf[..n]);
                    let controls = extract_terminal_controls(&mut pending_queries);

                    let mut responses = Vec::new();
                    let mut state = terminal.lock_recover();
                    let commands = state.vt_parser.parse(&buf[..n]);
                    for cmd in &commands {
                        state.grid.apply(cmd);
                        kitty_keyboard_state.apply_terminal_command(cmd);
                        // Answer where the cursor is now, mid-stream. Waiting
                        // until the read is applied would report wherever the
                        // rest of the output left it.
                        if *cmd == TerminalCommand::RequestCursorPosition {
                            responses.push(encode_terminal_query_response(
                                TerminalQuery::CursorPositionReport,
                                state.grid.cursor_pos(),
                                kitty_keyboard_state.current_flags(),
                                state.palette,
                            ));
                        }
                    }
                    let cursor = state.grid.cursor_pos();
                    for control in controls {
                        match control {
                            TerminalControl::Query(query) => {
                                let response = encode_terminal_query_response(
                                    query,
                                    cursor,
                                    kitty_keyboard_state.current_flags(),
                                    state.palette,
                                );
                                responses.push(response);
                            }
                            TerminalControl::SetClipboard(text) => {
                                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                    let _ = clipboard.set_text(text);
                                }
                            }
                            TerminalControl::KittyKeyboardPush(_)
                            | TerminalControl::KittyKeyboardPop(_)
                            | TerminalControl::KittyKeyboardSet(_, _) => {
                                kitty_keyboard_state.apply_control(control);
                                negotiated_kitty_keyboard_flags
                                    .store(kitty_keyboard_state.current_flags(), Ordering::Relaxed);
                            }
                            TerminalControl::SetDefaultForegroundColor(color) => {
                                state.palette.default_fg = color;
                            }
                            TerminalControl::SetDefaultBackgroundColor(color) => {
                                state.palette.default_bg = color;
                            }
                            TerminalControl::SyncOutputBegin => {
                                sync_output.store(true, Ordering::Relaxed);
                            }
                            TerminalControl::SyncOutputEnd => {
                                sync_output.store(false, Ordering::Relaxed);
                            }
                            TerminalControl::BracketedPasteEnable => {
                                bracketed_paste.store(true, Ordering::Relaxed);
                            }
                            TerminalControl::BracketedPasteDisable => {
                                bracketed_paste.store(false, Ordering::Relaxed);
                            }
                            TerminalControl::MouseModeSet(mode) => {
                                mouse_mode.store(mode, Ordering::Relaxed);
                            }
                            TerminalControl::MouseSgrEnable => {
                                mouse_sgr.store(true, Ordering::Relaxed);
                            }
                            TerminalControl::MouseSgrDisable => {
                                mouse_sgr.store(false, Ordering::Relaxed);
                            }
                        }
                    }
                    drop(state);

                    for response in responses {
                        let _ = responder.write_all_flush(response.as_bytes());
                    }

                    if !sync_output.load(Ordering::Relaxed) {
                        // Only request redraw if dirty was previously false.
                        // This coalesces multiple PTY reads into a single
                        // redraw, avoiding redundant dispatch_async_f overhead.
                        let was_clean = !dirty.swap(true, Ordering::Relaxed);
                        if was_clean {
                            if let Some(w) = redraw_window.lock().unwrap().as_ref() {
                                w.request_redraw();
                            }
                        }
                    }
                }
                Err(e) => {
                    if e.raw_os_error() == Some(libc::EIO) {
                        break;
                    }
                    break;
                }
            }
        }
        exited.store(true, Ordering::Relaxed);
        if let Some(w) = redraw_window.lock().unwrap().as_ref() {
            w.send(AppEvent::ShellExited);
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalQuery {
    CursorPositionReport,
    PrimaryDeviceAttributes,
    SecondaryDeviceAttributes,
    KittyKeyboardQuery,
    ForegroundColorQuery,
    BackgroundColorQuery,
    RequestStatusStringSgr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TerminalControl {
    Query(TerminalQuery),
    SetClipboard(String),
    KittyKeyboardPush(u16),
    KittyKeyboardPop(u16),
    KittyKeyboardSet(u16, u8),
    SetDefaultForegroundColor(Rgb),
    SetDefaultBackgroundColor(Rgb),
    SyncOutputBegin,
    SyncOutputEnd,
    BracketedPasteEnable,
    BracketedPasteDisable,
    MouseModeSet(u8),
    MouseSgrEnable,
    MouseSgrDisable,
}

#[derive(Debug, Default)]
struct KittyKeyboardScreenState {
    flags: u16,
    stack: Vec<u16>,
}

#[derive(Debug, Default)]
struct KittyKeyboardState {
    main: KittyKeyboardScreenState,
    alternate: KittyKeyboardScreenState,
    in_alt_screen: bool,
}

impl KittyKeyboardState {
    fn current_flags(&self) -> u16 {
        self.current_screen().flags
    }

    fn apply_terminal_command(&mut self, command: &TerminalCommand) {
        match command {
            TerminalCommand::EnterAltScreen => self.in_alt_screen = true,
            TerminalCommand::LeaveAltScreen => self.in_alt_screen = false,
            _ => {}
        }
    }

    fn apply_control(&mut self, control: TerminalControl) {
        let screen = self.current_screen_mut();
        match control {
            TerminalControl::KittyKeyboardPush(flags) => {
                screen.stack.push(screen.flags);
                screen.flags = flags;
            }
            TerminalControl::KittyKeyboardPop(count) => {
                let mut remaining = count.max(1);
                while remaining > 0 {
                    if let Some(prev) = screen.stack.pop() {
                        screen.flags = prev;
                    } else {
                        screen.flags = 0;
                        break;
                    }
                    remaining -= 1;
                }
            }
            TerminalControl::KittyKeyboardSet(flags, mode) => {
                screen.flags = match mode {
                    2 => screen.flags | flags,
                    3 => screen.flags & !flags,
                    _ => flags,
                };
            }
            _ => {}
        }
    }

    fn current_screen(&self) -> &KittyKeyboardScreenState {
        if self.in_alt_screen {
            &self.alternate
        } else {
            &self.main
        }
    }

    fn current_screen_mut(&mut self) -> &mut KittyKeyboardScreenState {
        if self.in_alt_screen {
            &mut self.alternate
        } else {
            &mut self.main
        }
    }
}

fn extract_terminal_controls(pending: &mut Vec<u8>) -> Vec<TerminalControl> {
    let mut controls = Vec::new();
    let mut i = 0usize;
    let mut keep_from = None;

    while i < pending.len() {
        if pending[i] != 0x1b {
            i += 1;
            continue;
        }

        let rest = &pending[i..];
        if rest.starts_with(b"\x1b[?2026h") {
            controls.push(TerminalControl::SyncOutputBegin);
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?2026l") {
            controls.push(TerminalControl::SyncOutputEnd);
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?2004h") {
            controls.push(TerminalControl::BracketedPasteEnable);
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?2004l") {
            controls.push(TerminalControl::BracketedPasteDisable);
            i += 8;
            continue;
        }
        // Mouse tracking modes: ?1000, ?1002, ?1003
        if rest.starts_with(b"\x1b[?1000h") {
            controls.push(TerminalControl::MouseModeSet(1));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1000l") {
            controls.push(TerminalControl::MouseModeSet(0));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1002h") {
            controls.push(TerminalControl::MouseModeSet(2));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1002l") {
            controls.push(TerminalControl::MouseModeSet(0));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1003h") {
            controls.push(TerminalControl::MouseModeSet(3));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1003l") {
            controls.push(TerminalControl::MouseModeSet(0));
            i += 8;
            continue;
        }
        // SGR mouse encoding: ?1006
        if rest.starts_with(b"\x1b[?1006h") {
            controls.push(TerminalControl::MouseSgrEnable);
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?1006l") {
            controls.push(TerminalControl::MouseSgrDisable);
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b[?u") {
            controls.push(TerminalControl::Query(TerminalQuery::KittyKeyboardQuery));
            i += 4;
            continue;
        }
        if rest.starts_with(b"\x1b[c") {
            controls.push(TerminalControl::Query(
                TerminalQuery::PrimaryDeviceAttributes,
            ));
            i += 3;
            continue;
        }
        if rest.starts_with(b"\x1b[>c") {
            controls.push(TerminalControl::Query(
                TerminalQuery::SecondaryDeviceAttributes,
            ));
            i += 4;
            continue;
        }
        if rest.starts_with(b"\x1b[>0c") {
            controls.push(TerminalControl::Query(
                TerminalQuery::SecondaryDeviceAttributes,
            ));
            i += 5;
            continue;
        }
        if rest.starts_with(b"\x1b]10;?\x1b\\") {
            controls.push(TerminalControl::Query(TerminalQuery::ForegroundColorQuery));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b]10;?\x07") {
            controls.push(TerminalControl::Query(TerminalQuery::ForegroundColorQuery));
            i += 7;
            continue;
        }
        if rest.starts_with(b"\x1b]11;?\x1b\\") {
            controls.push(TerminalControl::Query(TerminalQuery::BackgroundColorQuery));
            i += 8;
            continue;
        }
        if rest.starts_with(b"\x1b]11;?\x07") {
            controls.push(TerminalControl::Query(TerminalQuery::BackgroundColorQuery));
            i += 7;
            continue;
        }
        if rest.starts_with(b"\x1bP$qm\x1b\\") {
            controls.push(TerminalControl::Query(
                TerminalQuery::RequestStatusStringSgr,
            ));
            i += 7;
            continue;
        }
        if rest.starts_with(b"\x1b]52;") {
            match find_osc_terminator(rest) {
                Some((terminator_index, terminator_len)) => {
                    if let Some(text) = parse_osc_clipboard_set(&rest[5..terminator_index]) {
                        controls.push(TerminalControl::SetClipboard(text));
                    }
                    i += terminator_index + terminator_len;
                    continue;
                }
                None => {
                    keep_from = Some(i);
                    break;
                }
            }
        }

        if rest.starts_with(b"\x1b]10;") || rest.starts_with(b"\x1b]11;") {
            match parse_osc_default_color_control(rest) {
                SequenceParse::Matched(control, consumed) => {
                    controls.push(control);
                    i += consumed;
                    continue;
                }
                SequenceParse::NeedMore => {
                    keep_from = Some(i);
                    break;
                }
                SequenceParse::NoMatch => {
                    if let Some(consumed) = osc_sequence_len(rest) {
                        i += consumed;
                        continue;
                    }
                    keep_from = Some(i);
                    break;
                }
            }
        }

        match parse_kitty_keyboard_control(rest) {
            SequenceParse::Matched(control, consumed) => {
                controls.push(control);
                i += consumed;
                continue;
            }
            SequenceParse::NeedMore => {
                keep_from = Some(i);
                break;
            }
            SequenceParse::NoMatch => {}
        }

        if is_known_control_prefix(rest) {
            keep_from = Some(i);
            break;
        }

        i += 1;
    }

    if let Some(start) = keep_from {
        pending.drain(..start);
    } else {
        pending.clear();
    }

    controls
}

fn is_known_control_prefix(rest: &[u8]) -> bool {
    [
        b"\x1b[?2026h".as_slice(),
        b"\x1b[?2026l".as_slice(),
        b"\x1b[?2004h".as_slice(),
        b"\x1b[?2004l".as_slice(),
        b"\x1b[?1000h".as_slice(),
        b"\x1b[?1000l".as_slice(),
        b"\x1b[?1002h".as_slice(),
        b"\x1b[?1002l".as_slice(),
        b"\x1b[?1003h".as_slice(),
        b"\x1b[?1003l".as_slice(),
        b"\x1b[?1006h".as_slice(),
        b"\x1b[?1006l".as_slice(),
        b"\x1b[?u".as_slice(),
        b"\x1b[c".as_slice(),
        b"\x1b[>c".as_slice(),
        b"\x1b[>0c".as_slice(),
        b"\x1b]10;?\x1b\\".as_slice(),
        b"\x1b]10;?\x07".as_slice(),
        b"\x1b]11;?\x1b\\".as_slice(),
        b"\x1b]11;?\x07".as_slice(),
        b"\x1bP$qm\x1b\\".as_slice(),
    ]
    .iter()
    .any(|pat| pat.starts_with(rest))
        || b"\x1b]10;".starts_with(rest)
        || b"\x1b]11;".starts_with(rest)
        || b"\x1b]52;".starts_with(rest)
        || is_kitty_keyboard_control_prefix(rest)
}

/// Parse an OSC 52 payload (`<targets>;<data>`) into the clipboard text to set.
/// Returns `None` for read requests (`?`) or malformed/undecodable data, so the
/// caller consumes the sequence without changing the clipboard.
fn parse_osc_clipboard_set(payload: &[u8]) -> Option<String> {
    let sep = payload.iter().position(|&b| b == b';')?;
    let data = &payload[sep + 1..];
    if data == b"?" {
        return None;
    }
    let bytes = base64_decode(data)?;
    String::from_utf8(bytes).ok()
}

/// Decode standard base64 (alphabet `A-Za-z0-9+/`). Padding and whitespace are
/// ignored. Returns `None` on any invalid character.
fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for &c in input {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        buf = (buf << 6) | val(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SequenceParse<T> {
    Matched(T, usize),
    NeedMore,
    NoMatch,
}

fn parse_kitty_keyboard_control(rest: &[u8]) -> SequenceParse<TerminalControl> {
    if !rest.starts_with(b"\x1b[") {
        return SequenceParse::NoMatch;
    }
    if rest.len() < 3 {
        return SequenceParse::NeedMore;
    }
    let mode = rest[2];
    if mode != b'>' && mode != b'<' && mode != b'=' {
        return SequenceParse::NoMatch;
    }
    if rest.len() == 3 {
        return SequenceParse::NeedMore;
    }

    let mut idx = 3usize;
    while idx < rest.len() && rest[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == rest.len() {
        return SequenceParse::NeedMore;
    }
    if mode == b'=' {
        let flags = if idx == 3 {
            return SequenceParse::NoMatch;
        } else {
            parse_u16_saturating(&rest[3..idx])
        };
        let mode_value = if rest[idx] == b'u' {
            1
        } else {
            if rest[idx] != b';' {
                return SequenceParse::NoMatch;
            }
            idx += 1;
            let mode_start = idx;
            while idx < rest.len() && rest[idx].is_ascii_digit() {
                idx += 1;
            }
            if idx == rest.len() {
                return SequenceParse::NeedMore;
            }
            if idx == mode_start || rest[idx] != b'u' {
                return SequenceParse::NoMatch;
            }
            parse_u8_saturating(&rest[mode_start..idx])
        };
        return SequenceParse::Matched(
            TerminalControl::KittyKeyboardSet(flags, mode_value),
            idx + 1,
        );
    }

    if rest[idx] != b'u' {
        return SequenceParse::NoMatch;
    }
    let digits = &rest[3..idx];
    let value = if digits.is_empty() {
        if mode == b'>' {
            0
        } else {
            1
        }
    } else {
        parse_u16_saturating(digits)
    };

    let control = if mode == b'>' {
        TerminalControl::KittyKeyboardPush(value)
    } else {
        TerminalControl::KittyKeyboardPop(value)
    };
    SequenceParse::Matched(control, idx + 1)
}

fn is_kitty_keyboard_control_prefix(rest: &[u8]) -> bool {
    if !b"\x1b[".starts_with(rest) {
        return false;
    }
    if rest.len() <= 2 {
        return true;
    }
    let mode = rest[2];
    if mode != b'>' && mode != b'<' && mode != b'=' {
        return false;
    }
    rest[3..]
        .iter()
        .all(|byte| byte.is_ascii_digit() || *byte == b'u' || *byte == b';')
}

fn parse_osc_default_color_control(rest: &[u8]) -> SequenceParse<TerminalControl> {
    let prefix = if rest.starts_with(b"\x1b]10;") {
        (5usize, true)
    } else if rest.starts_with(b"\x1b]11;") {
        (5usize, false)
    } else {
        return SequenceParse::NoMatch;
    };

    let (payload_start, is_foreground) = prefix;
    if rest.len() <= payload_start {
        return SequenceParse::NeedMore;
    }

    let Some((terminator_index, terminator_len)) = find_osc_terminator(rest) else {
        return SequenceParse::NeedMore;
    };
    let payload = &rest[payload_start..terminator_index];
    let Some(color) = parse_osc_color(payload) else {
        return SequenceParse::NoMatch;
    };

    let control = if is_foreground {
        TerminalControl::SetDefaultForegroundColor(color)
    } else {
        TerminalControl::SetDefaultBackgroundColor(color)
    };
    SequenceParse::Matched(control, terminator_index + terminator_len)
}

fn osc_sequence_len(rest: &[u8]) -> Option<usize> {
    find_osc_terminator(rest)
        .map(|(terminator_index, terminator_len)| terminator_index + terminator_len)
}

fn find_osc_terminator(rest: &[u8]) -> Option<(usize, usize)> {
    let mut idx = 0usize;
    while idx < rest.len() {
        match rest[idx] {
            0x07 => return Some((idx, 1)),
            0x1b => {
                if idx + 1 >= rest.len() {
                    return None;
                }
                if rest[idx + 1] == b'\\' {
                    return Some((idx, 2));
                }
            }
            _ => {}
        }
        idx += 1;
    }
    None
}

fn parse_osc_color(payload: &[u8]) -> Option<Rgb> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    if let Some(rgb) = text.strip_prefix("rgb:") {
        let parts: Vec<&str> = rgb.split('/').collect();
        if parts.len() != 3 {
            return None;
        }
        return Some(Rgb::new(
            parse_scaled_hex(parts[0])?,
            parse_scaled_hex(parts[1])?,
            parse_scaled_hex(parts[2])?,
        ));
    }

    if let Some(hex) = text.strip_prefix('#') {
        if hex.is_empty() || hex.len() % 3 != 0 {
            return None;
        }
        let comp_len = hex.len() / 3;
        if comp_len == 0 || comp_len > 4 {
            return None;
        }
        return Some(Rgb::new(
            parse_scaled_hex(&hex[..comp_len])?,
            parse_scaled_hex(&hex[comp_len..comp_len * 2])?,
            parse_scaled_hex(&hex[comp_len * 2..])?,
        ));
    }

    None
}

fn parse_scaled_hex(hex: &str) -> Option<u8> {
    if hex.is_empty() || hex.len() > 4 {
        return None;
    }
    let value = u16::from_str_radix(hex, 16).ok()? as u32;
    let max = (1u32 << (hex.len() * 4)) - 1;
    Some(((value * 255 + (max / 2)) / max) as u8)
}

fn parse_u16_saturating(bytes: &[u8]) -> u16 {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .map(|n| n.min(u16::MAX as u32) as u16)
        .unwrap_or(0)
}

fn parse_u8_saturating(bytes: &[u8]) -> u8 {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .map(|n| n.min(u8::MAX as u16) as u8)
        .unwrap_or(0)
}

fn encode_terminal_query_response(
    query: TerminalQuery,
    cursor: (u16, u16),
    kitty_keyboard_flags: u16,
    palette: TerminalPalette,
) -> String {
    match query {
        TerminalQuery::CursorPositionReport => {
            let row = cursor.0.saturating_add(1);
            let col = cursor.1.saturating_add(1);
            format!("\x1b[{row};{col}R")
        }
        TerminalQuery::PrimaryDeviceAttributes => "\x1b[?1;2c".to_string(),
        TerminalQuery::SecondaryDeviceAttributes => "\x1b[>0;95;0c".to_string(),
        TerminalQuery::KittyKeyboardQuery => format!("\x1b[?{kitty_keyboard_flags}u"),
        TerminalQuery::ForegroundColorQuery => {
            encode_osc_color_query_response(10, palette.default_fg)
        }
        TerminalQuery::BackgroundColorQuery => {
            encode_osc_color_query_response(11, palette.default_bg)
        }
        TerminalQuery::RequestStatusStringSgr => "\x1bP1$r0m\x1b\\".to_string(),
    }
}

fn encode_osc_color_query_response(code: u8, color: Rgb) -> String {
    let r = (color.r as u16) * 0x101;
    let g = (color.g as u16) * 0x101;
    let b = (color.b as u16) * 0x101;
    format!("\x1b]{code};rgb:{r:04x}/{g:04x}/{b:04x}\x07")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use growterm_render_cmd::TerminalPalette;

    const TAB_BAR_H: f32 = 38.0;
    const TITLE_BAR_H: f32 = 56.0;

    // --- content_y_offset tests ---

    #[test]
    fn content_y_offset_opaque_no_tab_bar() {
        assert_eq!(content_y_offset(false, TAB_BAR_H, 0.0, false), 0.0);
        assert_eq!(content_y_offset(false, TAB_BAR_H, 0.0, true), 0.0);
    }

    #[test]
    fn vt_capture_path_from_env_ignores_empty() {
        assert_eq!(vt_capture_path_from_env_with(None), None);
        assert_eq!(
            vt_capture_path_from_env_with(Some(std::ffi::OsString::from(""))),
            None
        );
    }

    #[test]
    fn vt_capture_path_from_env_returns_path() {
        let path =
            vt_capture_path_from_env_with(Some(std::ffi::OsString::from("/tmp/codex-resume.vt")));
        assert_eq!(path, Some(PathBuf::from("/tmp/codex-resume.vt")));
    }

    #[test]
    fn content_y_offset_opaque_with_tab_bar() {
        assert_eq!(content_y_offset(true, TAB_BAR_H, 0.0, false), TAB_BAR_H);
        assert_eq!(content_y_offset(true, TAB_BAR_H, 0.0, true), TAB_BAR_H);
    }

    #[test]
    fn content_y_offset_transparent_no_tab_bar_no_scrollback() {
        assert_eq!(
            content_y_offset(false, TAB_BAR_H, TITLE_BAR_H, false),
            TITLE_BAR_H
        );
    }

    #[test]
    fn content_y_offset_transparent_no_tab_bar_has_scrollback() {
        assert_eq!(content_y_offset(false, TAB_BAR_H, TITLE_BAR_H, true), 0.0);
    }

    #[test]
    fn content_y_offset_transparent_with_tab_bar_no_scrollback() {
        assert_eq!(
            content_y_offset(true, TAB_BAR_H, TITLE_BAR_H, false),
            TITLE_BAR_H + TAB_BAR_H
        );
    }

    #[test]
    fn content_y_offset_transparent_with_tab_bar_has_scrollback() {
        // Tab bar still occupies space even with scrollback
        assert_eq!(
            content_y_offset(true, TAB_BAR_H, TITLE_BAR_H, true),
            TAB_BAR_H
        );
    }

    // --- slides_under_title_bar tests ---

    fn grid_after(bytes: &[u8]) -> Grid {
        let mut grid = Grid::new(20, 4);
        for cmd in VtParser::new().parse(bytes) {
            grid.apply(&cmd);
        }
        grid
    }

    const SIX_LINES: &[u8] = b"1\r\n2\r\n3\r\n4\r\n5\r\n6";

    #[test]
    fn full_screen_with_scrollback_slides_under_title_bar() {
        assert!(slides_under_title_bar(&grid_after(SIX_LINES)));
    }

    #[test]
    fn fresh_screen_stays_below_title_bar() {
        assert!(!slides_under_title_bar(&grid_after(b"$ ")));
    }

    #[test]
    fn screen_cleared_by_ctrl_l_stays_below_title_bar() {
        // Ctrl+L keeps the scrollback but puts the prompt back on the top row.
        let grid = grid_after(&[SIX_LINES, b"\x1b[H\x1b[2J$ "].concat());
        assert!(grid.scrollback_len() > 0);
        assert!(!slides_under_title_bar(&grid));
    }

    #[test]
    fn clear_command_stays_below_title_bar() {
        let grid = grid_after(&[SIX_LINES, b"\x1b[3J\x1b[H\x1b[2J$ "].concat());
        assert!(!slides_under_title_bar(&grid));
    }

    #[test]
    fn cursor_on_an_empty_last_row_still_counts_as_full() {
        // Output that ends in a newline must not make the screen jump.
        let grid = grid_after(&[SIX_LINES, b"\r\n"].concat());
        assert!(slides_under_title_bar(&grid));
    }

    #[test]
    fn looking_back_after_a_clear_slides_under_title_bar() {
        let mut grid = grid_after(&[SIX_LINES, b"\x1b[H\x1b[2J$ "].concat());
        grid.scroll_up_view(1);
        assert!(slides_under_title_bar(&grid));
    }

    // --- tab_bar_y_position tests ---

    #[test]
    fn tab_bar_y_opaque() {
        assert_eq!(tab_bar_y_position(0.0), 0.0);
    }

    #[test]
    fn tab_bar_y_transparent() {
        assert_eq!(tab_bar_y_position(TITLE_BAR_H), TITLE_BAR_H);
    }

    // --- hit_test_tab_bar tests ---

    #[test]
    fn hit_test_opaque_tab_bar() {
        let tab_y = tab_bar_y_position(0.0);
        assert!(hit_test_tab_bar(0.0, TAB_BAR_H, tab_y));
        assert!(hit_test_tab_bar(37.0, TAB_BAR_H, tab_y));
        assert!(!hit_test_tab_bar(38.0, TAB_BAR_H, tab_y));
    }

    #[test]
    fn hit_test_transparent_tab_bar() {
        let tab_y = tab_bar_y_position(TITLE_BAR_H);
        // 탭바는 title_bar_h ~ title_bar_h + tab_bar_h
        assert!(!hit_test_tab_bar(55.0, TAB_BAR_H, tab_y));
        assert!(hit_test_tab_bar(56.0, TAB_BAR_H, tab_y));
        assert!(hit_test_tab_bar(93.0, TAB_BAR_H, tab_y));
        assert!(!hit_test_tab_bar(94.0, TAB_BAR_H, tab_y));
    }

    #[test]
    fn hit_test_transparent_tab_bar_with_scrollback() {
        // scrollback 유무와 관계없이 탭바 위치는 동일
        let tab_y = tab_bar_y_position(TITLE_BAR_H);
        assert!(hit_test_tab_bar(60.0, TAB_BAR_H, tab_y));
        assert!(hit_test_tab_bar(70.0, TAB_BAR_H, tab_y));
    }

    fn test_palette() -> TerminalPalette {
        TerminalPalette {
            default_fg: growterm_types::Rgb::new(0x12, 0x34, 0x56),
            default_bg: growterm_types::Rgb::new(0x9a, 0xbc, 0xde),
        }
    }

    #[test]
    fn new_manager_is_empty() {
        let mgr = TabManager::new();
        assert_eq!(mgr.tab_count(), 0);
        assert!(mgr.active_tab().is_none());
    }

    pub(crate) fn dummy_tab() -> Tab {
        let grid = Grid::new(80, 24);
        let vt_parser = VtParser::new();
        let terminal = Arc::new(Mutex::new(TerminalState {
            grid,
            vt_parser,
            palette: TerminalPalette::default(),
        }));
        let dirty = Arc::new(AtomicBool::new(false));
        let pty_writer = growterm_pty::PtyWriter::detached();
        Tab {
            id: 0, // assigned by TabManager::add_tab
            origin: 0,
            overflow: false,
            terminal,
            pty_writer,
            dirty,
            sync_output: Arc::new(AtomicBool::new(false)),
            last_pty_output_at: Arc::new(Mutex::new(None)),
            response_timer: ResponseTimer::new(),
            bracketed_paste: Arc::new(AtomicBool::new(false)),
            mouse_mode: Arc::new(AtomicU8::new(0)),
            kitty_keyboard_flags: Arc::new(AtomicU16::new(0)),
            copy_mode: CopyMode::new(),
            selection: Selection::default(),
            exited: Arc::new(AtomicBool::new(false)),
            redraw_window: Arc::new(Mutex::new(None)),
        }
    }

    #[test]
    fn add_tab_activates_new_tab() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.tab_count(), 1);
        assert_eq!(mgr.active_index(), 0);

        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.tab_count(), 2);
        assert_eq!(mgr.active_index(), 1);
    }

    #[test]
    fn add_tab_inserts_after_active() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab()); // tab A at 0
        mgr.add_tab(dummy_tab()); // tab B at 1
        mgr.add_tab(dummy_tab()); // tab C at 2

        // Switch to tab 0 (A), then add a new tab
        mgr.switch_to(0);
        mgr.add_tab(dummy_tab()); // tab D should be at index 1
        assert_eq!(mgr.tab_count(), 4);
        assert_eq!(mgr.active_index(), 1); // new tab is active at index 1
    }

    #[test]
    fn switch_to_valid_index() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());

        mgr.switch_to(0);
        assert_eq!(mgr.active_index(), 0);

        mgr.switch_to(2);
        assert_eq!(mgr.active_index(), 2);
    }

    #[test]
    fn switch_to_invalid_index_no_change() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.switch_to(5);
        assert_eq!(mgr.active_index(), 0);
    }

    #[test]
    fn next_prev_tab_wraps() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());

        mgr.switch_to(0);

        mgr.next_tab();
        assert_eq!(mgr.active_index(), 1);
        mgr.next_tab();
        assert_eq!(mgr.active_index(), 2);
        mgr.next_tab();
        assert_eq!(mgr.active_index(), 0); // wrap

        mgr.prev_tab();
        assert_eq!(mgr.active_index(), 2); // wrap back
        mgr.prev_tab();
        assert_eq!(mgr.active_index(), 1);
    }

    #[test]
    fn close_tab_adjusts_active() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());

        // Active is 2 (last added). Close tab 1.
        let removed = mgr.close_tab(1);
        assert!(removed.is_some());
        assert_eq!(mgr.tab_count(), 2);
        // active was 2, index 1 was removed, so active adjusts to 1
        assert_eq!(mgr.active_index(), 1);
    }

    #[test]
    fn close_active_tab() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.switch_to(0);

        let removed = mgr.close_active();
        assert!(removed.is_some());
        assert_eq!(mgr.tab_count(), 1);
        assert_eq!(mgr.active_index(), 0);
    }

    #[test]
    fn close_last_remaining_tab() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        let removed = mgr.close_active();
        assert!(removed.is_some());
        assert_eq!(mgr.tab_count(), 0);
    }

    #[test]
    fn exited_tab_is_the_one_whose_shell_ended() {
        let mut mgr = TabManager::new();
        for _ in 0..3 {
            mgr.add_tab(dummy_tab());
        }
        assert_eq!(mgr.exited_tab(), None);

        mgr.tabs()[1].exited.store(true, Ordering::Relaxed);
        assert_eq!(mgr.exited_tab(), Some(1));

        mgr.close_tab(1);
        assert_eq!(mgr.exited_tab(), None);
        assert_eq!(mgr.tab_count(), 2);
    }

    #[test]
    fn tab_bar_info_reflects_state() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());

        mgr.set_shortcut_hint("⌘".into());

        let info = mgr.tab_bar_info();
        assert_eq!(info.titles, ["⌘1", "⌘2"]);
        assert_eq!(info.active_index, 1);
    }

    #[test]
    fn tab_title_prefixes_first_nine_tabs() {
        assert_eq!(tab_title(0, "⌘", None), "⌘1");
        assert_eq!(tab_title(0, "Alt", None), "Alt1");
        assert_eq!(tab_title(8, "⌘", None), "⌘9");
        assert_eq!(tab_title(8, "Alt", None), "Alt9");
    }

    #[test]
    fn tab_title_omits_prefix_past_ninth_tab() {
        assert_eq!(tab_title(9, "⌘", None), "10");
        assert_eq!(tab_title(9, "Alt", None), "10");
    }

    #[test]
    fn tab_title_appends_timer_text() {
        assert_eq!(tab_title(0, "Alt", Some("1.2s")), "Alt1 1.2s");
        assert_eq!(tab_title(9, "⌘", Some("3s")), "10 3s");
    }

    #[test]
    fn extract_terminal_queries_detects_known_queries() {
        let mut pending = b"\x1b[?u\x1b[c\x1b[>0c".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::Query(TerminalQuery::KittyKeyboardQuery),
                TerminalControl::Query(TerminalQuery::PrimaryDeviceAttributes),
                TerminalControl::Query(TerminalQuery::SecondaryDeviceAttributes),
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_queries_keeps_partial_sequence() {
        let mut pending = b"\x1b[>".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[>");
    }

    #[test]
    fn the_cursor_query_is_left_to_the_parser_to_keep_it_in_order() {
        // Answering it here would report where the cursor ended up after the
        // whole read, not where it was when the query came through.
        let mut pending = b"\x1b[6n".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_queries_detects_osc_color_queries_with_bel() {
        let mut pending = b"\x1b]10;?\x07\x1b]11;?\x07".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::Query(TerminalQuery::ForegroundColorQuery),
                TerminalControl::Query(TerminalQuery::BackgroundColorQuery)
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_osc52_set_clipboard_with_bel() {
        // "hello" base64 = aGVsbG8=
        let mut pending = b"\x1b]52;c;aGVsbG8=\x07".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![TerminalControl::SetClipboard("hello".to_string())]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_osc52_set_clipboard_with_st() {
        let mut pending = b"\x1b]52;c;aGVsbG8=\x1b\\".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![TerminalControl::SetClipboard("hello".to_string())]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_ignores_osc52_read_request() {
        let mut pending = b"\x1b]52;c;?\x07".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_osc52() {
        let mut pending = b"\x1b]52;c;aGVsbG8=".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b]52;c;aGVsbG8=");
    }

    #[test]
    fn base64_decode_handles_padding() {
        assert_eq!(base64_decode(b"aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode(b"Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(base64_decode(b"YQ==").unwrap(), b"a");
    }

    #[test]
    fn extract_terminal_controls_detects_kitty_push_query_pop() {
        let mut pending = b"\x1b[>7u\x1b[?u\x1b[<1u".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::KittyKeyboardPush(7),
                TerminalControl::Query(TerminalQuery::KittyKeyboardQuery),
                TerminalControl::KittyKeyboardPop(1)
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_kitty_set_modes() {
        let mut pending = b"\x1b[=7u\x1b[=2;2u\x1b[=8;3u".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::KittyKeyboardSet(7, 1),
                TerminalControl::KittyKeyboardSet(2, 2),
                TerminalControl::KittyKeyboardSet(8, 3),
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_accepts_kitty_push_without_flags() {
        let mut pending = b"\x1b[>u".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::KittyKeyboardPush(0)]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_decrqss_sgr_query() {
        let mut pending = b"\x1bP$qm\x1b\\".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![TerminalControl::Query(
                TerminalQuery::RequestStatusStringSgr
            )]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_kitty_push() {
        let mut pending = b"\x1b[>7".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[>7");
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_kitty_set() {
        let mut pending = b"\x1b[=7;".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[=7;");
    }

    #[test]
    fn kitty_keyboard_query_response_uses_runtime_flags() {
        let response = encode_terminal_query_response(
            TerminalQuery::KittyKeyboardQuery,
            (0, 0),
            7,
            test_palette(),
        );
        assert_eq!(response, "\x1b[?7u");
    }

    #[test]
    fn kitty_keyboard_state_applies_set_modes() {
        let mut state = KittyKeyboardState::default();

        state.apply_control(TerminalControl::KittyKeyboardSet(3, 1));
        assert_eq!(state.current_flags(), 3);

        state.apply_control(TerminalControl::KittyKeyboardSet(8, 2));
        assert_eq!(state.current_flags(), 11);

        state.apply_control(TerminalControl::KittyKeyboardSet(2, 3));
        assert_eq!(state.current_flags(), 9);
    }

    #[test]
    fn kitty_keyboard_state_separates_main_and_alt_screen_modes() {
        let mut state = KittyKeyboardState::default();

        state.apply_control(TerminalControl::KittyKeyboardSet(1, 1));
        state.apply_terminal_command(&growterm_types::TerminalCommand::EnterAltScreen);
        assert_eq!(state.current_flags(), 0);

        state.apply_control(TerminalControl::KittyKeyboardPush(2));
        assert_eq!(state.current_flags(), 2);

        state.apply_terminal_command(&growterm_types::TerminalCommand::LeaveAltScreen);
        assert_eq!(state.current_flags(), 1);

        state.apply_terminal_command(&growterm_types::TerminalCommand::EnterAltScreen);
        assert_eq!(state.current_flags(), 2);

        state.apply_control(TerminalControl::KittyKeyboardPop(1));
        assert_eq!(state.current_flags(), 0);
    }

    #[test]
    fn osc_query_responses_use_bel_terminator() {
        let fg = encode_terminal_query_response(
            TerminalQuery::ForegroundColorQuery,
            (0, 0),
            0,
            test_palette(),
        );
        let bg = encode_terminal_query_response(
            TerminalQuery::BackgroundColorQuery,
            (0, 0),
            0,
            test_palette(),
        );
        assert_eq!(fg, "\x1b]10;rgb:1212/3434/5656\x07");
        assert_eq!(bg, "\x1b]11;rgb:9a9a/bcbc/dede\x07");
    }

    #[test]
    fn decrqss_sgr_response_is_supported() {
        let response = encode_terminal_query_response(
            TerminalQuery::RequestStatusStringSgr,
            (0, 0),
            0,
            test_palette(),
        );
        assert_eq!(response, "\x1bP1$r0m\x1b\\");
    }

    #[test]
    fn extract_terminal_controls_detects_sync_output_begin() {
        let mut pending = b"\x1b[?2026h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::SyncOutputBegin]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_sync_output_end() {
        let mut pending = b"\x1b[?2026l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::SyncOutputEnd]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_sync_output() {
        let mut pending = b"\x1b[?2026".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[?2026");
    }

    #[test]
    fn extract_terminal_controls_detects_sync_sequences_amid_text() {
        let mut pending = b"abc\x1b[?2026hdef\x1b[?2026lghi".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::SyncOutputBegin,
                TerminalControl::SyncOutputEnd,
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_osc_color_set_sequences() {
        let mut pending = b"\x1b]10;rgb:ffff/0000/0000\x07\x1b]11;#112233\x1b\\".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::SetDefaultForegroundColor(growterm_types::Rgb::new(255, 0, 0)),
                TerminalControl::SetDefaultBackgroundColor(growterm_types::Rgb::new(17, 34, 51)),
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn tab_index_at_x_returns_none_when_single_tab() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.tab_index_at_x(50.0, 800.0), None);
    }

    #[test]
    fn tab_index_at_x_returns_correct_index() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        // screen_w=900, 3 tabs => each tab is 300px wide
        assert_eq!(mgr.tab_index_at_x(0.0, 900.0), Some(0));
        assert_eq!(mgr.tab_index_at_x(150.0, 900.0), Some(0));
        assert_eq!(mgr.tab_index_at_x(299.0, 900.0), Some(0));
        assert_eq!(mgr.tab_index_at_x(300.0, 900.0), Some(1));
        assert_eq!(mgr.tab_index_at_x(600.0, 900.0), Some(2));
        assert_eq!(mgr.tab_index_at_x(899.0, 900.0), Some(2));
    }

    fn two_tabs() -> TabManager {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr
    }

    #[test]
    fn hover_tells_the_close_button_from_the_rest_of_the_tab() {
        let mgr = two_tabs();
        // 탭 폭 400, 바 높이 30, 타이틀바 50 → 바는 y 50..80, 버튼은 탭 왼쪽 30px
        let at = |x, y| mgr.tab_hover_at(x, y, 800.0, 30.0, 50.0);
        assert_eq!(at(0.0, 60.0), Some(TabHover { index: 0, on_close: true }));
        assert_eq!(at(30.0, 60.0), Some(TabHover { index: 0, on_close: false }));
        assert_eq!(at(429.0, 60.0), Some(TabHover { index: 1, on_close: true }));
        assert_eq!(at(430.0, 60.0), Some(TabHover { index: 1, on_close: false }));
    }

    #[test]
    fn no_hover_outside_the_tab_bar() {
        let mgr = two_tabs();
        assert_eq!(mgr.tab_hover_at(10.0, 49.0, 800.0, 30.0, 50.0), None);
        assert_eq!(mgr.tab_hover_at(10.0, 80.0, 800.0, 30.0, 50.0), None);
        assert_eq!(mgr.tab_hover_at(-1.0, -1.0, 800.0, 30.0, 0.0), None);
        assert_eq!(mgr.tab_hover_at(-1.0, 10.0, 800.0, 30.0, 0.0), None);
    }

    #[test]
    fn no_close_button_on_narrow_tabs() {
        let mgr = two_tabs();
        assert_eq!(mgr.tab_hover_at(5.0, 5.0, 200.0, 30.0, 0.0), None);
    }

    #[test]
    fn no_hover_with_a_single_tab() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.tab_hover_at(5.0, 5.0, 800.0, 30.0, 0.0), None);
    }

    #[test]
    fn closing_an_inactive_tab_keeps_the_active_one() {
        let mut mgr = two_tabs();
        mgr.add_tab(dummy_tab());
        for closing in [0, 2] {
            let mut mgr2 = two_tabs();
            mgr2.add_tab(dummy_tab());
            mgr2.switch_to(1);
            let active = mgr2.active_tab().unwrap().id;
            mgr2.close_tab(closing);
            assert_eq!(mgr2.active_tab().unwrap().id, active);
        }
        // 위치가 바뀌어도 id로 같은 탭을 찾는다
        let id = mgr.tabs()[2].id;
        mgr.move_tab(2, 0);
        assert_eq!(mgr.index_of(id), Some(0));
        mgr.close_tab(0);
        assert_eq!(mgr.index_of(id), None);
    }

    /// 탭 `count`개 중 `active`를 보던 상태에서 나눈 결과:
    /// (남은 탭 id, 떼어낸 탭 id, 포커스할 칸, 남은 창의 활성 탭 id)
    fn split(count: usize, active: usize) -> Option<(Vec<u64>, Vec<u64>, usize, u64)> {
        let mut mgr = TabManager::new();
        for _ in 0..count {
            mgr.add_tab(dummy_tab());
        }
        mgr.switch_to(active);
        let split = mgr.split_into_tiles();
        let left: Vec<u64> = mgr.tabs().iter().map(|t| t.id).collect();
        let Some(split) = split else {
            assert_eq!(left.len(), count, "나누지 않으면 탭도 그대로다");
            return None;
        };
        let detached = split.detached.iter().map(|t| t.id).collect();
        Some((left, detached, split.focus, mgr.active_tab().unwrap().id))
    }

    #[test]
    fn a_single_tab_is_not_split() {
        assert_eq!(split(0, 0), None);
        assert_eq!(split(1, 0), None);
    }

    #[test]
    fn up_to_four_tabs_each_get_a_window() {
        assert_eq!(split(2, 1), Some((vec![0], vec![1], 1, 0)));
        assert_eq!(split(3, 0), Some((vec![0], vec![1, 2], 0, 0)));
        assert_eq!(split(4, 2), Some((vec![0], vec![1, 2, 3], 2, 0)));
    }

    #[test]
    fn tabs_past_the_fourth_stay_with_the_first() {
        assert_eq!(split(6, 3), Some((vec![0, 4, 5], vec![1, 2, 3], 3, 0)));
        // 남는 탭을 보고 있었어도 1번 탭을 보여 1~4번이 한눈에 보이게 한다
        assert_eq!(split(6, 5), Some((vec![0, 4, 5], vec![1, 2, 3], 0, 0)));
    }

    #[test]
    fn two_windows_go_side_by_side_and_more_fill_quarters() {
        let at = |index, count| {
            let t = tile_at(index, count);
            (t.col, t.row, t.cols, t.rows)
        };
        assert_eq!([at(0, 2), at(1, 2)], [(0, 0, 2, 1), (1, 0, 2, 1)]);
        let quarters = [(0, 0, 2, 2), (1, 0, 2, 2), (0, 1, 2, 2), (1, 1, 2, 2)];
        assert_eq!([at(0, 4), at(1, 4), at(2, 4), at(3, 4)], quarters);
        assert_eq!([at(0, 3), at(1, 3), at(2, 3)], quarters[..3]);
    }

    #[test]
    fn merged_tabs_line_up_by_window_whatever_order_they_arrive_in() {
        // 창 2에서 모은다. 창 3이 창 1보다 먼저 도착한다.
        let mut mgr = two_tabs();
        let own: Vec<u64> = mgr.tabs().iter().map(|t| t.id).collect();
        mgr.switch_to(1);
        mgr.set_origin(2);
        mgr.insert_from(3, vec![dummy_tab()]);
        assert_eq!(mgr.active_tab().unwrap().id, own[1]);
        mgr.insert_from(1, vec![dummy_tab(), dummy_tab()]);
        assert_eq!(mgr.active_tab().unwrap().id, own[1], "보던 탭을 유지한다");

        let origins: Vec<u64> = mgr.tabs().iter().map(|t| t.origin).collect();
        assert_eq!(origins, [1, 1, 2, 2, 3]);
        assert_eq!([mgr.tabs()[2].id, mgr.tabs()[3].id], own[..]);
        let mut ids: Vec<u64> = mgr.tabs().iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 5, "id가 겹치지 않는다");
    }

    #[test]
    fn splitting_and_merging_brings_the_order_back() {
        for receiver in 0..4 {
            let mut first = TabManager::new();
            for i in 0..6 {
                let mut tab = dummy_tab();
                tab.response_timer.set_enabled(i % 2 == 0);
                first.add_tab(tab);
            }
            // 탭은 옮겨질 때 id가 바뀌므로 터미널로 알아본다
            let terminals = |m: &TabManager| -> Vec<_> {
                m.tabs().iter().map(|t| Arc::as_ptr(&t.terminal)).collect()
            };
            let before = terminals(&first);
            let split = first.split_into_tiles().unwrap();
            let mut windows = vec![first];
            for tab in split.detached {
                let mut mgr = TabManager::new();
                mgr.add_tab(tab);
                windows.push(mgr);
            }
            let mut merged = windows.remove(receiver);
            merged.set_origin(receiver as u64);
            let origins = (0..4).filter(|i| *i != receiver);
            for (origin, mut window) in origins.zip(windows).collect::<Vec<_>>().into_iter().rev() {
                merged.insert_from(origin as u64, window.take_all());
            }
            assert_eq!(terminals(&merged), before, "{receiver}번 창에서 모음");
        }
    }

    #[test]
    fn taking_all_tabs_keeps_their_order() {
        let mut mgr = two_tabs();
        let ids: Vec<u64> = mgr.tabs().iter().map(|t| t.id).collect();
        let taken: Vec<u64> = mgr.take_all().iter().map(|t| t.id).collect();
        assert_eq!(taken, ids);
        assert_eq!(mgr.tab_count(), 0);
    }

    #[test]
    fn tab_index_at_x_out_of_range() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.tab_index_at_x(800.0, 800.0), None);
    }

    #[test]
    fn mouse_y_offset_no_title_bar_no_scrollback() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.mouse_y_offset(20.0, 0.0, false), 0.0);
    }

    #[test]
    fn mouse_y_offset_title_bar_no_scrollback() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        // transparent mode, no scrollback: includes title bar
        assert_eq!(mgr.mouse_y_offset(20.0, 50.0, false), 50.0);
    }

    #[test]
    fn mouse_y_offset_title_bar_with_scrollback() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.mouse_y_offset(20.0, 50.0, true), 0.0);
    }

    #[test]
    fn mouse_y_offset_tabs_plus_title_bar_no_scrollback() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        assert_eq!(mgr.mouse_y_offset(30.0, 50.0, false), 80.0);
    }

    #[test]
    fn mouse_y_offset_tabs_with_scrollback() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        // Tab bar still occupies space even with scrollback
        assert_eq!(mgr.mouse_y_offset(30.0, 50.0, true), 30.0);
    }

    #[test]
    fn term_rows_opaque_without_tab_bar() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        // 600 / 20 = 30
        assert_eq!(mgr.term_rows(600, 20.0, 30.0, 0.0), 30);
    }

    #[test]
    fn term_rows_opaque_with_tab_bar() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        // tab_bar subtracted, (600 - 30) / 20 = 28
        assert_eq!(mgr.term_rows(600, 20.0, 30.0, 0.0), 28);
    }

    #[test]
    fn term_rows_transparent_without_tab_bar() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        // title_bar subtracted, (600 - 60) / 20 = 27
        assert_eq!(mgr.term_rows(600, 20.0, 30.0, 60.0), 27);
    }

    #[test]
    fn term_rows_transparent_with_tab_bar() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        // title_bar + tab_bar subtracted, (600 - 60 - 30) / 20 = 25
        assert_eq!(mgr.term_rows(600, 20.0, 30.0, 60.0), 25);
    }

    #[test]
    fn rows_for_the_tab_bar_that_is_about_to_appear() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        // Only one tab, so the bar is hidden — but a second tab is coming and
        // the rows have to leave room for the bar it will bring.
        // (600 - 30) / 20 = 28
        assert_eq!(mgr.term_rows_with_tab_bar(600, 20.0, 30.0, 0.0), 28);
    }

    #[test]
    fn move_tab_forward() {
        // add_tab inserts after active: tabs=[0,1,2], active=2
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab()); // id=0
        mgr.add_tab(dummy_tab()); // id=1
        mgr.add_tab(dummy_tab()); // id=2
        mgr.switch_to(0); // active=0
        mgr.move_tab(0, 2);
        assert_eq!(mgr.active, 2); // active moved with tab
        assert_eq!(mgr.tabs[0].id, 1);
        assert_eq!(mgr.tabs[1].id, 2);
        assert_eq!(mgr.tabs[2].id, 0);
    }

    #[test]
    fn move_tab_backward() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab()); // id=0
        mgr.add_tab(dummy_tab()); // id=1
        mgr.add_tab(dummy_tab()); // id=2
                                  // tabs=[0,1,2], active=2
        mgr.move_tab(2, 0);
        assert_eq!(mgr.active, 0); // active moved with tab
        assert_eq!(mgr.tabs[0].id, 2);
        assert_eq!(mgr.tabs[1].id, 0);
        assert_eq!(mgr.tabs[2].id, 1);
    }

    #[test]
    fn move_tab_active_between_forward() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab()); // id=0
        mgr.add_tab(dummy_tab()); // id=1
        mgr.add_tab(dummy_tab()); // id=2
                                  // tabs=[0,1,2], active=2
        mgr.switch_to(1); // active=1
                          // move tab 0 to 2: active(1) is in (from..=to] => shifted left
        mgr.move_tab(0, 2);
        assert_eq!(mgr.active, 0);
    }

    #[test]
    fn move_tab_active_between_backward() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab()); // id=0
        mgr.add_tab(dummy_tab()); // id=1
        mgr.add_tab(dummy_tab()); // id=2
                                  // tabs=[0,1,2], active=2
        mgr.switch_to(1); // active=1
                          // move tab 2 to 0: active(1) is in [to..from) => shifted right
        mgr.move_tab(2, 0);
        assert_eq!(mgr.active, 2);
    }

    #[test]
    fn move_tab_noop_same_index() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.move_tab(0, 0);
        assert_eq!(mgr.tabs[0].id, 0);
    }

    #[test]
    fn move_tab_out_of_bounds() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        mgr.move_tab(0, 5); // should be noop
        assert_eq!(mgr.tabs[0].id, 0);
    }

    #[test]
    fn extract_terminal_controls_detects_bracketed_paste_enable() {
        let mut pending = b"\x1b[?2004h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::BracketedPasteEnable]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_bracketed_paste_disable() {
        let mut pending = b"\x1b[?2004l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::BracketedPasteDisable]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_bracketed_paste() {
        let mut pending = b"\x1b[?2004".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[?2004");
    }

    #[test]
    fn extract_terminal_controls_detects_mouse_normal_mode() {
        let mut pending = b"\x1b[?1000h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(1)]);
        assert!(pending.is_empty());

        let mut pending = b"\x1b[?1000l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(0)]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_mouse_button_mode() {
        let mut pending = b"\x1b[?1002h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(2)]);
        assert!(pending.is_empty());

        let mut pending = b"\x1b[?1002l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(0)]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_mouse_any_mode() {
        let mut pending = b"\x1b[?1003h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(3)]);
        assert!(pending.is_empty());

        let mut pending = b"\x1b[?1003l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseModeSet(0)]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_detects_mouse_sgr_mode() {
        let mut pending = b"\x1b[?1006h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseSgrEnable]);
        assert!(pending.is_empty());

        let mut pending = b"\x1b[?1006l".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(controls, vec![TerminalControl::MouseSgrDisable]);
        assert!(pending.is_empty());
    }

    #[test]
    fn extract_terminal_controls_keeps_partial_mouse_mode() {
        let mut pending = b"\x1b[?1000".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[?1000");

        let mut pending = b"\x1b[?100".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert!(controls.is_empty());
        assert_eq!(pending, b"\x1b[?100");
    }

    #[test]
    fn extract_terminal_controls_detects_combined_mouse_sequences() {
        // vim typically sends: enable any-event tracking + SGR encoding
        let mut pending = b"\x1b[?1003h\x1b[?1006h".to_vec();
        let controls = extract_terminal_controls(&mut pending);
        assert_eq!(
            controls,
            vec![
                TerminalControl::MouseModeSet(3),
                TerminalControl::MouseSgrEnable,
            ]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn click_in_tab_bar_region_is_tab_bar() {
        let mut mgr = TabManager::new();
        mgr.add_tab(dummy_tab());
        mgr.add_tab(dummy_tab());
        let cell_h: f32 = 20.0;
        // y < cell_h means tab bar area
        assert!(mgr.show_tab_bar() && (10.0_f32) < cell_h);
        // y >= cell_h means terminal area
        assert!(!(mgr.show_tab_bar() && (20.0_f32) < cell_h));
        assert!(!(mgr.show_tab_bar() && (25.0_f32) < cell_h));
    }
}
