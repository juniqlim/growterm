pub mod debug_log;

use growterm_types::{Cell, CellFlags, Color, TerminalCommand};
use unicode_width::UnicodeWidthChar;

const MAX_SCROLLBACK: usize = 10_000;

struct SavedScreen {
    cells: Vec<Vec<Cell>>,
    cursor_row: usize,
    cursor_col: usize,
    current_fg: Color,
    current_bg: Color,
    current_underline_color: Color,
    current_flags: CellFlags,
    scrollback: Vec<Vec<Cell>>,
    scroll_offset: usize,
    cursor_visible: bool,
}

pub struct Grid {
    cells: Vec<Vec<Cell>>,
    cols: usize,
    rows: usize,
    cursor_row: usize,
    cursor_col: usize,
    current_fg: Color,
    current_bg: Color,
    current_underline_color: Color,
    current_flags: CellFlags,
    scrollback: Vec<Vec<Cell>>,
    scroll_offset: usize,
    cursor_visible: bool,
    scroll_region_top: usize,
    scroll_region_bottom: usize,
    saved_cursor: Option<(usize, usize)>,
    saved_screen: Option<SavedScreen>,
    in_alt_screen: bool,
}

impl Grid {
    pub fn new(cols: u16, rows: u16) -> Self {
        let cols = cols as usize;
        let rows = rows as usize;
        Self {
            cells: vec![vec![Cell::default(); cols]; rows],
            cols,
            rows,
            cursor_row: 0,
            cursor_col: 0,
            current_fg: Color::Default,
            current_bg: Color::Default,
            current_underline_color: Color::Default,
            current_flags: CellFlags::empty(),
            scrollback: Vec::new(),
            scroll_offset: 0,
            cursor_visible: true,
            scroll_region_top: 0,
            scroll_region_bottom: rows,
            saved_cursor: None,
            saved_screen: None,
            in_alt_screen: false,
        }
    }

    pub fn cells(&self) -> &[Vec<Cell>] {
        &self.cells
    }

    pub fn cursor_pos(&self) -> (u16, u16) {
        (self.cursor_row as u16, self.cursor_col as u16)
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    pub fn apply(&mut self, cmd: &TerminalCommand) {
        match cmd {
            TerminalCommand::Print(c) => self.print(*c),
            TerminalCommand::CursorUp(n) => {
                self.cursor_row = self.cursor_row.saturating_sub(*n as usize);
            }
            TerminalCommand::CursorDown(n) => {
                self.cursor_row = (self.cursor_row + *n as usize).min(self.rows - 1);
            }
            TerminalCommand::CursorForward(n) => {
                self.cursor_col = (self.cursor_col + *n as usize).min(self.cols - 1);
            }
            TerminalCommand::CursorBack(n) => {
                self.cursor_col = self.cursor_col.saturating_sub(*n as usize);
            }
            TerminalCommand::CursorPosition { row, col } => {
                self.cursor_row = (*row as usize).saturating_sub(1).min(self.rows - 1);
                self.cursor_col = (*col as usize).saturating_sub(1).min(self.cols - 1);
            }
            TerminalCommand::SetForeground(c) => self.current_fg = *c,
            TerminalCommand::SetBackground(c) => self.current_bg = *c,
            TerminalCommand::SetBold => self.current_flags |= CellFlags::BOLD,
            TerminalCommand::SetDim => self.current_flags |= CellFlags::DIM,
            TerminalCommand::SetItalic => self.current_flags |= CellFlags::ITALIC,
            TerminalCommand::SetUnderline => self.current_flags |= CellFlags::UNDERLINE,
            TerminalCommand::SetInverse => self.current_flags |= CellFlags::INVERSE,
            TerminalCommand::SetHidden => self.current_flags |= CellFlags::HIDDEN,
            TerminalCommand::SetStrikethrough => self.current_flags |= CellFlags::STRIKETHROUGH,
            TerminalCommand::ResetBold => self.current_flags.remove(CellFlags::BOLD | CellFlags::DIM),
            TerminalCommand::ResetItalic => self.current_flags.remove(CellFlags::ITALIC),
            TerminalCommand::ResetUnderline => self.current_flags.remove(CellFlags::UNDERLINE),
            TerminalCommand::ResetInverse => self.current_flags.remove(CellFlags::INVERSE),
            TerminalCommand::ResetHidden => self.current_flags.remove(CellFlags::HIDDEN),
            TerminalCommand::ResetStrikethrough => self.current_flags.remove(CellFlags::STRIKETHROUGH),
            TerminalCommand::SetOverline => self.current_flags |= CellFlags::OVERLINE,
            TerminalCommand::ResetOverline => self.current_flags.remove(CellFlags::OVERLINE),
            TerminalCommand::SetUnderlineColor(c) => self.current_underline_color = *c,
            TerminalCommand::ResetUnderlineColor => self.current_underline_color = Color::Default,
            TerminalCommand::ResetAttributes => {
                self.current_fg = Color::Default;
                self.current_bg = Color::Default;
                self.current_underline_color = Color::Default;
                self.current_flags = CellFlags::empty();
            }
            TerminalCommand::Newline => self.newline(),
            TerminalCommand::ReverseIndex => self.reverse_index(),
            TerminalCommand::CarriageReturn => self.cursor_col = 0,
            TerminalCommand::Backspace => {
                self.cursor_col = self.cursor_col.saturating_sub(1);
            }
            TerminalCommand::Tab => {
                self.cursor_col = ((self.cursor_col / 8) + 1) * 8;
                if self.cursor_col >= self.cols {
                    self.cursor_col = self.cols - 1;
                }
            }
            TerminalCommand::BackTab(n) => {
                let stop = self.cursor_col.div_ceil(8);
                self.cursor_col = stop.saturating_sub(*n as usize) * 8;
            }
            TerminalCommand::Bell => {}
            // The grid holds no answer; the reader writes one back.
            TerminalCommand::RequestCursorPosition => {}
            TerminalCommand::ShowCursor => self.cursor_visible = true,
            TerminalCommand::HideCursor => self.cursor_visible = false,
            TerminalCommand::DeleteChars(n) => self.delete_chars(*n),
            TerminalCommand::InsertChars(n) => self.insert_chars(*n),
            TerminalCommand::EraseChars(n) => self.erase_chars(*n),
            TerminalCommand::InsertLines(n) => self.insert_lines(*n),
            TerminalCommand::DeleteLines(n) => self.delete_lines(*n),
            TerminalCommand::ScrollUp(n) => self.scroll_up_content(*n),
            TerminalCommand::ScrollDown(n) => self.scroll_down_content(*n),
            TerminalCommand::CursorColumn(col) => {
                self.cursor_col = (*col as usize).saturating_sub(1).min(self.cols - 1);
            }
            TerminalCommand::CursorRow(row) => {
                self.cursor_row = (*row as usize).saturating_sub(1).min(self.rows - 1);
            }
            TerminalCommand::SaveCursor => self.saved_cursor = Some((self.cursor_row, self.cursor_col)),
            TerminalCommand::RestoreCursor => {
                if let Some((row, col)) = self.saved_cursor {
                    self.cursor_row = row.min(self.rows - 1);
                    self.cursor_col = col.min(self.cols - 1);
                }
            }
            TerminalCommand::SetScrollRegion { top, bottom } => {
                self.set_scroll_region(*top, *bottom);
            }
            TerminalCommand::EnterAltScreen => {
                debug_log::write(|| format!("EnterAltScreen in_alt={} scrollback={} cells={}", self.in_alt_screen, self.scrollback.len(), self.cells.len()));
                self.enter_alt_screen();
            }
            TerminalCommand::LeaveAltScreen => {
                debug_log::write(|| format!("LeaveAltScreen in_alt={} scrollback={} cells={}", self.in_alt_screen, self.scrollback.len(), self.cells.len()));
                self.leave_alt_screen();
                debug_log::write(|| format!("  after leave: scrollback={} scroll_offset={}", self.scrollback.len(), self.scroll_offset));
            }
            TerminalCommand::EraseInLine(mode) => self.erase_in_line(*mode),
            TerminalCommand::EraseInDisplay(mode) => self.erase_in_display(*mode),
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let new_cols = cols as usize;
        let new_rows = rows as usize;
        let old_rows = self.rows;

        // Adjust existing rows' width
        for row in &mut self.cells {
            row.resize(new_cols, Cell::default());
        }

        if new_rows < old_rows {
            // Shrink: drop the blank rows below first, then move excess top
            // rows to scrollback (keep cursor visible)
            let blank = self.blank_rows_below().min(old_rows - new_rows);
            self.cells.truncate(old_rows - blank);
            let rows_to_remove = old_rows - blank - new_rows;
            // Don't remove more rows than cursor_row (keep cursor on screen)
            let removable = rows_to_remove.min(self.cursor_row);
            for _ in 0..removable {
                let row = self.cells.remove(0);
                if !self.in_alt_screen {
                    self.scrollback.push(row);
                }
            }
            self.cursor_row -= removable;
            // Truncate remaining excess from bottom
            self.cells.truncate(new_rows);
            // Trim scrollback if over limit
            while self.scrollback.len() > MAX_SCROLLBACK {
                self.scrollback.remove(0);
            }
        } else if new_rows > old_rows {
            // Expand: restore rows from scrollback to top (primary screen only).
            // A screen with blank rows below pushed nothing up when it shrank.
            let rows_to_add = new_rows - old_rows;
            if !self.in_alt_screen && self.blank_rows_below() == 0 {
                let restore = rows_to_add.min(self.scrollback.len());
                for _ in 0..restore {
                    let mut row = self.scrollback.pop().unwrap();
                    // 복원 행은 아직 옛 폭이므로 새 폭에 맞춘다.
                    // (아래 scrollback 폭 조정 루프는 이미 pop된 행을 놓친다)
                    row.resize(new_cols, Cell::default());
                    self.cells.insert(0, row);
                }
                self.cursor_row += restore;
            }
            // Fill remaining with blank rows at bottom
            self.cells.resize(new_rows, vec![Cell::default(); new_cols]);
        }

        self.cols = new_cols;
        self.rows = new_rows;
        // Rows restored from scrollback during expansion keep their old width,
        // so this also normalizes every row to the new column count.
        self.fit_to_size();
        // Reset scroll region on resize
        self.scroll_region_top = 0;
        self.scroll_region_bottom = self.rows;
    }

    fn print(&mut self, c: char) {
        let width = UnicodeWidthChar::width(c).unwrap_or(1);

        if width == 2 {
            // Wide char: need 2 cols. If only 1 remaining, wrap.
            if self.cursor_col + 1 >= self.cols {
                self.wrap_cursor();
            }
        }

        if self.cursor_col >= self.cols {
            self.wrap_cursor();
        }

        // Clean up wide char pairs if overwriting
        self.cleanup_overwrite(self.cursor_row, self.cursor_col);

        let flags = if width == 2 {
            self.current_flags | CellFlags::WIDE_CHAR
        } else {
            self.current_flags
        };

        self.cells[self.cursor_row][self.cursor_col] = Cell {
            character: c,
            fg: self.current_fg,
            bg: self.current_bg,
            underline_color: self.current_underline_color,
            flags,
        };
        self.cursor_col += 1;

        if width == 2 {
            // Place spacer cell
            if self.cursor_col < self.cols {
                self.cells[self.cursor_row][self.cursor_col] = Cell::default();
                self.cursor_col += 1;
            }
        }
    }

    fn cleanup_overwrite(&mut self, row: usize, col: usize) {
        let cell = self.cells[row][col];
        // Overwriting the first half of a wide char → clear its spacer
        if cell.flags.contains(CellFlags::WIDE_CHAR) && col + 1 < self.cols {
            self.cells[row][col + 1] = Cell::default();
        }
        // Overwriting a spacer (second half of wide char) → clear the wide char
        if col > 0 && self.cells[row][col - 1].flags.contains(CellFlags::WIDE_CHAR) {
            self.cells[row][col - 1] = Cell::default();
        }
    }

    fn wrap_cursor(&mut self) {
        self.cursor_col = 0;
        let bottom = self.scroll_region_bottom - 1;
        if self.cursor_row == bottom {
            self.scroll_region_up(1);
        } else if self.cursor_row + 1 >= self.rows {
            self.scroll_up();
        } else {
            self.cursor_row += 1;
        }
    }

    fn newline(&mut self) {
        let bottom = self.scroll_region_bottom - 1; // 0-indexed
        if self.cursor_row == bottom {
            self.scroll_region_up(1);
        } else if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        }
    }

    fn reverse_index(&mut self) {
        let top = self.scroll_region_top;
        if self.cursor_row == top {
            self.scroll_region_down(1);
        } else {
            self.cursor_row = self.cursor_row.saturating_sub(1);
        }
    }

    fn scroll_up(&mut self) {
        let row = self.cells.remove(0);
        if !self.in_alt_screen {
            self.push_to_scrollback(row);
        }
        self.cells.push(vec![Cell::default(); self.cols]);
    }

    /// Keep a row that left the top of the screen. A scrolled-back view stays
    /// on the lines it was showing.
    fn push_to_scrollback(&mut self, row: Vec<Cell>) {
        self.scrollback.push(row);
        if self.scrollback.len() > MAX_SCROLLBACK {
            self.scrollback.remove(0);
        }
        if self.scroll_offset > 0 {
            self.scroll_offset = (self.scroll_offset + 1).min(self.scrollback.len());
        }
    }

    fn scroll_region_up(&mut self, n: u16) {
        let top = self.scroll_region_top;
        let bottom = self.scroll_region_bottom; // exclusive
        if top == 0 && bottom == self.rows {
            // Full screen scroll - use scrollback
            for _ in 0..n {
                self.scroll_up();
            }
            return;
        }
        let n = (n as usize).min(bottom - top);
        let blank = vec![Cell::default(); self.cols];
        for _ in 0..n {
            let removed = self.cells.remove(top);
            if top == 0 && !self.in_alt_screen {
                // Line scrolled off the top of screen - save to scrollback
                self.push_to_scrollback(removed);
            }
            self.cells.insert(bottom - 1, blank.clone());
        }
    }

    fn scroll_region_down(&mut self, n: u16) {
        let top = self.scroll_region_top;
        let bottom = self.scroll_region_bottom; // exclusive
        let n = (n as usize).min(bottom - top);
        let blank = vec![Cell::default(); self.cols];
        for _ in 0..n {
            self.cells.remove(bottom - 1);
            self.cells.insert(top, blank.clone());
        }
    }

    fn set_scroll_region(&mut self, top: u16, bottom: u16) {
        if top == 0 && bottom == 0 {
            // Reset to full screen
            self.scroll_region_top = 0;
            self.scroll_region_bottom = self.rows;
        } else {
            self.scroll_region_top = (top as usize).saturating_sub(1);
            self.scroll_region_bottom = (bottom as usize).min(self.rows);
        }
    }

    fn enter_alt_screen(&mut self) {
        self.saved_screen = Some(SavedScreen {
            cells: self.cells.clone(),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
            current_fg: self.current_fg,
            current_bg: self.current_bg,
            current_underline_color: self.current_underline_color,
            current_flags: self.current_flags,
            scrollback: std::mem::take(&mut self.scrollback),
            scroll_offset: self.scroll_offset,
            cursor_visible: self.cursor_visible,
        });
        self.cells = vec![vec![Cell::default(); self.cols]; self.rows];
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_offset = 0;
        self.in_alt_screen = true;
    }

    fn leave_alt_screen(&mut self) {
        if let Some(saved) = self.saved_screen.take() {
            // Discard alt screen scrollback - standard terminals do not
            // merge alt screen output into the primary scrollback buffer.
            self.cells = saved.cells;
            self.cursor_row = saved.cursor_row;
            self.cursor_col = saved.cursor_col;
            self.current_fg = saved.current_fg;
            self.current_bg = saved.current_bg;
            self.current_underline_color = saved.current_underline_color;
            self.current_flags = saved.current_flags;
            self.scrollback = saved.scrollback;
            self.scroll_offset = saved.scroll_offset;
            self.cursor_visible = saved.cursor_visible;
            // The window may have been resized while the alt screen was up, so
            // what was saved is the wrong shape for the grid it returns to.
            self.fit_to_size();
        }
        self.in_alt_screen = false;
    }

    /// How many rows at the bottom are untouched, below both the cursor and
    /// anything written.
    fn blank_rows_below(&self) -> usize {
        self.cells[self.cursor_row + 1..]
            .iter()
            .rev()
            .take_while(|row| row.iter().all(|cell| *cell == Cell::default()))
            .count()
    }

    /// Force cells, scrollback and the cursor back inside `rows` x `cols`.
    fn fit_to_size(&mut self) {
        self.cells
            .resize(self.rows, vec![Cell::default(); self.cols]);
        for row in self.cells.iter_mut().chain(self.scrollback.iter_mut()) {
            row.resize(self.cols, Cell::default());
        }
        self.cursor_row = self.cursor_row.min(self.rows - 1);
        self.cursor_col = self.cursor_col.min(self.cols - 1);
        self.scroll_offset = self.scroll_offset.min(self.scrollback.len());
    }

    fn insert_lines(&mut self, n: u16) {
        let n = n as usize;
        let bottom = self.scroll_region_bottom;
        let row = self.cursor_row;
        let blank = vec![Cell::default(); self.cols];
        for _ in 0..n.min(bottom - row) {
            if bottom <= self.cells.len() {
                self.cells.remove(bottom - 1);
            }
            self.cells.insert(row, blank.clone());
        }
    }

    fn delete_lines(&mut self, n: u16) {
        let n = n as usize;
        let bottom = self.scroll_region_bottom;
        let row = self.cursor_row;
        let blank = vec![Cell::default(); self.cols];
        for _ in 0..n.min(bottom - row) {
            self.cells.remove(row);
            self.cells.insert(bottom - 1, blank.clone());
        }
    }

    fn scroll_up_content(&mut self, n: u16) {
        self.scroll_region_up(n);
    }

    fn scroll_down_content(&mut self, n: u16) {
        self.scroll_region_down(n);
    }

    fn insert_chars(&mut self, n: u16) {
        let n = n as usize;
        let row = self.cursor_row;
        let col = self.cursor_col;
        let blank = self.blank_cell();
        // Shift right from end
        for i in (col..self.cols).rev() {
            if i >= col + n {
                self.cells[row][i] = self.cells[row][i - n];
            } else {
                self.cells[row][i] = blank;
            }
        }
    }

    fn erase_chars(&mut self, n: u16) {
        let n = n as usize;
        let row = self.cursor_row;
        let col = self.cursor_col;
        let blank = self.blank_cell();
        for i in col..(col + n).min(self.cols) {
            self.cells[row][i] = blank;
        }
    }

    pub fn scroll_up_view(&mut self, lines: usize) {
        self.scroll_offset = (self.scroll_offset + lines).min(self.scrollback.len());
    }

    pub fn scroll_down_view(&mut self, lines: usize) {
        self.scroll_offset = self.scroll_offset.saturating_sub(lines);
    }

    pub fn reset_scroll(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub fn set_scroll_offset(&mut self, offset: usize) {
        self.scroll_offset = offset.min(self.scrollback.len());
    }

    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    pub fn scrollback(&self) -> &[Vec<Cell>] {
        &self.scrollback
    }

    /// The scrollback and the screen, oldest first. While a full-screen program
    /// is up, these are the rows it will leave behind, not the ones it draws.
    pub fn primary_rows(&self) -> impl Iterator<Item = &Vec<Cell>> {
        let (scrollback, cells) = match &self.saved_screen {
            Some(saved) => (&saved.scrollback, &saved.cells),
            None => (&self.scrollback, &self.cells),
        };
        scrollback.iter().chain(cells)
    }

    /// The rows on screen now, counted from the oldest row of the scrollback.
    pub fn visible_rows(&self) -> std::ops::Range<usize> {
        let first = self.scrollback.len().saturating_sub(self.scroll_offset);
        first..first + self.rows
    }

    /// Scroll just far enough to bring the row on screen.
    pub fn scroll_to_show(&mut self, row: usize) {
        let visible = self.visible_rows();
        if row < visible.start {
            self.set_scroll_offset(self.scrollback.len().saturating_sub(row));
        } else if row >= visible.end {
            self.set_scroll_offset(self.scrollback.len().saturating_sub(row + 1 - self.rows));
        }
    }

    /// Bring the row to the middle of the screen, unless it is on screen already.
    pub fn scroll_to_center(&mut self, row: usize) {
        if !self.visible_rows().contains(&row) {
            self.set_scroll_offset((self.scrollback.len() + self.rows / 2).saturating_sub(row));
        }
    }

    pub fn visible_cells(&self) -> std::borrow::Cow<'_, Vec<Vec<Cell>>> {
        if self.scroll_offset == 0 {
            return std::borrow::Cow::Borrowed(&self.cells);
        }
        if self.in_alt_screen {
            debug_log::write(|| format!("WARNING: visible_cells with scroll_offset={} in alt screen, scrollback={}", self.scroll_offset, self.scrollback.len()));
        }
        let mut result: Vec<Vec<Cell>> = self.scrollback[self.visible_rows().start..].to_vec();
        let screen_rows_needed = self.rows - result.len().min(self.rows);
        result.extend_from_slice(&self.cells[..screen_rows_needed]);
        result.truncate(self.rows);
        std::borrow::Cow::Owned(result)
    }

    fn blank_cell(&self) -> Cell {
        Cell {
            character: ' ',
            fg: Color::Default,
            bg: self.current_bg,
            underline_color: Color::Default,
            flags: CellFlags::empty(),
        }
    }

    fn delete_chars(&mut self, n: u16) {
        let n = n as usize;
        let row = self.cursor_row;
        let col = self.cursor_col;
        let blank = self.blank_cell();
        for i in col..self.cols {
            if i + n < self.cols {
                self.cells[row][i] = self.cells[row][i + n];
            } else {
                self.cells[row][i] = blank;
            }
        }
    }

    fn erase_in_line(&mut self, mode: u16) {
        let row = self.cursor_row;
        let blank = self.blank_cell();
        match mode {
            0 => {
                for col in self.cursor_col..self.cols {
                    self.cells[row][col] = blank;
                }
            }
            1 => {
                // The cursor sits one past the last column while a wrap is
                // pending, and that column does not exist.
                let end = (self.cursor_col + 1).min(self.cols);
                for col in 0..end {
                    self.cells[row][col] = blank;
                }
            }
            2 => {
                for col in 0..self.cols {
                    self.cells[row][col] = blank;
                }
            }
            _ => {}
        }
    }

    fn erase_in_display(&mut self, mode: u16) {
        let blank = self.blank_cell();
        match mode {
            0 => {
                // Erase from cursor to end
                self.erase_in_line(0);
                for row in (self.cursor_row + 1)..self.rows {
                    for col in 0..self.cols {
                        self.cells[row][col] = blank;
                    }
                }
            }
            1 => {
                // Erase from start to cursor
                for row in 0..self.cursor_row {
                    for col in 0..self.cols {
                        self.cells[row][col] = blank;
                    }
                }
                self.erase_in_line(1);
            }
            2 => {
                for row in 0..self.rows {
                    for col in 0..self.cols {
                        self.cells[row][col] = blank;
                    }
                }
            }
            3 => {
                // `clear` ends with this. Erasing the screen alone leaves the
                // whole session one scroll away, which is not what it means.
                self.scrollback.clear();
                self.scroll_offset = 0;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod grid_tests;
