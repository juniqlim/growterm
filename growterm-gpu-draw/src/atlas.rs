use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use unicode_width::UnicodeWidthChar;

use crate::color_glyph;
use crate::platform_font::{self, FontCandidates};

pub struct RasterizedGlyph {
    pub width: u32,
    pub height: u32,
    /// 단색이면 픽셀당 1바이트 농도, `color`면 4바이트 RGBA.
    pub bitmap: Vec<u8>,
    /// 셀을 꽉 채우는 컬러 그림. 글자색을 입히지 않고 셀 왼쪽 위에 맞춰 그린다.
    pub color: bool,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// 기울임 글자가 기준선에서 1px 올라갈 때 오른쪽으로 밀리는 양. 약 11도다.
const SLANT: f32 = 0.2;

impl RasterizedGlyph {
    /// 기준선을 축으로 오른쪽으로 기울인 그림. 기울임 폰트를 따로 싣지 않으려고 쓴다.
    /// 컬러 이모지는 기울이지 않는다.
    pub fn slanted(&self) -> RasterizedGlyph {
        let shift = |row: u32| (self.offset_y + (self.height - row) as f32 - 0.5) * SLANT;
        let (left, width) = if self.color || self.width == 0 || self.height == 0 {
            (0.0, self.width)
        } else {
            let left = shift(self.height - 1).floor();
            (left, self.width + (shift(0).ceil() - left) as u32)
        };
        let bitmap = if width == self.width {
            self.bitmap.clone()
        } else {
            let mut bitmap = vec![0.0f32; (width * self.height) as usize];
            for row in 0..self.height {
                let shift = shift(row) - left;
                let (whole, part) = (shift as u32, shift.fract());
                for x in 0..self.width {
                    let ink = self.bitmap[(row * self.width + x) as usize] as f32;
                    let to = (row * width + x + whole) as usize;
                    // 픽셀 사이에 걸리면 양쪽에 나눠 담아 획이 계단지지 않게 한다.
                    bitmap[to] += ink * (1.0 - part);
                    if part > 0.0 {
                        bitmap[to + 1] += ink * part;
                    }
                }
            }
            bitmap.into_iter().map(|a| a.round() as u8).collect()
        };
        RasterizedGlyph {
            width,
            height: self.height,
            bitmap,
            color: self.color,
            offset_x: self.offset_x + left,
            offset_y: self.offset_y,
        }
    }
}

/// The bold and CJK fonts cost ~200MB apiece once fontdue has parsed every
/// glyph, and a session that draws neither Korean nor bold text never needs
/// them. They load on first use, and every atlas in the window shares them.
#[derive(Clone, Default)]
pub struct LazyFonts {
    fallback: Arc<OnceLock<fontdue::Font>>,
    bold: Arc<OnceLock<fontdue::Font>>,
    bold_fallback: Arc<OnceLock<fontdue::Font>>,
}

impl LazyFonts {
    fn fallback(&self, size: f32) -> &fontdue::Font {
        self.fallback.get_or_init(|| GlyphAtlas::load_fallback_font(size))
    }

    fn bold(&self, size: f32) -> &fontdue::Font {
        self.bold.get_or_init(|| GlyphAtlas::load_builtin_bold_font(size))
    }

    fn bold_fallback(&self, size: f32) -> &fontdue::Font {
        self.bold_fallback.get_or_init(|| GlyphAtlas::load_fallback_bold_font(size))
    }
}

pub struct GlyphAtlas {
    font: Arc<fontdue::Font>,
    fonts: LazyFonts,
    system_font_cache: HashMap<PathBuf, fontdue::Font>,
    char_to_font_path: HashMap<char, PathBuf>,
    size: f32,
    cache: HashMap<char, RasterizedGlyph>,
    bold_cache: HashMap<char, RasterizedGlyph>,
    cell_width: f32,
    cell_height: f32,
    ascent: f32,
    /// How the OS is asked for fallback font files. Swapped in tests.
    font_candidates: FontCandidates,
}

impl GlyphAtlas {
    pub fn new(size: f32, font_path: Option<&str>) -> Self {
        Self::with_candidates(size, font_path, platform_font::candidates)
    }

    /// Same as `new`, with the OS font lookup supplied by the caller.
    pub fn with_candidates(size: f32, font_path: Option<&str>, font_candidates: FontCandidates) -> Self {
        let font = Arc::new(Self::load_font(size, font_path));
        let mut atlas = Self::with_shared_fonts(size, font, LazyFonts::default());
        atlas.font_candidates = font_candidates;
        atlas
    }

    pub fn with_shared_fonts(size: f32, font: Arc<fontdue::Font>, fonts: LazyFonts) -> Self {
        let (cell_width, cell_height, ascent) = Self::measure(&font, size);

        Self {
            font,
            fonts,
            system_font_cache: HashMap::new(),
            char_to_font_path: HashMap::new(),
            size,
            cache: HashMap::new(),
            bold_cache: HashMap::new(),
            cell_width,
            cell_height,
            ascent,
            font_candidates: platform_font::candidates,
        }
    }

    pub fn load_font(size: f32, font_path: Option<&str>) -> fontdue::Font {
        if let Some(path) = font_path {
            if let Ok(data) = std::fs::read(path) {
                let settings = fontdue::FontSettings {
                    scale: size,
                    ..Default::default()
                };
                return fontdue::Font::from_bytes(data, settings).unwrap_or_else(|_| {
                    Self::load_builtin_font(size)
                });
            }
        }
        Self::load_builtin_font(size)
    }

    pub fn load_fallback_font(size: f32) -> fontdue::Font {
        let fallback_data = include_bytes!("../fonts/D2Coding.ttc");
        let fallback_settings = fontdue::FontSettings {
            scale: size,
            collection_index: 0,
            ..Default::default()
        };
        fontdue::Font::from_bytes(fallback_data as &[u8], fallback_settings)
            .expect("failed to load D2Coding fallback font")
    }

    pub fn load_builtin_font(size: f32) -> fontdue::Font {
        let font_data = include_bytes!("../fonts/FiraCodeNerdFontMono-Retina.ttf");
        let settings = fontdue::FontSettings {
            scale: size,
            ..Default::default()
        };
        fontdue::Font::from_bytes(font_data as &[u8], settings)
            .expect("failed to load Fira Code Nerd Font")
    }

    pub fn load_builtin_bold_font(size: f32) -> fontdue::Font {
        let font_data = include_bytes!("../fonts/FiraCodeNerdFontMono-Bold.ttf");
        let settings = fontdue::FontSettings {
            scale: size,
            ..Default::default()
        };
        fontdue::Font::from_bytes(font_data as &[u8], settings)
            .expect("failed to load Fira Code Nerd Font Bold")
    }

    pub fn load_fallback_bold_font(size: f32) -> fontdue::Font {
        let fallback_data = include_bytes!("../fonts/D2CodingBold.ttf");
        let settings = fontdue::FontSettings {
            scale: size,
            ..Default::default()
        };
        fontdue::Font::from_bytes(fallback_data as &[u8], settings)
            .expect("failed to load D2Coding Bold fallback font")
    }

    pub fn set_font(&mut self, font_path: Option<&str>, size: f32) {
        self.font = Arc::new(Self::load_font(size, font_path));
        self.set_size(size);
    }

    pub fn set_size(&mut self, size: f32) {
        self.size = size;
        self.cache.clear();
        self.bold_cache.clear();
        self.system_font_cache.clear();
        self.char_to_font_path.clear();
        (self.cell_width, self.cell_height, self.ascent) = Self::measure(&self.font, size);
    }

    /// Cell width, cell height and ascent of `font` at `size`.
    fn measure(font: &fontdue::Font, size: f32) -> (f32, f32, f32) {
        let metrics = font.metrics('M', size);
        let (height, ascent) = match font.horizontal_line_metrics(size) {
            Some(lm) => (lm.new_line_size, lm.ascent),
            None => (metrics.height as f32, metrics.height as f32 * 0.8),
        };
        (metrics.advance_width.ceil(), height.ceil(), ascent)
    }

    fn fallback_font(&self) -> &fontdue::Font {
        self.fonts.fallback(self.size)
    }

    fn bold_font(&self) -> &fontdue::Font {
        self.fonts.bold(self.size)
    }

    fn bold_fallback_font(&self) -> &fontdue::Font {
        self.fonts.bold_fallback(self.size)
    }

    pub fn cell_size(&self) -> (f32, f32) {
        (self.cell_width, self.cell_height)
    }

    pub fn ascent(&self) -> f32 {
        self.ascent
    }

    /// Locate a system font that covers `c` and cache it so `get_or_insert`
    /// can rasterize the glyph. The OS only supplies candidate paths; coverage
    /// is verified here because a candidate may not actually contain `c`
    /// (fontconfig always answers, and color-emoji fonts fontdue cannot
    /// outline are rejected at load).
    fn find_system_font(&mut self, c: char) -> bool {
        if self.char_to_font_path.contains_key(&c) {
            return true;
        }

        // An already-loaded font may cover it, which saves asking the OS.
        for (path, font) in &self.system_font_cache {
            if font.lookup_glyph_index(c) != 0 {
                let path = path.clone();
                self.char_to_font_path.insert(c, path);
                return true;
            }
        }

        for path in (self.font_candidates)(c, self.size) {
            if !self.system_font_cache.contains_key(&path) {
                let Ok(data) = std::fs::read(&path) else {
                    continue;
                };
                let settings = fontdue::FontSettings {
                    scale: self.size,
                    ..Default::default()
                };
                let Ok(font) = fontdue::Font::from_bytes(data, settings) else {
                    continue;
                };
                // Cache regardless of coverage, to avoid re-reading the file.
                self.system_font_cache.insert(path.clone(), font);
            }
            if self.system_font_cache[&path].lookup_glyph_index(c) != 0 {
                self.char_to_font_path.insert(c, path);
                return true;
            }
        }
        false
    }


    /// fontdue는 힌팅/스템 다크닝이 없어 안티앨리어싱 획이 얇고 흐리게(뿌옇게) 보인다.
    /// 커버리지에 감마(<1.0) 곡선을 적용해 부분 커버리지 픽셀을 진하게 만들어,
    /// FreeType 렌더링에 가깝게 획을 또렷하게 보정한다. 0/255 끝값은 그대로 둔다.
    fn darken_coverage(a: u8) -> u8 {
        const STEM_GAMMA: f32 = 0.72;
        if a == 0 || a == 255 {
            return a;
        }
        let x = a as f32 / 255.0;
        (x.powf(STEM_GAMMA) * 255.0).round() as u8
    }

    fn darkened(bitmap: Vec<u8>) -> Vec<u8> {
        bitmap.into_iter().map(Self::darken_coverage).collect()
    }

    pub fn get_or_insert(&mut self, c: char) -> &RasterizedGlyph {
        if !self.cache.contains_key(&c) {
            if Self::is_invisible(c) {
                return self.cache.entry(c).or_insert(RasterizedGlyph {
                    width: 0,
                    height: 0,
                    bitmap: Vec::new(),
                    color: false,
                    offset_x: 0.0,
                    offset_y: 0.0,
                });
            }
            // find_system_font borrows &mut self, so call it before taking &self refs
            let system_font_path = if self.font.lookup_glyph_index(c) != 0 || self.fallback_font().lookup_glyph_index(c) != 0 {
                None
            } else if self.find_system_font(c) {
                Some(self.char_to_font_path.get(&c).unwrap().clone())
            } else {
                if let Some(glyph) = self.color_glyph(c) {
                    return self.cache.entry(c).or_insert(glyph);
                }
                None
            };

            let font: &fontdue::Font = if self.font.lookup_glyph_index(c) != 0 {
                &self.font
            } else if self.fallback_font().lookup_glyph_index(c) != 0 {
                self.fallback_font()
            } else if let Some(ref path) = system_font_path {
                self.system_font_cache.get(path).unwrap()
            } else {
                &self.font
            };

            let glyph = Self::rasterize(font, c, self.size);
            self.cache.insert(c, glyph);
        }
        self.cache.get(&c).unwrap()
    }

    fn rasterize(font: &fontdue::Font, c: char, size: f32) -> RasterizedGlyph {
        let (metrics, bitmap) = font.rasterize(c, size);
        RasterizedGlyph {
            width: metrics.width as u32,
            height: metrics.height as u32,
            bitmap: Self::darkened(bitmap),
            color: false,
            offset_x: metrics.xmin as f32,
            offset_y: metrics.ymin as f32,
        }
    }

    fn color_glyph(&self, c: char) -> Option<RasterizedGlyph> {
        let columns = UnicodeWidthChar::width(c).filter(|&w| w > 0)? as u32;
        let (width, height) = (self.cell_width as u32 * columns, self.cell_height as u32);
        let bitmap = color_glyph::rasterize(c, width, height)?;
        Some(RasterizedGlyph { width, height, bitmap, color: true, offset_x: 0.0, offset_y: 0.0 })
    }

    /// 이모지를 잇거나 꾸미기만 하는 문자. 폰트에 따라 표식을 그려 두기도 해서 따로 거른다.
    fn is_invisible(c: char) -> bool {
        matches!(c, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}')
    }

    pub fn get_or_insert_bold(&mut self, c: char) -> &RasterizedGlyph {
        if Self::is_invisible(c) {
            return self.get_or_insert(c);
        }
        if !self.bold_cache.contains_key(&c) {
            let font: &fontdue::Font = if self.bold_font().lookup_glyph_index(c) != 0 {
                self.bold_font()
            } else if self.bold_fallback_font().lookup_glyph_index(c) != 0 {
                self.bold_fallback_font()
            } else if self.font.lookup_glyph_index(c) != 0 {
                // Fallback to normal font if no bold variant has this glyph
                &self.font
            } else if self.fallback_font().lookup_glyph_index(c) != 0 {
                self.fallback_font()
            } else {
                // 볼드가 따로 없는 이모지와 시스템 폰트 글자
                return self.get_or_insert(c);
            };

            let glyph = Self::rasterize(font, c, self.size);
            self.bold_cache.insert(c, glyph);
        }
        self.bold_cache.get(&c).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_font_loads_only_when_a_glyph_needs_it() {
        let mut atlas = GlyphAtlas::new(16.0, None);

        atlas.get_or_insert('a');

        assert!(atlas.fonts.fallback.get().is_none(), "라틴 글자에 한글 폰트는 필요 없다");

        atlas.get_or_insert('한');

        assert!(atlas.fonts.fallback.get().is_some());
    }

    #[test]
    fn bold_fonts_load_only_when_bold_is_drawn() {
        let mut atlas = GlyphAtlas::new(16.0, None);

        atlas.get_or_insert('a');

        assert!(atlas.fonts.bold.get().is_none());

        atlas.get_or_insert_bold('a');

        assert!(atlas.fonts.bold.get().is_some());
        assert!(atlas.fonts.bold_fallback.get().is_none(), "라틴 볼드에 한글 볼드는 필요 없다");

        atlas.get_or_insert_bold('한');

        assert!(atlas.fonts.bold_fallback.get().is_some());
    }

    #[test]
    fn atlases_sharing_lazy_fonts_load_them_once() {
        let fonts = LazyFonts::default();
        let font = Arc::new(GlyphAtlas::load_builtin_font(16.0));
        let mut atlas = GlyphAtlas::with_shared_fonts(16.0, font.clone(), fonts.clone());
        let tab_atlas = GlyphAtlas::with_shared_fonts(12.8, font, fonts);

        atlas.get_or_insert('한');

        assert!(tab_atlas.fonts.fallback.get().is_some(), "한 아틀라스가 로드하면 다른 아틀라스도 그것을 쓴다");
    }

    #[test]
    fn bold_glyph_differs_from_normal() {
        let size = 16.0;
        let normal_font = GlyphAtlas::load_builtin_font(size);
        let bold_font = GlyphAtlas::load_builtin_bold_font(size);

        let (_, normal_bitmap) = normal_font.rasterize('A', size);
        let (_, bold_bitmap) = bold_font.rasterize('A', size);

        assert_ne!(normal_bitmap, bold_bitmap, "Bold glyph should differ from normal");
    }

    #[test]
    fn bold_fallback_glyph_differs_from_normal() {
        let size = 16.0;
        let normal_font = GlyphAtlas::load_fallback_font(size);
        let bold_font = GlyphAtlas::load_fallback_bold_font(size);

        let (_, normal_bitmap) = normal_font.rasterize('가', size);
        let (_, bold_bitmap) = bold_font.rasterize('가', size);

        assert_ne!(normal_bitmap, bold_bitmap, "Bold Korean glyph should differ from normal");
    }

    #[test]
    fn darken_coverage_preserves_endpoints_and_thickens_midtones() {
        assert_eq!(GlyphAtlas::darken_coverage(0), 0, "완전 투명은 유지");
        assert_eq!(GlyphAtlas::darken_coverage(255), 255, "완전 불투명은 유지");
        assert!(
            GlyphAtlas::darken_coverage(128) > 128,
            "중간 커버리지는 진해져야 함"
        );

        // 단조 증가 확인
        let mut prev = 0;
        for a in 0..=255u8 {
            let v = GlyphAtlas::darken_coverage(a);
            assert!(v >= prev, "커버리지 보정은 단조 증가여야 함: a={a}");
            prev = v;
        }
    }

    #[test]
    fn get_or_insert_darkens_glyph_coverage() {
        let size = 32.0;
        let raw = GlyphAtlas::load_builtin_font(size);
        let (_, raw_bitmap) = raw.rasterize('A', size);
        let raw_sum: u64 = raw_bitmap.iter().map(|&b| b as u64).sum();

        let mut atlas = GlyphAtlas::new(size, None);
        let g = atlas.get_or_insert('A');
        let darkened_sum: u64 = g.bitmap.iter().map(|&b| b as u64).sum();

        assert!(
            darkened_sum > raw_sum,
            "스템 다크닝 적용 후 총 커버리지가 커야 함: {darkened_sum} > {raw_sum}"
        );
    }

    #[test]
    fn get_or_insert_bold_returns_different_glyph() {
        let size = 16.0;
        let mut atlas = GlyphAtlas::new(size, None);

        let normal = atlas.get_or_insert('A');
        let normal_bitmap = normal.bitmap.clone();

        let bold = atlas.get_or_insert_bold('A');
        let bold_bitmap = bold.bitmap.clone();

        assert_ne!(normal_bitmap, bold_bitmap, "Bold cached glyph should differ from normal");
    }

    // System font lookup used to have one implementation per OS, so neither
    // could be tested off its own platform. The OS now only supplies candidate
    // paths; these cover the caching and coverage logic on any machine.

    const HANGUL_FONT: &str = "fonts/D2Coding.ttc";
    const LATIN_ONLY_FONT: &str = "fonts/FiraCodeNerdFontMono-Retina.ttf";

    fn atlas_with(candidates: FontCandidates) -> GlyphAtlas {
        GlyphAtlas::with_candidates(16.0, None, candidates)
    }

    #[test]
    fn find_system_font_fails_when_the_os_offers_nothing() {
        let mut atlas = atlas_with(|_, _| Vec::new());
        assert!(!atlas.find_system_font('가'));
    }

    #[test]
    fn find_system_font_accepts_a_candidate_covering_the_char() {
        let mut atlas = atlas_with(|_, _| vec![PathBuf::from(HANGUL_FONT)]);
        assert!(atlas.find_system_font('가'));
        assert_eq!(atlas.char_to_font_path.get(&'가'), Some(&PathBuf::from(HANGUL_FONT)));
    }

    #[test]
    fn find_system_font_skips_a_candidate_missing_the_glyph() {
        let mut atlas = atlas_with(|_, _| {
            vec![PathBuf::from(LATIN_ONLY_FONT), PathBuf::from(HANGUL_FONT)]
        });
        assert!(atlas.find_system_font('가'));
        assert_eq!(atlas.char_to_font_path.get(&'가'), Some(&PathBuf::from(HANGUL_FONT)));
    }

    #[test]
    fn find_system_font_ignores_a_candidate_that_cannot_be_read() {
        let mut atlas = atlas_with(|_, _| vec![PathBuf::from("/nonexistent/font.ttf")]);
        assert!(!atlas.find_system_font('가'));
    }

    #[test]
    fn find_system_font_reuses_an_already_loaded_font() {
        let mut atlas = atlas_with(|_, _| vec![PathBuf::from(HANGUL_FONT)]);
        assert!(atlas.find_system_font('가'));

        // The OS is not consulted again: this would panic if it were.
        atlas.font_candidates = |_, _| panic!("should not ask the OS again");
        assert!(atlas.find_system_font('힣'));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn emoji_become_colour_glyphs_the_size_of_their_cells() {
        let mut atlas = GlyphAtlas::new(32.0, None);
        let (cw, ch) = atlas.cell_size();
        for bold in [false, true] {
            let glyph = if bold { atlas.get_or_insert_bold('🧠') } else { atlas.get_or_insert('🧠') };
            assert!(glyph.color);
            assert_eq!((glyph.width, glyph.height), (cw as u32 * 2, ch as u32));
            assert_eq!(glyph.bitmap.len() as u32, glyph.width * glyph.height * 4);
        }
        assert!(atlas.system_font_cache.is_empty(), "이모지 폰트를 fontdue로 읽으면 메모리만 쓴다");
    }

    #[test]
    fn text_glyphs_stay_monochrome() {
        let mut atlas = GlyphAtlas::new(32.0, None);
        for c in ['A', '한', '☕'] {
            let glyph = atlas.get_or_insert(c);
            assert!(!glyph.color && glyph.width > 0, "{c}");
        }
    }

    #[test]
    fn invisible_joiners_draw_nothing() {
        let mut atlas = GlyphAtlas::new(32.0, None);
        // 연결 문자에 표식을 그려 둔 폰트를 본문 폰트로 쓰는 경우
        atlas.font = Arc::new(GlyphAtlas::load_fallback_font(32.0));
        for c in ['\u{FE0F}', '\u{200D}'] {
            assert_eq!(atlas.get_or_insert(c).width, 0);
            assert_eq!(atlas.get_or_insert_bold(c).width, 0);
        }
    }

    /// 폭 1, 높이 `height`인 불투명 막대. 아래 끝이 기준선에서 `offset_y`만큼 위에 있다.
    fn bar(height: u32, offset_y: f32) -> RasterizedGlyph {
        RasterizedGlyph {
            width: 1,
            height,
            bitmap: vec![255; height as usize],
            color: false,
            offset_x: 0.0,
            offset_y,
        }
    }

    /// `row`에서 잉크의 무게중심 x. 셀 원점이 기준이다.
    fn ink_centre(g: &RasterizedGlyph, row: u32) -> f32 {
        let start = (row * g.width) as usize;
        let row = &g.bitmap[start..start + g.width as usize];
        let total: f32 = row.iter().map(|&a| a as f32).sum();
        let sum: f32 = row.iter().enumerate().map(|(x, &a)| x as f32 * a as f32).sum();
        g.offset_x + sum / total
    }

    #[test]
    fn slanting_leans_right_above_the_baseline_and_left_below() {
        let slanted = bar(40, -20.0).slanted();
        assert!((ink_centre(&slanted, 0) - 19.5 * SLANT).abs() < 0.05);
        assert!((ink_centre(&slanted, 39) + 19.5 * SLANT).abs() < 0.05);
        assert_eq!((slanted.height, slanted.offset_y), (40, -20.0));
        assert_eq!(slanted.bitmap.len() as u32, slanted.width * slanted.height);
    }

    #[test]
    fn slanting_keeps_all_the_ink() {
        let slanted = bar(30, 0.0).slanted();
        for row in slanted.bitmap.chunks_exact(slanted.width as usize) {
            let ink: i32 = row.iter().map(|&a| a as i32).sum();
            assert!((ink - 255).abs() <= 1, "{ink}");
        }
    }

    #[test]
    fn slanting_leaves_colour_and_empty_glyphs_alone() {
        let emoji = RasterizedGlyph { color: true, bitmap: vec![9; 40], ..bar(10, 0.0) };
        let slanted = emoji.slanted();
        assert_eq!((slanted.width, slanted.bitmap), (1, vec![9; 40]));
        let empty = RasterizedGlyph { width: 0, ..bar(0, 0.0) };
        assert_eq!(empty.slanted().width, 0);
    }
}
