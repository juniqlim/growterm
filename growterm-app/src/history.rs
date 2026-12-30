//! 화면 기록을 색과 모양이 담긴 텍스트(ANSI)로 바꾸고, 그 텍스트로 화면을 되살린다.

use growterm_grid::Grid;
use growterm_types::{Cell, CellFlags, Color};
use growterm_vt_parser::VtParser;

/// 스크롤백과 화면의 내용. 아래쪽 빈 줄은 뺀다.
pub fn to_ansi(grid: &Grid) -> String {
    let mut text = String::new();
    let mut end = 0;
    for row in grid.primary_rows() {
        let written = written_len(row);
        push_row(&mut text, &row[..written]);
        if written > 0 {
            end = text.len();
        }
    }
    text.truncate(end);
    text
}

/// 기록을 그린다. 커서는 그다음 줄 맨 앞에 놓인다.
pub fn replay(grid: &mut Grid, ansi: &str) {
    for command in VtParser::new().parse(ansi.as_bytes()) {
        grid.apply(&command);
    }
}

/// 뒤쪽 빈칸을 뺀 길이.
fn written_len(row: &[Cell]) -> usize {
    row.iter().rposition(|cell| *cell != Cell::default()).map_or(0, |last| last + 1)
}

fn push_row(text: &mut String, row: &[Cell]) {
    let plain = style_of(&Cell::default());
    let mut style = plain;
    let mut cells = row.iter();
    while let Some(cell) = cells.next() {
        if style_of(cell) != style {
            style = style_of(cell);
            push_style(text, cell);
        }
        text.push(cell.character);
        if cell.flags.contains(CellFlags::WIDE_CHAR) {
            cells.next(); // 넓은 글자의 뒤쪽 칸
        }
    }
    if style != plain {
        text.push_str("\x1b[0m");
    }
    text.push_str("\r\n");
}

fn style_of(cell: &Cell) -> (Color, Color, Color, CellFlags) {
    (cell.fg, cell.bg, cell.underline_color, cell.flags - CellFlags::WIDE_CHAR)
}

fn push_style(text: &mut String, cell: &Cell) {
    const FLAGS: [(CellFlags, &str); 8] = [
        (CellFlags::BOLD, ";1"),
        (CellFlags::DIM, ";2"),
        (CellFlags::ITALIC, ";3"),
        (CellFlags::UNDERLINE, ";4"),
        (CellFlags::INVERSE, ";7"),
        (CellFlags::HIDDEN, ";8"),
        (CellFlags::STRIKETHROUGH, ";9"),
        (CellFlags::OVERLINE, ";53"),
    ];
    text.push_str("\x1b[0");
    for (flag, code) in FLAGS {
        if cell.flags.contains(flag) {
            text.push_str(code);
        }
    }
    for (color, target) in [(cell.fg, 38), (cell.bg, 48), (cell.underline_color, 58)] {
        match color {
            Color::Default => {}
            Color::Indexed(index) => text.push_str(&format!(";{target};5;{index}")),
            Color::Rgb(c) => text.push_str(&format!(";{target};2;{};{};{}", c.r, c.g, c.b)),
        }
    }
    text.push('m');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(cols: u16, rows: u16, ansi: &str) -> Grid {
        let mut grid = Grid::new(cols, rows);
        replay(&mut grid, ansi);
        grid
    }

    fn rows(grid: &Grid) -> Vec<Vec<Cell>> {
        grid.primary_rows().cloned().collect()
    }

    fn lines(grid: &Grid) -> Vec<String> {
        rows(grid)
            .iter()
            .map(|row| row.iter().map(|c| c.character).collect::<String>().trim_end().to_string())
            .collect()
    }

    #[test]
    fn every_style_survives() {
        let before = grid(
            40,
            12,
            "plain \x1b[1mbold\x1b[0m\x1b[2mdim\x1b[0m\x1b[3mitalic\x1b[0m\r\n\
             \x1b[4;58;2;1;2;3mline\x1b[0m\x1b[4;58;5;9mline\x1b[0m\x1b[7minv\x1b[0m\x1b[8mhid\x1b[0m\x1b[9mstr\x1b[53mover\x1b[0m\r\n\
             \x1b[31mred\x1b[92mbright\x1b[38;5;200m256\x1b[38;2;9;8;7;48;2;1;2;3mrgb   \x1b[0m\r\n",
        );
        let after = grid(40, 12, &to_ansi(&before));
        assert_eq!(rows(&after), rows(&before));
    }

    #[test]
    fn wide_characters_and_full_rows_survive() {
        let before = grid(6, 5, "한글ab\r\n가나다\r\n끝");
        let after = grid(6, 5, &to_ansi(&before));
        assert_eq!(rows(&after), rows(&before));
    }

    #[test]
    fn scrollback_comes_before_the_screen() {
        let before = grid(10, 2, "1\r\n2\r\n3\r\n4");
        assert_eq!(to_ansi(&before), "1\r\n2\r\n3\r\n4\r\n");
    }

    #[test]
    fn blank_lines_are_kept_inside_and_dropped_at_the_end() {
        assert_eq!(to_ansi(&grid(10, 8, "a\r\n\r\n\r\nb\r\n\r\n")), "a\r\n\r\n\r\nb\r\n");
        assert_eq!(to_ansi(&grid(10, 8, "")), "");
        assert_eq!(to_ansi(&grid(10, 8, "\r\n\r\na")), "\r\n\r\na\r\n");
    }

    #[test]
    fn a_full_screen_program_does_not_hide_the_history() {
        let mut before = grid(10, 3, "1\r\n2\r\n3\r\n4");
        replay(&mut before, "\x1b[?1049hvim");
        assert_eq!(to_ansi(&before), "1\r\n2\r\n3\r\n4\r\n");
    }

    #[test]
    fn the_new_prompt_starts_on_its_own_line() {
        let mut after = grid(10, 5, "old\r\n");
        replay(&mut after, "$ ");
        assert_eq!(lines(&after)[..2], ["old", "$"]);
    }
}
