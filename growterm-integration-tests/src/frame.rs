//! 앱이 실제로 그린 픽셀을 칸 단위로 읽는다.

/// 이보다 어두우면 아무것도 그려지지 않은 것으로 본다.
const BLANK_BELOW: u8 = 20;
/// 이보다 밝으면 가려지지 않은 글자로 본다. 기본 글자색은 204이고,
/// 불투명도 0.8인 메뉴바에 덮이면 41로 떨어진다.
const CLEAR_ABOVE: u8 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Blank,
    /// 그려졌지만 무언가에 덮여 어둡다.
    Dimmed,
    Clear,
}

pub struct Frame {
    width: usize,
    cell_w: f32,
    cell_h: f32,
    rgba: Vec<u8>,
}

impl Frame {
    /// `GROWTERM_FRAME_DUMP` 파일: "폭,높이,칸 폭,칸 높이" 한 줄 뒤에 RGBA 픽셀.
    pub fn parse(data: &[u8]) -> Self {
        let end = data.iter().position(|b| *b == b'\n').expect("missing frame header");
        let header = std::str::from_utf8(&data[..end]).expect("bad frame header");
        let fields: Vec<&str> = header.split(',').collect();
        let [width, height, cell_w, cell_h] = fields[..] else {
            panic!("bad frame header: {header}");
        };
        let (width, height): (usize, usize) = (width.parse().unwrap(), height.parse().unwrap());
        let rgba = data[end + 1..].to_vec();
        assert_eq!(rgba.len(), width * height * 4, "truncated frame");
        Self {
            width,
            cell_w: cell_w.parse().unwrap(),
            cell_h: cell_h.parse().unwrap(),
            rgba,
        }
    }

    fn ink_in(&self, x: std::ops::Range<f32>, y: std::ops::Range<f32>) -> Ink {
        let height = self.rgba.len() / 4 / self.width;
        let mut brightest = 0;
        for py in y.start as usize..(y.end as usize).min(height) {
            for px in x.start as usize..(x.end as usize).min(self.width) {
                let i = (py * self.width + px) * 4;
                brightest = self.rgba[i..i + 3].iter().copied().fold(brightest, u8::max);
            }
        }
        match brightest {
            b if b < BLANK_BELOW => Ink::Blank,
            b if b > CLEAR_ABOVE => Ink::Clear,
            _ => Ink::Dimmed,
        }
    }

    /// 위에서 `height` 픽셀까지의 띠.
    pub fn ink_above(&self, height: f32) -> Ink {
        self.ink_in(0.0..self.width as f32, 0.0..height)
    }

    /// 첫 줄이 `top`에서 시작할 때 그 칸에 그려진 것.
    pub fn cell(&self, top: f32, row: usize, col: usize) -> Ink {
        let (x, y) = (col as f32 * self.cell_w, top + row as f32 * self.cell_h);
        self.ink_in(x..x + self.cell_w, y..y + self.cell_h)
    }

    /// 글자 데이터와 그려진 칸을 비교해 어긋난 칸을 모두 설명한다. ASCII 전용.
    /// 커서와 글자의 바로 옆 빈칸은 획이 넘칠 수 있어 보지 않는다.
    pub fn mismatches(&self, top: f32, rows: &[String], cursor: (u16, u16)) -> Vec<String> {
        let columns = (self.width as f32 / self.cell_w) as usize;
        let mut found = Vec::new();
        for (r, text) in rows.iter().enumerate() {
            let text = text.as_bytes();
            let has_char = |c: usize| text.get(c).is_some_and(|b| *b != b' ' && *b != 0);
            for c in 0..columns {
                let near = c.saturating_sub(1)..=c + 1;
                let near_cursor = r == cursor.0 as usize && near.contains(&(cursor.1 as usize));
                let ink = self.cell(top, r, c);
                if has_char(c) {
                    if ink != Ink::Clear {
                        let ch = text[c] as char;
                        found.push(format!("row {r} col {c}: '{ch}' is {ink:?}"));
                    }
                } else if ink != Ink::Blank && !near_cursor && !near.into_iter().any(has_char) {
                    found.push(format!("row {r} col {c}: empty but {ink:?}"));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3x2칸, 칸 크기 2x2. 지정한 칸을 주어진 밝기로 채운다.
    fn frame(cells: &[(usize, usize, u8)]) -> Frame {
        let mut data = b"6,4,2,2\n".to_vec();
        let mut rgba = vec![0u8; 6 * 4 * 4];
        for &(row, col, value) in cells {
            for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let i = ((row * 2 + dy) * 6 + col * 2 + dx) * 4;
                rgba[i..i + 3].fill(value);
            }
        }
        data.extend(rgba);
        Frame::parse(&data)
    }

    const NO_CURSOR: (u16, u16) = (99, 99);

    #[test]
    fn tells_clear_dimmed_and_blank_cells_apart() {
        let f = frame(&[(0, 0, 204), (1, 1, 41)]);
        assert_eq!(f.cell(0.0, 0, 0), Ink::Clear);
        assert_eq!(f.cell(0.0, 1, 1), Ink::Dimmed);
        assert_eq!(f.cell(0.0, 0, 2), Ink::Blank);
        assert_eq!(f.ink_above(2.0), Ink::Clear);
    }

    #[test]
    fn drawn_text_matches() {
        let f = frame(&[(0, 0, 204)]);
        assert!(f.mismatches(0.0, &["a".into(), "".into()], NO_CURSOR).is_empty());
    }

    #[test]
    fn missing_dimmed_and_stray_ink_are_reported() {
        let missing = frame(&[]).mismatches(0.0, &["a".into()], NO_CURSOR);
        assert_eq!(missing, ["row 0 col 0: 'a' is Blank"]);
        let dimmed = frame(&[(0, 0, 41)]).mismatches(0.0, &["a".into()], NO_CURSOR);
        assert_eq!(dimmed, ["row 0 col 0: 'a' is Dimmed"]);
        let stray = frame(&[(0, 2, 204)]).mismatches(0.0, &["".into()], NO_CURSOR);
        assert_eq!(stray, ["row 0 col 2: empty but Clear"]);
    }

    #[test]
    fn text_drawn_a_row_too_low_is_reported() {
        let f = frame(&[(1, 0, 204)]);
        assert_eq!(f.mismatches(0.0, &["a".into(), "".into()], NO_CURSOR).len(), 2);
    }
}
