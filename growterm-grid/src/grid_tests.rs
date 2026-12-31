use crate::{Grid, MAX_SCROLLBACK};
use growterm_types::{Cell, CellFlags, Color, Rgb, TerminalCommand};

// === Step 1: Grid::new + cells() ===

#[test]
fn new_grid_has_correct_dimensions() {
    let grid = Grid::new(80, 24);
    let cells = grid.cells();
    assert_eq!(cells.len(), 24);
    for row in cells {
        assert_eq!(row.len(), 80);
    }
}

#[test]
fn new_grid_all_cells_are_default() {
    let grid = Grid::new(10, 5);
    for row in grid.cells() {
        for cell in row {
            assert_eq!(*cell, Cell::default());
        }
    }
}

// === Step 2: Print(char) - ASCII ===

#[test]
fn print_ascii_places_char_at_cursor() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    assert_eq!(grid.cells()[0][0].character, 'A');
    // cursor should have advanced
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[0][1].character, 'B');
}

#[test]
fn print_ascii_wraps_at_end_of_line() {
    let mut grid = Grid::new(3, 2);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Print('B'));
    grid.apply(&TerminalCommand::Print('C'));
    // Should wrap to next line
    grid.apply(&TerminalCommand::Print('D'));
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, 'B');
    assert_eq!(grid.cells()[0][2].character, 'C');
    assert_eq!(grid.cells()[1][0].character, 'D');
}

#[test]
fn print_ascii_multiple_chars_sequence() {
    let mut grid = Grid::new(80, 24);
    for c in "Hello".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    assert_eq!(grid.cells()[0][0].character, 'H');
    assert_eq!(grid.cells()[0][1].character, 'e');
    assert_eq!(grid.cells()[0][2].character, 'l');
    assert_eq!(grid.cells()[0][3].character, 'l');
    assert_eq!(grid.cells()[0][4].character, 'o');
}

// === Step 3: Print(char) - Wide chars + spacer ===

#[test]
fn print_wide_char_sets_flag_and_spacer() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('한'));
    assert_eq!(grid.cells()[0][0].character, '한');
    assert!(grid.cells()[0][0].flags.contains(CellFlags::WIDE_CHAR));
    // spacer cell at col 1
    assert_eq!(grid.cells()[0][1].character, ' ');
    assert!(grid.cells()[0][1].flags.is_empty());
}

#[test]
fn print_wide_char_cursor_advances_by_two() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('한'));
    grid.apply(&TerminalCommand::Print('A'));
    assert_eq!(grid.cells()[0][2].character, 'A');
}

#[test]
fn wide_char_wraps_when_one_col_remaining() {
    let mut grid = Grid::new(3, 2);
    grid.apply(&TerminalCommand::Print('A')); // col 0
    grid.apply(&TerminalCommand::Print('B')); // col 1
    // 1 col remaining, wide char should wrap to next line
    grid.apply(&TerminalCommand::Print('한'));
    assert_eq!(grid.cells()[0][2].character, ' '); // col 2 stays default
    assert_eq!(grid.cells()[1][0].character, '한');
    assert!(grid.cells()[1][0].flags.contains(CellFlags::WIDE_CHAR));
    assert_eq!(grid.cells()[1][1].character, ' '); // spacer
}

#[test]
fn narrow_overwrite_on_wide_clears_spacer() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('한')); // col 0 wide, col 1 spacer
    // Move cursor back to col 0
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 1 });
    grid.apply(&TerminalCommand::Print('X')); // overwrite col 0
    assert_eq!(grid.cells()[0][0].character, 'X');
    assert!(!grid.cells()[0][0].flags.contains(CellFlags::WIDE_CHAR));
    // spacer at col 1 should be cleared to default
    assert_eq!(grid.cells()[0][1].character, ' ');
    assert!(grid.cells()[0][1].flags.is_empty());
}

#[test]
fn narrow_overwrite_on_spacer_clears_wide_char() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('한')); // col 0 wide, col 1 spacer
    // Move cursor to col 1 (the spacer)
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 2 });
    grid.apply(&TerminalCommand::Print('Y')); // overwrite col 1 (spacer)
    // col 0 should be cleared since its wide pair was broken
    assert_eq!(grid.cells()[0][0].character, ' ');
    assert!(!grid.cells()[0][0].flags.contains(CellFlags::WIDE_CHAR));
    assert_eq!(grid.cells()[0][1].character, 'Y');
}

// === Step 4: Attribute state ===

#[test]
fn set_foreground_applies_to_printed_cell() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetForeground(Color::Rgb(Rgb::new(255, 0, 0))));
    grid.apply(&TerminalCommand::Print('R'));
    assert_eq!(grid.cells()[0][0].fg, Color::Rgb(Rgb::new(255, 0, 0)));
}

#[test]
fn set_background_applies_to_printed_cell() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBackground(Color::Rgb(Rgb::new(0, 0, 255))));
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[0][0].bg, Color::Rgb(Rgb::new(0, 0, 255)));
}

#[test]
fn set_bold_flag_applies_to_printed_cell() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBold);
    grid.apply(&TerminalCommand::Print('B'));
    assert!(grid.cells()[0][0].flags.contains(CellFlags::BOLD));
}

#[test]
fn multiple_flags_combine() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBold);
    grid.apply(&TerminalCommand::SetItalic);
    grid.apply(&TerminalCommand::SetUnderline);
    grid.apply(&TerminalCommand::Print('X'));
    let flags = grid.cells()[0][0].flags;
    assert!(flags.contains(CellFlags::BOLD));
    assert!(flags.contains(CellFlags::ITALIC));
    assert!(flags.contains(CellFlags::UNDERLINE));
}

#[test]
fn reset_attributes_clears_all() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBold);
    grid.apply(&TerminalCommand::SetForeground(Color::Indexed(1)));
    grid.apply(&TerminalCommand::ResetAttributes);
    grid.apply(&TerminalCommand::Print('N'));
    let cell = &grid.cells()[0][0];
    assert_eq!(cell.fg, Color::Default);
    assert_eq!(cell.bg, Color::Default);
    assert!(cell.flags.is_empty());
}

#[test]
fn overline_flag() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetOverline);
    grid.apply(&TerminalCommand::Print('O'));
    assert!(grid.cells()[0][0].flags.contains(CellFlags::OVERLINE));
    grid.apply(&TerminalCommand::ResetOverline);
    grid.apply(&TerminalCommand::Print('N'));
    assert!(!grid.cells()[0][1].flags.contains(CellFlags::OVERLINE));
}

#[test]
fn underline_color_applied() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetUnderlineColor(Color::Rgb(Rgb::new(255, 0, 0))));
    grid.apply(&TerminalCommand::Print('R'));
    assert_eq!(grid.cells()[0][0].underline_color, Color::Rgb(Rgb::new(255, 0, 0)));
    grid.apply(&TerminalCommand::ResetUnderlineColor);
    grid.apply(&TerminalCommand::Print('D'));
    assert_eq!(grid.cells()[0][1].underline_color, Color::Default);
}

#[test]
fn reset_attributes_clears_overline_and_underline_color() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetOverline);
    grid.apply(&TerminalCommand::SetUnderlineColor(Color::Indexed(196)));
    grid.apply(&TerminalCommand::ResetAttributes);
    grid.apply(&TerminalCommand::Print('X'));
    let cell = &grid.cells()[0][0];
    assert!(!cell.flags.contains(CellFlags::OVERLINE));
    assert_eq!(cell.underline_color, Color::Default);
}

// === Step 5: Cursor movement ===

#[test]
fn cursor_position_one_indexed() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 5 });
    grid.apply(&TerminalCommand::Print('X'));
    assert_eq!(grid.cells()[2][4].character, 'X');
}

#[test]
fn cursor_up() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorPosition { row: 5, col: 1 });
    grid.apply(&TerminalCommand::CursorUp(2));
    grid.apply(&TerminalCommand::Print('U'));
    assert_eq!(grid.cells()[2][0].character, 'U');
}

#[test]
fn cursor_down() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorDown(3));
    grid.apply(&TerminalCommand::Print('D'));
    assert_eq!(grid.cells()[3][0].character, 'D');
}

#[test]
fn cursor_forward() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorForward(5));
    grid.apply(&TerminalCommand::Print('F'));
    assert_eq!(grid.cells()[0][5].character, 'F');
}

#[test]
fn cursor_back() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorForward(5));
    grid.apply(&TerminalCommand::CursorBack(2));
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[0][3].character, 'B');
}

#[test]
fn cursor_up_clamps_at_top() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorUp(100));
    grid.apply(&TerminalCommand::Print('T'));
    assert_eq!(grid.cells()[0][0].character, 'T');
}

#[test]
fn cursor_down_clamps_at_bottom() {
    let mut grid = Grid::new(80, 5);
    grid.apply(&TerminalCommand::CursorDown(100));
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[4][0].character, 'B');
}

#[test]
fn cursor_forward_clamps_at_right() {
    let mut grid = Grid::new(10, 5);
    grid.apply(&TerminalCommand::CursorForward(100));
    grid.apply(&TerminalCommand::Print('R'));
    assert_eq!(grid.cells()[0][9].character, 'R');
}

#[test]
fn cursor_back_clamps_at_left() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorBack(100));
    grid.apply(&TerminalCommand::Print('L'));
    assert_eq!(grid.cells()[0][0].character, 'L');
}

#[test]
fn cursor_position_clamps_to_grid() {
    let mut grid = Grid::new(10, 5);
    grid.apply(&TerminalCommand::CursorPosition { row: 100, col: 100 });
    grid.apply(&TerminalCommand::Print('C'));
    assert_eq!(grid.cells()[4][9].character, 'C');
}

// === Step 6: Newline, CR, Backspace, Tab, Bell ===

#[test]
fn newline_moves_cursor_down() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Newline);
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[1][1].character, 'B');
}

#[test]
fn newline_scrolls_at_bottom() {
    let mut grid = Grid::new(5, 3);
    // Fill 3 rows (CR+LF to move to next line)
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "CCCCC".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // Now at bottom (row 2). Newline should scroll.
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    grid.apply(&TerminalCommand::Print('D'));
    // Row 0 should now be what was row 1 (BBBBB)
    assert_eq!(grid.cells()[0][0].character, 'B');
    // Row 1 should now be what was row 2 (CCCCC)
    assert_eq!(grid.cells()[1][0].character, 'C');
    // Row 2 should have D at col 0
    assert_eq!(grid.cells()[2][0].character, 'D');
}

#[test]
fn carriage_return_resets_column() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Print('B'));
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Print('X'));
    assert_eq!(grid.cells()[0][0].character, 'X');
    assert_eq!(grid.cells()[0][1].character, 'B');
}

#[test]
fn backspace_moves_cursor_back_no_erase() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Print('B'));
    grid.apply(&TerminalCommand::Backspace);
    grid.apply(&TerminalCommand::Print('C'));
    // B should be overwritten with C
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, 'C');
}

#[test]
fn backspace_clamps_at_zero() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Backspace);
    grid.apply(&TerminalCommand::Print('Z'));
    assert_eq!(grid.cells()[0][0].character, 'Z');
}

#[test]
fn delete_chars_shifts_left_and_fills_blank() {
    let mut grid = Grid::new(80, 24);
    // Write "ABCDE"
    for c in "ABCDE".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // Move cursor to col 1 (B)
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 2 });
    // Delete 2 chars at cursor
    grid.apply(&TerminalCommand::DeleteChars(2));
    // B,C removed; D,E shift left
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, 'D');
    assert_eq!(grid.cells()[0][2].character, 'E');
    assert_eq!(grid.cells()[0][3].character, ' ');
    assert_eq!(grid.cells()[0][4].character, ' ');
}

#[test]
fn delete_chars_at_end_clears() {
    let mut grid = Grid::new(80, 24);
    for c in "AB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // cursor at col 1
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 2 });
    grid.apply(&TerminalCommand::DeleteChars(5));
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, ' ');
}

#[test]
fn tab_advances_to_next_tabstop() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Tab);
    grid.apply(&TerminalCommand::Print('B'));
    // Tab from col 1 should go to col 8
    assert_eq!(grid.cells()[0][8].character, 'B');
}

#[test]
fn tab_from_tabstop_goes_to_next() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Tab); // col 0 → col 8
    grid.apply(&TerminalCommand::Tab); // col 8 → col 16
    grid.apply(&TerminalCommand::Print('T'));
    assert_eq!(grid.cells()[0][16].character, 'T');
}

#[test]
fn back_tab_returns_to_previous_tabstop() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorColumn(50));
    grid.apply(&TerminalCommand::BackTab(1));
    assert_eq!(grid.cursor_pos(), (0, 48));
    // Already on a tab stop: goes to the one before it
    grid.apply(&TerminalCommand::BackTab(2));
    assert_eq!(grid.cursor_pos(), (0, 32));
}

#[test]
fn back_tab_stops_at_first_column() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorColumn(10));
    grid.apply(&TerminalCommand::BackTab(5));
    assert_eq!(grid.cursor_pos(), (0, 0));
}

#[test]
fn bell_is_noop() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Bell);
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, 'B');
}

// === Step 7: Erase ===

#[test]
fn erase_in_line_cursor_to_end() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDEFGHIJ".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 4 }); // 0-indexed col 3
    grid.apply(&TerminalCommand::EraseInLine(0));
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, 'B');
    assert_eq!(grid.cells()[0][2].character, 'C');
    assert_eq!(grid.cells()[0][3].character, ' '); // erased
    assert_eq!(grid.cells()[0][9].character, ' '); // erased
}

#[test]
fn erase_in_line_start_to_cursor() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDEFGHIJ".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 4 }); // 0-indexed col 3
    grid.apply(&TerminalCommand::EraseInLine(1));
    assert_eq!(grid.cells()[0][0].character, ' '); // erased
    assert_eq!(grid.cells()[0][3].character, ' '); // erased (inclusive)
    assert_eq!(grid.cells()[0][4].character, 'E');
    assert_eq!(grid.cells()[0][9].character, 'J');
}

#[test]
fn erase_in_line_entire_line() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDEFGHIJ".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 4 });
    grid.apply(&TerminalCommand::EraseInLine(2));
    for i in 0..10 {
        assert_eq!(grid.cells()[0][i].character, ' ');
    }
}

#[test]
fn erase_in_display_cursor_to_end() {
    let mut grid = Grid::new(5, 3);
    // Fill all
    for r in 0..3 {
        grid.apply(&TerminalCommand::CursorPosition { row: r + 1, col: 1 });
        for c in "ABCDE".chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 3 }); // row 1, col 2
    grid.apply(&TerminalCommand::EraseInDisplay(0));
    // row 0 should be untouched
    assert_eq!(grid.cells()[0][0].character, 'A');
    // row 1, col 0-1 untouched
    assert_eq!(grid.cells()[1][0].character, 'A');
    assert_eq!(grid.cells()[1][1].character, 'B');
    // row 1, col 2+ erased
    assert_eq!(grid.cells()[1][2].character, ' ');
    // row 2 fully erased
    assert_eq!(grid.cells()[2][0].character, ' ');
}

#[test]
fn reverse_index_moves_cursor_up() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 1 });
    grid.apply(&TerminalCommand::ReverseIndex);
    grid.apply(&TerminalCommand::Print('X'));
    assert_eq!(grid.cells()[1][0].character, 'X');
}

#[test]
fn reverse_index_at_top_of_scroll_region_scrolls_region_down() {
    let mut grid = Grid::new(5, 4);
    for (r, ch) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    grid.apply(&TerminalCommand::SetScrollRegion { top: 2, bottom: 4 });
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::ReverseIndex);

    let row1: String = grid.cells()[1].iter().map(|c| c.character).collect();
    let row2: String = grid.cells()[2].iter().map(|c| c.character).collect();
    let row3: String = grid.cells()[3].iter().map(|c| c.character).collect();
    assert_eq!(row1.trim_end(), "");
    assert_eq!(row2.trim_end(), "BBBBB");
    assert_eq!(row3.trim_end(), "CCCCC");
}

#[test]
fn erase_in_display_start_to_cursor() {
    let mut grid = Grid::new(5, 3);
    for r in 0..3 {
        grid.apply(&TerminalCommand::CursorPosition { row: r + 1, col: 1 });
        for c in "ABCDE".chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 3 }); // row 1, col 2
    grid.apply(&TerminalCommand::EraseInDisplay(1));
    // row 0 fully erased
    assert_eq!(grid.cells()[0][0].character, ' ');
    // row 1, col 0-2 erased (inclusive)
    assert_eq!(grid.cells()[1][0].character, ' ');
    assert_eq!(grid.cells()[1][2].character, ' ');
    // row 1, col 3+ untouched
    assert_eq!(grid.cells()[1][3].character, 'D');
    // row 2 untouched
    assert_eq!(grid.cells()[2][0].character, 'A');
}

#[test]
fn erase_in_display_entire_screen() {
    let mut grid = Grid::new(5, 3);
    for r in 0..3 {
        grid.apply(&TerminalCommand::CursorPosition { row: r + 1, col: 1 });
        for c in "ABCDE".chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
    }
    grid.apply(&TerminalCommand::EraseInDisplay(2));
    for r in 0..3 {
        for c in 0..5 {
            assert_eq!(grid.cells()[r][c], Cell::default());
        }
    }
}

/// `clear` ends with ESC[3J. Without it the screen looks empty and one scroll
/// up brings the whole session back.
#[test]
fn erase_in_display_3_drops_the_scrollback() {
    let mut grid = Grid::new(5, 2);
    for _ in 0..6 {
        grid.apply(&TerminalCommand::Print('x'));
        grid.apply(&TerminalCommand::Newline);
    }
    assert!(grid.scrollback_len() > 0, "expected scrollback to fill");
    grid.scroll_up_view(2);
    assert!(grid.scroll_offset() > 0, "expected to be scrolled back");

    grid.apply(&TerminalCommand::EraseInDisplay(3));

    assert_eq!(grid.scrollback_len(), 0);
    assert_eq!(grid.scroll_offset(), 0, "nothing left to look back at");
}

// === Erase preserves current background color ===

#[test]
fn erase_in_line_preserves_current_bg() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDE".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // Set background to blue, then erase from cursor to end
    grid.apply(&TerminalCommand::SetBackground(Color::Rgb(Rgb::new(0, 0, 255))));
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 3 }); // col 2
    grid.apply(&TerminalCommand::EraseInLine(0));
    // Erased cells should have blue background
    assert_eq!(grid.cells()[0][2].bg, Color::Rgb(Rgb::new(0, 0, 255)));
    assert_eq!(grid.cells()[0][9].bg, Color::Rgb(Rgb::new(0, 0, 255)));
    // Non-erased cells should keep original bg
    assert_eq!(grid.cells()[0][0].bg, Color::Default);
}

#[test]
fn erase_in_line_start_to_cursor_preserves_bg() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDEFGHIJ".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::SetBackground(Color::Indexed(1)));
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 4 }); // col 3
    grid.apply(&TerminalCommand::EraseInLine(1));
    // Erased cells (0..=3) should have indexed(1) bg
    assert_eq!(grid.cells()[0][0].bg, Color::Indexed(1));
    assert_eq!(grid.cells()[0][3].bg, Color::Indexed(1));
    // Non-erased cells keep original bg
    assert_eq!(grid.cells()[0][4].bg, Color::Default);
}

#[test]
fn erase_in_display_preserves_current_bg() {
    let mut grid = Grid::new(5, 3);
    for r in 0..3 {
        grid.apply(&TerminalCommand::CursorPosition { row: r + 1, col: 1 });
        for c in "ABCDE".chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
    }
    grid.apply(&TerminalCommand::SetBackground(Color::Rgb(Rgb::new(50, 50, 50))));
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 3 }); // row 1, col 2
    grid.apply(&TerminalCommand::EraseInDisplay(0));
    // Erased cells should have the set bg
    assert_eq!(grid.cells()[1][2].bg, Color::Rgb(Rgb::new(50, 50, 50)));
    assert_eq!(grid.cells()[2][0].bg, Color::Rgb(Rgb::new(50, 50, 50)));
    // Non-erased cells keep original bg
    assert_eq!(grid.cells()[0][0].bg, Color::Default);
}

#[test]
fn erase_with_default_bg_uses_default() {
    let mut grid = Grid::new(5, 1);
    for c in "ABCDE".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // current_bg is Default, erase should use default bg
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 1 });
    grid.apply(&TerminalCommand::EraseInLine(0));
    assert_eq!(grid.cells()[0][0].bg, Color::Default);
}

// === Step 8: Resize ===

#[test]
fn resize_expand_fills_with_default() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::Print('A'));
    grid.resize(10, 5);
    let cells = grid.cells();
    assert_eq!(cells.len(), 5);
    assert_eq!(cells[0].len(), 10);
    assert_eq!(cells[0][0].character, 'A');
    assert_eq!(cells[0][5], Cell::default());
    assert_eq!(cells[3][0], Cell::default());
}

#[test]
fn resize_shrink_truncates() {
    let mut grid = Grid::new(10, 5);
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 8 });
    grid.apply(&TerminalCommand::Print('Z'));
    grid.resize(5, 3);
    let cells = grid.cells();
    assert_eq!(cells.len(), 3);
    assert_eq!(cells[0].len(), 5);
}

#[test]
fn resize_clamps_cursor() {
    let mut grid = Grid::new(10, 10);
    grid.apply(&TerminalCommand::CursorPosition { row: 8, col: 8 }); // row 7, col 7
    grid.resize(5, 5);
    grid.apply(&TerminalCommand::Print('C'));
    // 2 blank rows below dropped, 3 top rows moved to scrollback:
    // cursor_row 7->4, col clamped to 4
    assert_eq!(grid.cells()[4][4].character, 'C');
}

// === Step 9: cursor_pos ===

#[test]
fn cursor_pos_initial() {
    let grid = Grid::new(80, 24);
    assert_eq!(grid.cursor_pos(), (0, 0));
}

#[test]
fn cursor_pos_after_print() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Print('B'));
    assert_eq!(grid.cursor_pos(), (0, 2));
}

#[test]
fn cursor_pos_after_cursor_position() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorPosition { row: 5, col: 10 });
    assert_eq!(grid.cursor_pos(), (4, 9));
}

// === SGR individual reset codes ===

#[test]
fn reset_inverse_clears_inverse_flag() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetInverse);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::ResetInverse);
    grid.apply(&TerminalCommand::Print('B'));

    assert!(grid.cells()[0][0].flags.contains(CellFlags::INVERSE));
    assert!(!grid.cells()[0][1].flags.contains(CellFlags::INVERSE));
}

#[test]
fn reset_bold_clears_bold_and_dim() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBold);
    grid.apply(&TerminalCommand::SetDim);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::ResetBold);
    grid.apply(&TerminalCommand::Print('B'));

    let a = grid.cells()[0][0].flags;
    assert!(a.contains(CellFlags::BOLD));
    assert!(a.contains(CellFlags::DIM));
    let b = grid.cells()[0][1].flags;
    assert!(!b.contains(CellFlags::BOLD));
    assert!(!b.contains(CellFlags::DIM));
}

#[test]
fn reset_individual_preserves_other_flags() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::SetBold);
    grid.apply(&TerminalCommand::SetInverse);
    grid.apply(&TerminalCommand::ResetInverse);
    grid.apply(&TerminalCommand::Print('X'));

    let flags = grid.cells()[0][0].flags;
    assert!(flags.contains(CellFlags::BOLD));
    assert!(!flags.contains(CellFlags::INVERSE));
}

// === Scrollback buffer ===

#[test]
fn scroll_up_saves_row_to_scrollback() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // Newline at bottom triggers scroll_up
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // "AAAAA" should be in scrollback
    assert_eq!(grid.scrollback_len(), 1);
    assert_eq!(grid.cells()[0][0].character, 'B');
}

#[test]
fn scrollback_max_size_trims_oldest() {
    let mut grid = Grid::new(3, 1);
    // Each newline at bottom scrolls up, pushing the current row to scrollback
    for i in 0..(MAX_SCROLLBACK + 100) {
        let c = if i % 2 == 0 { 'A' } else { 'B' };
        grid.apply(&TerminalCommand::CarriageReturn);
        grid.apply(&TerminalCommand::Print(c));
        grid.apply(&TerminalCommand::Newline);
    }
    assert!(grid.scrollback_len() <= MAX_SCROLLBACK);
}

#[test]
fn visible_cells_at_offset_zero_returns_current() {
    let mut grid = Grid::new(5, 2);
    grid.apply(&TerminalCommand::Print('A'));
    let vis = grid.visible_cells();
    assert_eq!(vis.len(), 2);
    assert_eq!(vis[0][0].character, 'A');
}

#[test]
fn visible_cells_with_scroll_offset_shows_scrollback() {
    let mut grid = Grid::new(5, 2);
    // Row "AAAAA"
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // Row "BBBBB"
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // Row "CCCCC" now on screen row 0, "AAAAA" in scrollback
    for c in "CCCCC".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    // scrollback has "AAAAA", cells has ["BBBBB", "CCCCC"]
    assert_eq!(grid.scroll_offset(), 0);
    assert_eq!(grid.visible_rows(), 1..3);
    grid.scroll_up_view(1);
    assert_eq!(grid.scroll_offset(), 1);
    assert_eq!(grid.visible_rows(), 0..2);
    let vis = grid.visible_cells();
    assert_eq!(vis.len(), 2);
    // Should see "AAAAA" and "BBBBB"
    assert_eq!(vis[0][0].character, 'A');
    assert_eq!(vis[1][0].character, 'B');
}

#[test]
fn scrolling_to_a_row_moves_only_when_it_is_out_of_sight() {
    let mut grid = Grid::new(5, 4);
    for _ in 0..13 {
        grid.apply(&TerminalCommand::Newline);
    }
    assert_eq!(grid.visible_rows(), 10..14);

    for (row, visible) in [(12, 10..14), (5, 5..9), (7, 5..9), (9, 6..10)] {
        grid.scroll_to_show(row);
        assert_eq!(grid.visible_rows(), visible, "show row {row}");
    }
    for (row, visible) in [(8, 6..10), (4, 2..6), (0, 0..4), (13, 10..14)] {
        grid.scroll_to_center(row);
        assert_eq!(grid.visible_rows(), visible, "center row {row}");
    }
}

#[test]
fn scroll_down_view_decreases_offset() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    grid.scroll_up_view(1);
    grid.scroll_down_view(1);
    assert_eq!(grid.scroll_offset(), 0);
}

#[test]
fn reset_scroll_sets_offset_to_zero() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    grid.scroll_up_view(1);
    grid.reset_scroll();
    assert_eq!(grid.scroll_offset(), 0);
}

#[test]
fn scroll_offset_nonzero_when_scrolled_up() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // User scrolls up
    grid.scroll_up_view(1);
    assert!(grid.scroll_offset() > 0);
    // Simulate: caller should NOT reset_scroll when offset > 0
    // (auto-scroll only when already at bottom)
    if grid.scroll_offset() == 0 {
        grid.reset_scroll();
    }
    // Scroll position should be preserved
    assert_eq!(grid.scroll_offset(), 1);
}

#[test]
fn auto_scroll_when_already_at_bottom() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // Already at bottom (offset == 0)
    assert_eq!(grid.scroll_offset(), 0);
    // Simulate: caller resets scroll when at bottom
    if grid.scroll_offset() == 0 {
        grid.reset_scroll();
    }
    assert_eq!(grid.scroll_offset(), 0);
}

#[test]
fn scroll_offset_increases_when_scrollback_grows() {
    let mut grid = Grid::new(5, 2);
    // Push "AAAAA" to scrollback
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // User scrolls up 1
    grid.scroll_up_view(1);
    assert_eq!(grid.scroll_offset(), 1);
    let vis = grid.visible_cells();
    assert_eq!(vis[0][0].character, 'A');

    // New output causes another scroll_up (newline at bottom)
    for c in "CCCCC".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);

    // scroll_offset should have increased to keep viewing the same content
    assert_eq!(grid.scroll_offset(), 2);
    let vis = grid.visible_cells();
    assert_eq!(vis[0][0].character, 'A');
}

#[test]
fn scroll_up_view_clamps_to_scrollback_len() {
    let mut grid = Grid::new(5, 2);
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    // Only 1 row in scrollback
    grid.scroll_up_view(100);
    assert_eq!(grid.scroll_offset(), 1);
}

#[test]
fn cursor_visible_default_true() {
    let grid = Grid::new(10, 5);
    assert!(grid.cursor_visible());
}

#[test]
fn hide_cursor_then_show_cursor() {
    let mut grid = Grid::new(10, 5);
    grid.apply(&TerminalCommand::HideCursor);
    assert!(!grid.cursor_visible());
    grid.apply(&TerminalCommand::ShowCursor);
    assert!(grid.cursor_visible());
}

// === Alternate Screen Buffer ===

#[test]
fn enter_alt_screen_clears_and_saves() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::EnterAltScreen);
    // Screen should be cleared
    assert_eq!(grid.cells()[0][0].character, ' ');
    // Cursor should be at 0,0
    assert_eq!(grid.cursor_pos(), (0, 0));
}

#[test]
fn leave_alt_screen_restores() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 3 });
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.apply(&TerminalCommand::Print('X'));
    grid.apply(&TerminalCommand::LeaveAltScreen);
    // Original content should be restored
    assert_eq!(grid.cells()[0][0].character, 'A');
    // Cursor should be restored
    assert_eq!(grid.cursor_pos(), (1, 2));
}

#[test]
fn erase_entire_display_clears_wide_chars_without_leaving_fragments() {
    let mut grid = Grid::new(6, 2);

    grid.apply(&TerminalCommand::Print('한'));
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::Print('B'));
    grid.apply(&TerminalCommand::Print('글'));

    grid.apply(&TerminalCommand::EraseInDisplay(2));

    for row in grid.cells() {
        for cell in row {
            assert_eq!(cell.character, ' ');
            assert!(cell.flags.is_empty());
        }
    }
    assert_eq!(grid.cursor_pos(), (1, 3));
}

#[test]
fn codex_style_full_redraw_replaces_old_screen_contents_cleanly() {
    let mut grid = Grid::new(8, 3);

    for ch in "stale".chars() {
        grid.apply(&TerminalCommand::Print(ch));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::Print('한'));
    grid.apply(&TerminalCommand::Print('X'));

    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 1 });
    grid.apply(&TerminalCommand::EraseInDisplay(2));
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 1 });

    for ch in "OK".chars() {
        grid.apply(&TerminalCommand::Print(ch));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::Print('한'));
    grid.apply(&TerminalCommand::Print('글'));

    assert_eq!(grid.cells()[0][0].character, 'O');
    assert_eq!(grid.cells()[0][1].character, 'K');
    assert_eq!(grid.cells()[0][2].character, ' ');
    assert_eq!(grid.cells()[1][0].character, '한');
    assert!(grid.cells()[1][0].flags.contains(CellFlags::WIDE_CHAR));
    assert_eq!(grid.cells()[1][1].character, ' ');
    assert_eq!(grid.cells()[1][2].character, '글');
    assert!(grid.cells()[1][2].flags.contains(CellFlags::WIDE_CHAR));
    assert_eq!(grid.cells()[1][3].character, ' ');

    for row in [0usize, 1, 2] {
        for col in 0..8 {
            if matches!((row, col), (0, 0 | 1) | (1, 0 | 2)) {
                continue;
            }
            assert_eq!(
                grid.cells()[row][col].character,
                ' ',
                "stale cell remained at row={row} col={col}"
            );
        }
    }
}

#[test]
fn alt_screen_without_scroll_preserves_original_scrollback() {
    let mut grid = Grid::new(5, 2);
    // Push to scrollback
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    let sb_len = grid.scrollback_len();
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.apply(&TerminalCommand::LeaveAltScreen);
    assert_eq!(grid.scrollback_len(), sb_len);
}

// === Alt Screen Scrollback Saving ===

#[test]
fn alt_screen_scroll_saves_to_scrollback() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::EnterAltScreen);
    // Fill 3 rows
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    // Newline at bottom row triggers scroll
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 1 });
    grid.apply(&TerminalCommand::Newline);
    // Leave alt screen - alt screen content should NOT be in scrollback
    grid.apply(&TerminalCommand::LeaveAltScreen);
    assert_eq!(grid.scrollback_len(), 0);
}

#[test]
fn alt_screen_scroll_region_saves_to_scrollback() {
    let mut grid = Grid::new(5, 5);
    grid.apply(&TerminalCommand::EnterAltScreen);
    // Fill rows
    for (r, ch) in ['A', 'B', 'C', 'D', 'E'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    // Set scroll region rows 2-4 (1-indexed)
    grid.apply(&TerminalCommand::SetScrollRegion { top: 2, bottom: 4 });
    // Scroll within region
    grid.apply(&TerminalCommand::CursorPosition { row: 4, col: 1 });
    grid.apply(&TerminalCommand::Newline);
    // Alt screen scroll region content should NOT be in scrollback
    grid.apply(&TerminalCommand::LeaveAltScreen);
    assert_eq!(grid.scrollback_len(), 0);
}

#[test]
fn alt_screen_scrollback_appended_after_original() {
    let mut grid = Grid::new(5, 2);
    // Create original scrollback
    for c in "AAAAA".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "BBBBB".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    let original_sb_len = grid.scrollback_len();
    assert!(original_sb_len >= 1);

    // Enter alt screen and cause scroll
    grid.apply(&TerminalCommand::EnterAltScreen);
    for c in "XXXXX".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);
    for c in "YYYYY".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CarriageReturn);
    grid.apply(&TerminalCommand::Newline);

    grid.apply(&TerminalCommand::LeaveAltScreen);
    // Only original scrollback should remain - alt screen content discarded
    assert_eq!(grid.scrollback_len(), original_sb_len);
    assert_eq!(grid.scrollback()[0][0].character, 'A');
}

// === Cursor Column (CHA) / Cursor Row (VPA) ===

#[test]
fn cursor_column_moves_to_column() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 5 });
    grid.apply(&TerminalCommand::CursorColumn(10));
    grid.apply(&TerminalCommand::Print('X'));
    // Row should stay at 2 (0-indexed), col should be 9 (10-1)
    assert_eq!(grid.cells()[2][9].character, 'X');
}

#[test]
fn cursor_row_moves_to_row() {
    let mut grid = Grid::new(80, 24);
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 5 });
    grid.apply(&TerminalCommand::CursorRow(10));
    grid.apply(&TerminalCommand::Print('Y'));
    // Row should be 9 (10-1), col should stay at 4
    assert_eq!(grid.cells()[9][4].character, 'Y');
}

#[test]
fn save_and_restore_cursor_returns_to_saved_position() {
    let mut grid = Grid::new(10, 5);
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 3 });
    grid.apply(&TerminalCommand::SaveCursor);
    grid.apply(&TerminalCommand::CursorPosition { row: 5, col: 9 });
    grid.apply(&TerminalCommand::RestoreCursor);
    grid.apply(&TerminalCommand::Print('X'));
    assert_eq!(grid.cells()[1][2].character, 'X');
}

// === Insert/Delete Lines ===

#[test]
fn insert_lines_pushes_down() {
    let mut grid = Grid::new(5, 4);
    // Row 0: AAAAA, Row 1: BBBBB, Row 2: CCCCC, Row 3: DDDDD
    for (r, ch) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    // Cursor at row 1, insert 1 line
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::InsertLines(1));
    // Row 1 should be blank, BBBBB moves to row 2, CCCCC to row 3, DDDDD lost
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[1][0].character, ' ');
    assert_eq!(grid.cells()[2][0].character, 'B');
    assert_eq!(grid.cells()[3][0].character, 'C');
}

#[test]
fn delete_lines_pulls_up() {
    let mut grid = Grid::new(5, 4);
    for (r, ch) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    // Cursor at row 1, delete 1 line
    grid.apply(&TerminalCommand::CursorPosition { row: 2, col: 1 });
    grid.apply(&TerminalCommand::DeleteLines(1));
    // BBBBB removed, CCCCC→row1, DDDDD→row2, row3 blank
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[1][0].character, 'C');
    assert_eq!(grid.cells()[2][0].character, 'D');
    assert_eq!(grid.cells()[3][0].character, ' ');
}

// === Scroll Up/Down (content) ===

#[test]
fn scroll_up_content() {
    let mut grid = Grid::new(5, 3);
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    grid.apply(&TerminalCommand::ScrollUp(1));
    // Row 0 = B, Row 1 = C, Row 2 = blank
    assert_eq!(grid.cells()[0][0].character, 'B');
    assert_eq!(grid.cells()[1][0].character, 'C');
    assert_eq!(grid.cells()[2][0].character, ' ');
}

#[test]
fn scroll_down_content() {
    let mut grid = Grid::new(5, 3);
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    grid.apply(&TerminalCommand::ScrollDown(1));
    // Row 0 = blank, Row 1 = A, Row 2 = B
    assert_eq!(grid.cells()[0][0].character, ' ');
    assert_eq!(grid.cells()[1][0].character, 'A');
    assert_eq!(grid.cells()[2][0].character, 'B');
}

// === Insert/Erase Characters ===

#[test]
fn insert_chars_shifts_right() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDE".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 2 }); // col 1
    grid.apply(&TerminalCommand::InsertChars(2));
    // A, blank, blank, B, C, D, E, ...
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, ' ');
    assert_eq!(grid.cells()[0][2].character, ' ');
    assert_eq!(grid.cells()[0][3].character, 'B');
    assert_eq!(grid.cells()[0][4].character, 'C');
}

#[test]
fn erase_chars_blanks_at_cursor() {
    let mut grid = Grid::new(10, 1);
    for c in "ABCDE".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 2 }); // col 1
    grid.apply(&TerminalCommand::EraseChars(2));
    // A, blank, blank, D, E
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[0][1].character, ' ');
    assert_eq!(grid.cells()[0][2].character, ' ');
    assert_eq!(grid.cells()[0][3].character, 'D');
    assert_eq!(grid.cells()[0][4].character, 'E');
}

// === Scroll Region ===

#[test]
fn set_scroll_region_limits_scroll() {
    let mut grid = Grid::new(5, 5);
    for (r, ch) in ['A', 'B', 'C', 'D', 'E'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    // Set scroll region to rows 2-4 (1-indexed)
    grid.apply(&TerminalCommand::SetScrollRegion { top: 2, bottom: 4 });
    // Cursor at bottom of region, newline should scroll within region
    grid.apply(&TerminalCommand::CursorPosition { row: 4, col: 1 });
    grid.apply(&TerminalCommand::Newline);
    // Row 0 (A) untouched, Row 1 = C, Row 2 = D, Row 3 = blank, Row 4 (E) untouched
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[1][0].character, 'C');
    assert_eq!(grid.cells()[2][0].character, 'D');
    assert_eq!(grid.cells()[3][0].character, ' ');
    assert_eq!(grid.cells()[4][0].character, 'E');
}

#[test]
fn reset_scroll_region_restores_full_screen() {
    let mut grid = Grid::new(5, 3);
    grid.apply(&TerminalCommand::SetScrollRegion { top: 1, bottom: 2 });
    grid.apply(&TerminalCommand::SetScrollRegion { top: 0, bottom: 0 });
    // After reset, newline at bottom should scroll full screen
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        for _ in 0..5 {
            grid.apply(&TerminalCommand::Print(*ch));
        }
    }
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 1 });
    grid.apply(&TerminalCommand::Newline);
    // Full screen scroll: B, C, blank
    assert_eq!(grid.cells()[0][0].character, 'B');
    assert_eq!(grid.cells()[1][0].character, 'C');
    assert_eq!(grid.cells()[2][0].character, ' ');
}

// === Resize with scrollback ===

#[test]
fn resize_shrink_rows_moves_top_to_scrollback() {
    let mut grid = Grid::new(5, 4);
    for (r, ch) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        grid.apply(&TerminalCommand::Print(*ch));
    }
    assert_eq!(grid.cursor_pos(), (3, 1));

    // Shrink to 2 rows: top 2 rows (A, B) should go to scrollback
    grid.resize(5, 2);
    assert_eq!(grid.cells().len(), 2);
    assert_eq!(grid.cells()[0][0].character, 'C');
    assert_eq!(grid.cells()[1][0].character, 'D');
    assert_eq!(grid.scrollback_len(), 2);
    assert_eq!(grid.scrollback()[0][0].character, 'A');
    assert_eq!(grid.scrollback()[1][0].character, 'B');
    assert_eq!(grid.cursor_pos(), (1, 1));
}

#[test]
fn resize_expand_rows_restores_from_scrollback() {
    let mut grid = Grid::new(5, 4);
    for (r, ch) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        grid.apply(&TerminalCommand::Print(*ch));
    }
    // Shrink to 2 (A, B to scrollback), then expand back to 4
    grid.resize(5, 2);
    grid.resize(5, 4);
    assert_eq!(grid.cells().len(), 4);
    assert_eq!(grid.cells()[0][0].character, 'A');
    assert_eq!(grid.cells()[1][0].character, 'B');
    assert_eq!(grid.cells()[2][0].character, 'C');
    assert_eq!(grid.cells()[3][0].character, 'D');
    assert_eq!(grid.scrollback_len(), 0);
    assert_eq!(grid.cursor_pos(), (3, 1));
}

#[test]
fn resize_wider_and_taller_adjusts_restored_scrollback_row_width() {
    // 창을 더 높고 더 넓게 늘리면 scrollback에서 복원된 행도 새 폭을 가져야 한다.
    // (예전엔 복원 행이 옛 폭으로 남아 erase_in_line에서 index out of bounds 크래시)
    let mut grid = Grid::new(5, 3);
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        grid.apply(&TerminalCommand::Print(*ch));
    }
    // 축소로 A, B를 scrollback으로 밀어낸 뒤, 폭과 높이를 동시에 확대한다.
    grid.resize(5, 1);
    grid.resize(8, 4);
    for (i, row) in grid.cells().iter().enumerate() {
        assert_eq!(row.len(), 8, "row {i} width mismatch after resize");
    }
    // 커서를 복원 행 위에 두고 줄 전체 지우기(EraseInLine mode 2)를 해도 패닉하지 않아야 한다.
    grid.apply(&TerminalCommand::CursorPosition { row: 1, col: 1 });
    grid.apply(&TerminalCommand::EraseInLine(2));
}

#[test]
fn resize_expand_restores_partial_scrollback() {
    let mut grid = Grid::new(5, 3);
    for (r, ch) in ['A', 'B', 'C'].iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        grid.apply(&TerminalCommand::Print(*ch));
    }
    grid.resize(5, 1);
    assert_eq!(grid.scrollback_len(), 2);
    // Expand to 2: only B restored, A stays in scrollback
    grid.resize(5, 2);
    assert_eq!(grid.cells()[0][0].character, 'B');
    assert_eq!(grid.cells()[1][0].character, 'C');
    assert_eq!(grid.scrollback_len(), 1);
    assert_eq!(grid.scrollback()[0][0].character, 'A');
}

/// 스크롤백에 `history`줄이 있고, 화면 위쪽에만 `rows`가 적힌 6줄짜리 화면.
/// 커서는 마지막으로 적은 줄에 있다.
fn grid_with_blank_rows_below(history: usize, rows: &[char]) -> Grid {
    let mut grid = Grid::new(5, 6);
    for _ in 0..history {
        grid.apply(&TerminalCommand::CursorPosition { row: 6, col: 1 });
        grid.apply(&TerminalCommand::Newline);
    }
    for (r, ch) in rows.iter().enumerate() {
        grid.apply(&TerminalCommand::CursorPosition { row: r as u16 + 1, col: 1 });
        grid.apply(&TerminalCommand::Print(*ch));
    }
    assert_eq!(grid.scrollback_len(), history);
    grid
}

fn first_column(grid: &Grid) -> String {
    grid.cells().iter().map(|row| row[0].character).collect()
}

#[test]
fn shrinking_takes_blank_rows_below_before_the_top_ones() {
    let mut grid = grid_with_blank_rows_below(0, &['A', 'B']);
    grid.resize(5, 4);
    assert_eq!(first_column(&grid), "AB  ");
    assert_eq!(grid.scrollback_len(), 0);
    assert_eq!(grid.cursor_pos(), (1, 1));
}

#[test]
fn shrinking_past_the_blank_rows_moves_only_the_rest_up() {
    let mut grid = grid_with_blank_rows_below(0, &['A', 'B', 'C', 'D']);
    grid.resize(5, 3);
    assert_eq!(first_column(&grid), "BCD");
    assert_eq!(grid.scrollback_len(), 1);
    assert_eq!(grid.cursor_pos(), (2, 1));
}

#[test]
fn shrinking_does_not_count_rows_written_below_the_cursor_as_blank() {
    let mut grid = grid_with_blank_rows_below(0, &['A', 'B', 'C', 'D', 'E']);
    grid.apply(&TerminalCommand::CursorPosition { row: 3, col: 1 });
    grid.resize(5, 4);
    assert_eq!(first_column(&grid), "BCDE");
    assert_eq!(grid.cursor_pos(), (1, 0));
}

/// 탭 바가 생겼다 사라지는 일을 되풀이해도 화면은 그대로여야 한다.
#[test]
fn shrinking_and_growing_back_leaves_the_screen_as_it_was() {
    for rows in [&['A', 'B'][..], &['A', 'B', 'C', 'D', 'E', 'F'][..]] {
        let mut grid = grid_with_blank_rows_below(3, rows);
        let before = (first_column(&grid), grid.cursor_pos());
        for _ in 0..3 {
            grid.resize(5, 5);
            grid.resize(5, 6);
            assert_eq!((first_column(&grid), grid.cursor_pos()), before);
            assert_eq!(grid.scrollback_len(), 3);
        }
    }
}

// === wrap_cursor must respect scroll region ===

#[test]
fn wrap_cursor_respects_scroll_region() {
    let mut grid = Grid::new(10, 10);

    // Put marker text in the fixed area (row 5)
    grid.apply(&TerminalCommand::CursorPosition { row: 6, col: 1 });
    grid.apply(&TerminalCommand::Print('F'));
    grid.apply(&TerminalCommand::Print('I'));
    grid.apply(&TerminalCommand::Print('X'));

    // Set scroll region to rows 1-5
    grid.apply(&TerminalCommand::SetScrollRegion { top: 1, bottom: 5 });

    // Move cursor to row 5 (bottom of scroll region), col 9 (near right edge)
    grid.apply(&TerminalCommand::CursorPosition { row: 5, col: 9 });

    // Print 3 characters to force a wrap
    grid.apply(&TerminalCommand::Print('A'));
    grid.apply(&TerminalCommand::Print('B')); // fills col 9 (last col)
    grid.apply(&TerminalCommand::Print('C')); // should wrap within scroll region

    // The fixed area (row 5) should still have "FIX"
    assert_eq!(
        grid.cells()[5][0].character, 'F',
        "Fixed area row 5 was overwritten by wrap"
    );
    assert_eq!(grid.cells()[5][1].character, 'I');
    assert_eq!(grid.cells()[5][2].character, 'X');
}

// === Alt screen resize should not leak scrollback ===

#[test]
fn resize_shrink_in_alt_screen_does_not_add_to_scrollback() {
    let mut grid = Grid::new(80, 24);
    // Write some content to primary screen and generate scrollback
    for i in 0..30 {
        for c in format!("line{}", i).chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
        grid.apply(&TerminalCommand::Newline);
        grid.apply(&TerminalCommand::CarriageReturn);
    }
    let primary_scrollback = grid.scrollback_len();
    assert!(primary_scrollback > 0);

    // Enter alt screen
    grid.apply(&TerminalCommand::EnterAltScreen);
    assert_eq!(grid.scrollback_len(), 0, "alt screen should have empty scrollback");

    // Write content to alt screen
    for c in "alt content".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }

    // Resize smaller - should NOT push to scrollback
    grid.resize(80, 20);
    assert_eq!(grid.scrollback_len(), 0, "shrink in alt screen should not add to scrollback");

    // Resize back larger - should NOT restore from scrollback
    grid.resize(80, 24);
    assert_eq!(grid.scrollback_len(), 0, "expand in alt screen should not restore from scrollback");
}

#[test]
fn resize_in_alt_screen_does_not_corrupt_visible_cells() {
    let mut grid = Grid::new(80, 10);
    // Fill primary scrollback
    for i in 0..20 {
        for c in format!("primary{}", i).chars() {
            grid.apply(&TerminalCommand::Print(c));
        }
        grid.apply(&TerminalCommand::Print('\n'));
    }

    grid.apply(&TerminalCommand::EnterAltScreen);

    // Write to alt screen
    for c in "ALT".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }

    // Resize shrink then expand
    grid.resize(80, 5);
    grid.resize(80, 10);

    // visible_cells should show alt screen content, not primary scrollback
    let vis = grid.visible_cells();
    let first_row_text: String = vis[0].iter().map(|c| c.character).collect::<String>();
    assert!(!first_row_text.contains("primary"), "primary scrollback leaked into alt screen visible cells");
}

// === Resize: rows restored from scrollback must match new column width ===

#[test]
fn resize_expand_cols_widens_rows_restored_from_scrollback() {
    let mut grid = Grid::new(5, 3);
    // Push several rows into scrollback at the small (width 5) size
    for i in 0..10u8 {
        grid.apply(&TerminalCommand::Print(char::from(b'a' + i)));
        grid.apply(&TerminalCommand::Print('\n'));
    }
    assert!(!grid.scrollback.is_empty(), "scrollback should be populated");

    // Expand both columns and rows: rows pulled back from scrollback to the
    // top of the screen must be widened to the new column count.
    grid.resize(12, 6);

    for (i, row) in grid.cells().iter().enumerate() {
        assert_eq!(row.len(), 12, "visible row {} not widened to new cols", i);
    }

    // Erasing at the cursor must not panic on a short row.
    grid.apply(&TerminalCommand::EraseInLine(2));
}

// === Resizing while the alt screen is up ===

#[test]
fn leaving_alt_screen_after_growing_matches_the_new_size() {
    let mut grid = Grid::new(20, 5);
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.resize(30, 12);
    grid.apply(&TerminalCommand::LeaveAltScreen);

    assert_eq!(grid.cells().len(), 12);
    for row in grid.cells() {
        assert_eq!(row.len(), 30);
    }
}

#[test]
fn leaving_alt_screen_after_shrinking_matches_the_new_size() {
    let mut grid = Grid::new(30, 12);
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.resize(20, 5);
    grid.apply(&TerminalCommand::LeaveAltScreen);

    assert_eq!(grid.cells().len(), 5);
    for row in grid.cells() {
        assert_eq!(row.len(), 20);
    }
}

/// The restored cursor was saved against the old size, and erasing indexes the
/// grid by it — out of bounds panics here took the whole app down with a
/// poisoned mutex.
#[test]
fn erasing_after_growing_past_the_alt_screen_stays_in_bounds() {
    let mut grid = Grid::new(20, 5);
    grid.apply(&TerminalCommand::CursorPosition { row: 5, col: 20 });
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.resize(60, 60);
    grid.apply(&TerminalCommand::LeaveAltScreen);
    grid.apply(&TerminalCommand::CursorPosition { row: 60, col: 60 });

    grid.apply(&TerminalCommand::EraseInDisplay(1));
    grid.apply(&TerminalCommand::EraseInLine(1));
    grid.apply(&TerminalCommand::EraseInDisplay(0));
    grid.apply(&TerminalCommand::EraseInLine(0));
}

#[test]
fn erasing_after_shrinking_past_the_alt_screen_stays_in_bounds() {
    let mut grid = Grid::new(60, 60);
    grid.apply(&TerminalCommand::CursorPosition { row: 60, col: 60 });
    grid.apply(&TerminalCommand::EnterAltScreen);
    grid.resize(20, 5);
    grid.apply(&TerminalCommand::LeaveAltScreen);

    grid.apply(&TerminalCommand::EraseInDisplay(1));
    grid.apply(&TerminalCommand::EraseInLine(1));
    grid.apply(&TerminalCommand::EraseInDisplay(0));
    grid.apply(&TerminalCommand::EraseInLine(0));
}

// === Erasing while the cursor waits past the last column ===

/// Printing into the last column leaves the cursor one past it, waiting to
/// wrap. Erasing back to the cursor then walked off the end of the row.
#[test]
fn erase_to_cursor_survives_a_pending_wrap() {
    let mut grid = Grid::new(4, 2);
    for c in "abcd".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }

    grid.apply(&TerminalCommand::EraseInLine(1));

    for cell in &grid.cells()[0] {
        assert_eq!(cell.character, ' ');
    }
}

#[test]
fn erase_from_cursor_survives_a_pending_wrap() {
    let mut grid = Grid::new(4, 2);
    for c in "abcd".chars() {
        grid.apply(&TerminalCommand::Print(c));
    }

    grid.apply(&TerminalCommand::EraseInLine(0));

    assert_eq!(grid.cells()[0][0].character, 'a');
}
